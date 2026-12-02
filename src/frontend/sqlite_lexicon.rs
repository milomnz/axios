//! Adaptador entre las tablas SQLite y los contratos de morfologia/parser.
//!
//! Se carga una instantanea del lexico vigente. Asi los traits, cuyo contrato no
//! devuelve `Result`, no ocultan errores de SQLite durante el analisis.

use crate::error::Result;
use crate::frontend::morphology::{Attach, Ending, IrregularForm, Number, Person, VerbLexicon};
use crate::frontend::parser::{GrammarLexicon, Valence, WordClass};
use crate::ir::Tense;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct SqliteGrammarLexicon {
    endings: Vec<Ending>,
    irregulars: Vec<IrregularForm>,
    infinitives: Vec<String>,
    verb_keys: HashMap<String, String>,
    classes: HashMap<String, Vec<WordClass>>,
    auxiliaries: HashSet<String>,
    personal_a: HashSet<String>,
    possessive_de: HashSet<String>,
    valences: HashMap<String, Valence>,
    pronoun_agreement: HashSet<(String, Person, Number)>,
    tacit_pronouns: HashMap<(Person, Number), String>,
}

impl SqliteGrammarLexicon {
    /// Lee los datos vigentes que necesita una ejecucion del parser.
    pub fn load(conn: &Connection) -> Result<Self> {
        let mut out = Self::default();
        out.load_endings(conn)?;
        out.load_irregulars(conn)?;
        out.load_lexicon(conn)?;
        out.load_function_words(conn)?;
        out.load_valences(conn)?;
        out.load_pronoun_agreement(conn)?;
        out.infinitives.sort();
        out.infinitives.dedup();
        Ok(out)
    }

    fn load_endings(&mut self, conn: &Connection) -> Result<()> {
        let mut stmt = conn.prepare(
            "SELECT conjugation, tense, person, number, ending, attaches_to
               FROM es_verb_endings ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Ending {
                conjugation: r.get(0)?,
                tense: tense(&r.get::<_, String>(1)?),
                person: person(r.get(2)?),
                number: number(&r.get::<_, String>(3)?),
                ending: r.get(4)?,
                attaches_to: match r.get::<_, String>(5)?.as_str() {
                    "INFINITIVE" => Attach::Infinitive,
                    _ => Attach::Stem,
                },
            })
        })?;
        self.endings = rows.collect::<rusqlite::Result<_>>()?;
        Ok(())
    }

    fn load_irregulars(&mut self, conn: &Connection) -> Result<()> {
        let mut stmt =
            conn.prepare("SELECT form, infinitive, tense, person, number FROM es_irregular_forms")?;
        let rows = stmt.query_map([], |r| {
            Ok(IrregularForm {
                form: r.get(0)?,
                infinitive: r.get(1)?,
                tense: tense(&r.get::<_, String>(2)?),
                person: person(r.get(3)?),
                number: number(&r.get::<_, String>(4)?),
            })
        })?;
        self.irregulars = rows.collect::<rusqlite::Result<_>>()?;
        Ok(())
    }

    fn load_lexicon(&mut self, conn: &Connection) -> Result<()> {
        let mut stmt = conn.prepare(
            "SELECT l.word, c.category, c.semantic_key, IFNULL(l.note, '')
               FROM lexicon l JOIN concepts c ON c.id = l.concept_id
              WHERE l.language = 'ES' AND l.valid_to IS NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (word, category, key, note) = row?;
            let note_lower = note.to_lowercase();
            let classes = self.classes.entry(word.clone()).or_default();
            match category.as_str() {
                "PRONOUN" => push_unique(classes, WordClass::Pronoun(key.clone())),
                "NOUN" => push_unique(
                    classes,
                    WordClass::Noun {
                        key: key.clone(),
                        plural: note_lower.contains("plural"),
                    },
                ),
                "INTERROGATIVE" => push_unique(classes, WordClass::Interrogative(key.clone())),
                "VERB" => {
                    self.verb_keys.insert(word.clone(), key.clone());
                    self.infinitives.push(word.clone());
                }
                _ => {}
            }
            if note_lower.contains("posesivo") {
                push_unique(classes, WordClass::Possessive(key.clone()));
            }
            if note_lower.contains("clitico") {
                push_unique(classes, WordClass::Clitic(key));
            }
        }
        Ok(())
    }

    fn load_function_words(&mut self, conn: &Connection) -> Result<()> {
        let mut stmt = conn.prepare("SELECT word, kind FROM es_function_words")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (word, kind) = row?;
            let classes = self.classes.entry(word.clone()).or_default();
            match kind.as_str() {
                "ARTICLE" => push_unique(classes, WordClass::Article),
                "NEGATION" => push_unique(classes, WordClass::Negation),
                "PREPOSITION" => push_unique(classes, WordClass::Preposition),
                "AUXILIARY" => {
                    self.auxiliaries.insert(word);
                }
                _ => {}
            }
        }
        let mut stmt = conn.prepare("SELECT word FROM es_personal_a")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        self.personal_a = rows.collect::<rusqlite::Result<_>>()?;
        let mut stmt = conn.prepare("SELECT word FROM es_possessive_de")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        self.possessive_de = rows.collect::<rusqlite::Result<_>>()?;
        let mut stmt = conn.prepare("SELECT word FROM es_negative_determiners")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            let word = row?;
            push_unique(self.classes.entry(word).or_default(), WordClass::NegativeDeterminer);
        }
        Ok(())
    }

    fn load_valences(&mut self, conn: &Connection) -> Result<()> {
        let mut stmt = conn.prepare("SELECT semantic_key, valence FROM es_verb_valence")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (key, value) = row?;
            let value = match value.as_str() {
                "INTRANSITIVE" => Valence::Intransitive,
                "COPULAR" => Valence::Copular,
                _ => Valence::Transitive,
            };
            self.valences.insert(key, value);
        }
        Ok(())
    }

    fn load_pronoun_agreement(&mut self, conn: &Connection) -> Result<()> {
        let mut stmt =
            conn.prepare("SELECT semantic_key, person, number, tacit FROM es_pronoun_agreement")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                person(r.get(1)?),
                number(&r.get::<_, String>(2)?),
                r.get::<_, bool>(3)?,
            ))
        })?;
        for row in rows {
            let (key, person, number, tacit) = row?;
            self.pronoun_agreement.insert((key.clone(), person, number));
            if tacit {
                self.tacit_pronouns.insert((person, number), key);
            }
        }
        Ok(())
    }
}

impl VerbLexicon for SqliteGrammarLexicon {
    fn endings(&self) -> Vec<Ending> {
        self.endings.clone()
    }

    fn irregular_forms(&self) -> Vec<IrregularForm> {
        self.irregulars.clone()
    }

    fn is_infinitive(&self, word: &str) -> bool {
        self.verb_keys.contains_key(word) || self.auxiliaries.contains(word)
    }

    fn infinitives(&self) -> Vec<String> {
        let mut values = self.infinitives.clone();
        values.extend(self.auxiliaries.iter().cloned());
        values.sort();
        values.dedup();
        values
    }
}

impl GrammarLexicon for SqliteGrammarLexicon {
    fn classes(&self, word: &str) -> Vec<WordClass> {
        self.classes.get(word).cloned().unwrap_or_default()
    }

    fn verb_key(&self, infinitive: &str) -> Option<String> {
        self.verb_keys.get(infinitive).cloned()
    }

    fn is_auxiliary(&self, infinitive: &str) -> bool {
        self.auxiliaries.contains(infinitive)
    }

    fn is_personal_a(&self, word: &str) -> bool {
        self.personal_a.contains(word)
    }

    fn is_possessive_de(&self, word: &str) -> bool {
        self.possessive_de.contains(word)
    }

    fn valence(&self, verb_key: &str) -> Option<Valence> {
        self.valences.get(verb_key).copied()
    }

    fn pronoun_agrees(&self, key: &str, p: Person, n: Number) -> bool {
        self.pronoun_agreement.contains(&(key.to_string(), p, n))
    }

    fn tacit_pronoun(&self, p: Person, n: Number) -> Option<String> {
        self.tacit_pronouns.get(&(p, n)).cloned()
    }
}

fn push_unique(classes: &mut Vec<WordClass>, class: WordClass) {
    if !classes.contains(&class) {
        classes.push(class);
    }
}

fn tense(value: &str) -> Tense {
    match value {
        "PAST" => Tense::Past,
        "FUTURE" => Tense::Future,
        _ => Tense::Present,
    }
}

fn person(value: i64) -> Person {
    match value {
        1 => Person::First,
        2 => Person::Second,
        _ => Person::Third,
    }
}

fn number(value: &str) -> Number {
    if value == "PL" {
        Number::Plural
    } else {
        Number::Singular
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::frontend::morphology;
    use crate::frontend::parser;
    use crate::frontend::token::{Span, Token, TokenKind};
    use crate::ir::{Argument, Ir, NounPhrase, SemanticSentence, Tense};
    use std::path::Path;

    fn loaded() -> SqliteGrammarLexicon {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let mut conn = db::open_in_memory().unwrap();
        db::load_file(&mut conn, &data.join("manual_v0.7.txt")).unwrap();
        db::load_file(&mut conn, &data.join("espanol_base.txt")).unwrap();
        SqliteGrammarLexicon::load(&conn).unwrap()
    }

    fn tokens(words: &[&str]) -> Vec<Token> {
        let mut out: Vec<Token> = words
            .iter()
            .enumerate()
            .map(|(i, word)| Token {
                kind: TokenKind::Word,
                lexeme: (*word).to_string(),
                span: Span {
                    start: i,
                    end: i + 1,
                    line: 1,
                    column: i + 1,
                },
                was_corrected: false,
            })
            .collect();
        out.push(Token {
            kind: TokenKind::Eof,
            lexeme: String::new(),
            span: Span {
                start: words.len(),
                end: words.len(),
                line: 1,
                column: words.len() + 1,
            },
            was_corrected: false,
        });
        out
    }

    #[test]
    fn morfologia_lee_desinencias_e_irregulares_de_sqlite() {
        let lex = loaded();
        let enviaron = morphology::analyze(&lex, "enviaron");
        assert!(enviaron.iter().any(|a| {
            a.infinitive == "enviar"
                && a.tense == Tense::Past
                && a.person == Person::Third
                && a.number == Number::Plural
        }));
        let vendran = morphology::analyze(&lex, "vendran");
        assert!(
            vendran
                .iter()
                .any(|a| a.infinitive == "venir" && a.tense == Tense::Future)
        );
    }

    #[test]
    fn clases_reales_conservan_plural_posesivo_y_clitico() {
        let lex = loaded();
        assert!(lex.classes("naves").contains(&WordClass::Noun {
            key: "NAVE".into(),
            plural: true
        }));
        assert!(lex.classes("tu").contains(&WordClass::Pronoun("TU".into())));
        assert!(
            lex.classes("tu")
                .contains(&WordClass::Possessive("TU".into()))
        );
        assert!(
            lex.classes("nos")
                .contains(&WordClass::Clitic("NOSOTROS".into()))
        );
    }

    #[test]
    fn parser_funciona_con_el_adaptador_sqlite() {
        let lex = loaded();
        let actual = parser::parse(&tokens(&["queremos", "paz"]), &lex).unwrap();
        let expected = Ir::Sentence(SemanticSentence {
            tense: Tense::Present,
            negated: false,
            verb: "QUERER".into(),
            subject: Some(Argument::Pronoun("NOSOTROS".into())),
            object: Some(Argument::Noun(NounPhrase::new("PAZ"))),
        });
        assert_eq!(actual, expected);
    }

    #[test]
    fn preposicion_personal_no_se_confunde_con_otras_preposiciones() {
        let lex = loaded();
        assert!(lex.is_personal_a("a"));
        assert!(lex.is_personal_a("al"));
        assert!(!lex.is_personal_a("de"));
        assert!(!lex.is_personal_a("en"));
        assert!(lex.is_possessive_de("de"));
        assert!(!lex.is_possessive_de("en"));
    }
}
