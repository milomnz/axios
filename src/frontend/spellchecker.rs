//! Corrector ortográfico basado en distancia de Levenshtein propia y léxico SQLite.

use crate::frontend::token::{Token, TokenKind};
use rusqlite::Connection;
use std::collections::{BTreeSet, HashSet};

/// Contrato que implementará la BD SQLite del Integrante 1.
/// Mientras tanto, tú lo implementas en `tests/frontend_int2_tests.rs` con un Mock.
pub trait SpanishLexicon {
    /// Verifica si la palabra existe tal cual en el vocabulario vigente.
    fn exists(&self, word: &str) -> bool;
    /// Devuelve el listado de palabras válidas en español para calcular distancia de Levenshtein.
    fn valid_words(&self) -> Vec<String>;
}

/// Calcula la distancia de edición de Levenshtein entre dos cadenas Unicode
/// usando programación dinámica con dos filas sobre caracteres (`char`),
/// de modo que sustituciones como `'n' <-> 'ñ'` tengan costo exactamente 1.
pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();

    if a_chars.is_empty() {
        return b_chars.len();
    }
    if b_chars.is_empty() {
        return a_chars.len();
    }

    let mut prev_row: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr_row = vec![0usize; b_chars.len() + 1];

    for (i, &ca) in a_chars.iter().enumerate() {
        curr_row[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let deletion = prev_row[j + 1] + 1;
            let insertion = curr_row[j] + 1;
            let substitution = prev_row[j] + cost;
            curr_row[j + 1] = deletion.min(insertion).min(substitution);
        }
        std::mem::swap(&mut prev_row, &mut curr_row);
    }

    prev_row[b_chars.len()]
}

/// Corrector que aplica Levenshtein sobre tokens de tipo `Word` contra un `SpanishLexicon`.
pub struct SpellChecker<'a, L: SpanishLexicon + ?Sized> {
    lexicon: &'a L,
    candidates: Vec<String>,
}

impl<'a, L: SpanishLexicon + ?Sized> SpellChecker<'a, L> {
    pub fn new(lexicon: &'a L) -> Self {
        let candidates = lexicon.valid_words();
        Self {
            lexicon,
            candidates,
        }
    }

    /// Corrige un flujo completo de tokens respetando invariantes:
    /// - Nunca altera números, signos de interrogación ni `Eof`.
    /// - Nunca altera una palabra que ya existe en el vocabulario vigente.
    pub fn correct_tokens(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens.into_iter().map(|t| self.correct_token(t)).collect()
    }

    /// Corrige un único token si es `TokenKind::Word` fuera del vocabulario
    /// y existe un candidato dentro del umbral permitido.
    pub fn correct_token(&self, mut token: Token) -> Token {
        if token.kind != TokenKind::Word {
            return token;
        }
        if self.lexicon.exists(&token.lexeme) {
            return token;
        }
        if let Some(suggestion) = find_best_match(&token.lexeme, &self.candidates) {
            token.lexeme = suggestion;
            token.was_corrected = true;
        }
        token
    }
}

/// Función de conveniencia para corregir una secuencia de tokens usando un `SpanishLexicon`.
pub fn correct_tokens<L: SpanishLexicon + ?Sized>(lexicon: &L, tokens: Vec<Token>) -> Vec<Token> {
    SpellChecker::new(lexicon).correct_tokens(tokens)
}

/// Umbral máximo de edición permitido según longitud de la palabra en caracteres.
fn max_distance_for(char_len: usize) -> usize {
    match char_len {
        0..=1 => 0,
        2..=3 => 1,
        _ => 2,
    }
}

fn fold_enie(word: &str) -> String {
    word.chars()
        .map(|c| if c == 'ñ' { 'n' } else { c })
        .collect()
}

/// Pliega equivalencias fonéticas y ortográficas regulares del español
/// carácter a carácter (sin `regex` ni listas de vocabulario) para desempatar
/// candidatos dentro del umbral permitido de Levenshtein.
fn phonetic_key(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let mut out = String::with_capacity(word.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let next2 = chars.get(i + 2).copied();

        match c {
            'c' if next == Some('h') => {
                out.push_str("ch");
                i += 2;
            }
            'h' => {
                i += 1;
            }
            'c' if matches!(next, Some('e' | 'i')) => {
                out.push('s');
                i += 1;
            }
            'c' => {
                out.push('k');
                i += 1;
            }
            'q' if next == Some('u') => {
                out.push('k');
                i += 2;
            }
            'q' => {
                out.push('k');
                i += 1;
            }
            'z' => {
                out.push('s');
                i += 1;
            }
            'l' if next == Some('l') => {
                out.push('y');
                i += 2;
            }
            'v' => {
                out.push('b');
                i += 1;
            }
            'g' if matches!(next, Some('e' | 'i')) => {
                out.push('j');
                i += 1;
            }
            'g' if next == Some('u') && matches!(next2, Some('e' | 'i')) => {
                out.push('g');
                i += 2;
            }
            'ñ' => {
                out.push('n');
                i += 1;
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }

    out
}

fn find_best_match(word: &str, candidates: &[String]) -> Option<String> {
    let word_len = word.chars().count();
    let max_dist = max_distance_for(word_len);
    if max_dist == 0 {
        return None;
    }

    let word_folded_enie = fold_enie(word);
    let word_phonetic = phonetic_key(word);
    let word_first = word.chars().next();

    let mut best: Option<(bool, usize, bool, bool, usize, &str)> = None;

    for candidate in candidates {
        let cand_len = candidate.chars().count();
        let len_diff = cand_len.abs_diff(word_len);
        if len_diff > max_dist {
            continue;
        }

        let dist = levenshtein_distance(word, candidate);
        if dist > max_dist {
            continue;
        }

        let phonetic_mismatch = phonetic_key(candidate) != word_phonetic;
        let enie_mismatch = fold_enie(candidate) != word_folded_enie;
        let first_mismatch = candidate.chars().next() != word_first;
        let score = (
            phonetic_mismatch,
            dist,
            enie_mismatch,
            first_mismatch,
            len_diff,
            candidate.as_str(),
        );

        if best.is_none_or(|current| score < current) {
            best = Some(score);
        }
    }

    best.map(|(_, _, _, _, _, cand)| cand.to_string())
}

/// Implementación de `SpanishLexicon` respaldada por SQLite.
///
/// Reúne el vocabulario español vigente desde `lexicon`, `es_function_words`,
/// `es_irregular_forms` y las conjugaciones regulares derivadas de `es_verb_endings`
/// junto con plurales regulares de sustantivos y posesivos vigentes.
#[derive(Debug, Clone)]
pub struct SqliteSpanishLexicon {
    word_set: HashSet<String>,
    sorted_words: Vec<String>,
}

impl SqliteSpanishLexicon {
    /// Construye el vocabulario español vigente consultando directamente la conexión SQLite.
    pub fn from_connection(conn: &Connection) -> rusqlite::Result<Self> {
        let mut words = BTreeSet::new();
        let mut verb_infinitives = Vec::new();

        // 1. Palabras del léxico vigente (sustantivos, verbos, pronombres, interrogativos, numerales)
        {
            let mut stmt = conn.prepare(
                "SELECT l.word, c.category, IFNULL(l.note, '')
                   FROM lexicon l
                   JOIN concepts c ON c.id = l.concept_id
                  WHERE l.language = 'ES'
                    AND l.valid_to IS NULL",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for row in rows {
                let (entry, category, note) = row?;
                let is_noun_or_possessive = category == "NOUN" || note.contains("posesivo");
                for token in entry.split_whitespace() {
                    let lower = token.to_lowercase();
                    if category == "VERB" {
                        verb_infinitives.push(lower.clone());
                    }
                    if is_noun_or_possessive && !lower.ends_with('s') {
                        words.insert(plural_spanish(&lower));
                    }
                    words.insert(lower);
                }
            }
        }

        // 2. Palabras funcionales (artículos, preposiciones, negación, conjunción, auxiliar)
        {
            let mut stmt = conn.prepare("SELECT word FROM es_function_words")?;
            for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
                words.insert(row?.to_lowercase());
            }
        }

        // 3. Formas verbales irregulares registradas en la base
        let mut irregular_slots: HashSet<(String, String, i64, String)> = HashSet::new();
        {
            let mut stmt = conn.prepare(
                "SELECT form, infinitive, tense, person, number FROM es_irregular_forms",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?;
            for row in rows {
                let (form, inf, tense, person, number) = row?;
                words.insert(form.to_lowercase());
                irregular_slots.insert((inf.to_lowercase(), tense, person, number));
            }
        }

        // 4. Conjugaciones regulares generadas a partir de `es_verb_endings`
        {
            let mut stmt = conn.prepare(
                "SELECT conjugation, tense, person, number, ending, attaches_to
                   FROM es_verb_endings",
            )?;
            let endings: Vec<(String, String, i64, String, String, String)> = stmt
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                })?
                .collect::<rusqlite::Result<_>>()?;

            for inf in verb_infinitives {
                let Some((stem, conj)) = split_verb_infinitive(&inf) else {
                    continue;
                };
                for (ending_conj, tense, person, number, ending, attaches_to) in &endings {
                    if ending_conj != conj && ending_conj != "*" {
                        continue;
                    }
                    if irregular_slots.contains(&(
                        inf.clone(),
                        tense.clone(),
                        *person,
                        number.clone(),
                    )) {
                        continue;
                    }
                    let form = if attaches_to == "INFINITIVE" {
                        format!("{inf}{ending}")
                    } else {
                        format!("{stem}{ending}")
                    };
                    words.insert(form);
                }
            }
        }

        let sorted_words: Vec<String> = words.iter().cloned().collect();
        let word_set: HashSet<String> = words.into_iter().collect();
        Ok(Self {
            word_set,
            sorted_words,
        })
    }
}

impl SpanishLexicon for SqliteSpanishLexicon {
    fn exists(&self, word: &str) -> bool {
        self.word_set.contains(word)
    }

    fn valid_words(&self) -> Vec<String> {
        self.sorted_words.clone()
    }
}

fn split_verb_infinitive(infinitive: &str) -> Option<(&str, &'static str)> {
    if let Some(stem) = infinitive.strip_suffix("ar") {
        Some((stem, "ar"))
    } else if let Some(stem) = infinitive.strip_suffix("er") {
        Some((stem, "er"))
    } else if let Some(stem) = infinitive.strip_suffix("ir") {
        Some((stem, "ir"))
    } else {
        None
    }
}

fn plural_spanish(noun: &str) -> String {
    if let Some(stem) = noun.strip_suffix('z') {
        format!("{stem}ces")
    } else if noun.ends_with(['a', 'e', 'i', 'o', 'u']) {
        format!("{noun}s")
    } else {
        format!("{noun}es")
    }
}
