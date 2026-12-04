//! Análisis morfológico del verbo español (Integrante 3).
//!
//! A partir de una forma como "vendran" o "enviaron" obtiene infinitivo, tiempo,
//! persona y número. Las desinencias y las formas irregulares NO están aquí:
//! se piden al léxico a través del trait `VerbLexicon` (tablas `es_verb_endings`
//! y `es_irregular_forms` en SQLite).
//!
//! Dos ideas clave:
//! - Una forma puede tener VARIAS lecturas ("envio" = envío o envió, sin tildes).
//!   Por eso `analyze` devuelve una lista y ya el parser elige por concordancia.
//! - Si el infinitivo tiene una forma irregular para ese tiempo y persona, la
//!   lectura regular se descarta ("veno" no existe porque "vengo" sí).

use crate::ir::Tense;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Person {
    First,
    Second,
    Third,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Number {
    Singular,
    Plural,
}

/// A qué se pega la desinencia: a la raíz (habl-amos) o al infinitivo (llegar-an).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attach {
    Stem,
    Infinitive,
}

/// Una fila de `es_verb_endings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    /// "ar", "er", "ir" o "*" (cualquiera).
    pub conjugation: String,
    pub tense: Tense,
    pub person: Person,
    pub number: Number,
    pub ending: String,
    pub attaches_to: Attach,
}

/// Una fila de `es_irregular_forms`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrregularForm {
    pub form: String,
    pub infinitive: String,
    pub tense: Tense,
    pub person: Person,
    pub number: Number,
}

/// Lo que la morfología necesita del léxico. La implementación real consulta
/// SQLite (la escribe quien conecte la BD); las pruebas usan una en memoria.
pub trait VerbLexicon {
    fn endings(&self) -> Vec<Ending>;
    fn irregular_forms(&self) -> Vec<IrregularForm>;
    /// ¿Es un verbo conocido por el sistema? ("venir", "enviar"...)
    fn is_infinitive(&self, word: &str) -> bool;
    /// Todos los infinitivos conocidos (para generar formas válidas).
    fn infinitives(&self) -> Vec<String>;
}

/// Una lectura posible de una forma verbal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbAnalysis {
    pub infinitive: String,
    pub tense: Tense,
    pub person: Person,
    pub number: Number,
    pub irregular: bool,
}

impl fmt::Display for VerbAnalysis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = match self.person {
            Person::First => 1,
            Person::Second => 2,
            Person::Third => 3,
        };
        let n = match self.number {
            Number::Singular => "sg",
            Number::Plural => "pl",
        };
        write!(
            f,
            "{} {:?} {}{}{}",
            self.infinitive,
            self.tense,
            p,
            n,
            if self.irregular { " (irregular)" } else { "" }
        )
    }
}

fn push_unique(out: &mut Vec<VerbAnalysis>, a: VerbAnalysis) {
    if !out.contains(&a) {
        out.push(a);
    }
}

/// ¿Existe una forma irregular distinta de `form` para ese infinitivo, tiempo,
/// persona y número? Si sí, la lectura regular no es válida.
fn superseded(irr: &[IrregularForm], inf: &str, e: &Ending, form: &str) -> bool {
    irr.iter().any(|i| {
        i.infinitive == inf
            && i.tense == e.tense
            && i.person == e.person
            && i.number == e.number
            && i.form != form
    })
}

/// Conjugación ("ar"/"er"/"ir") de un infinitivo, si coincide con la pedida.
fn conj_of(inf: &str, wanted: &str) -> Option<&'static str> {
    for c in ["ar", "er", "ir"] {
        if inf.ends_with(c) && (wanted == "*" || wanted == c) {
            return Some(c);
        }
    }
    None
}

/// Infinitivos candidatos al quitar la desinencia y quedar `base`.
fn candidate_infinitives(e: &Ending, base: &str) -> Vec<String> {
    match e.attaches_to {
        Attach::Infinitive => {
            if conj_of(base, e.conjugation.as_str()).is_some() {
                vec![base.to_string()]
            } else {
                Vec::new()
            }
        }
        Attach::Stem => {
            let convs: Vec<&str> = if e.conjugation == "*" {
                vec!["ar", "er", "ir"]
            } else {
                vec![e.conjugation.as_str()]
            };
            convs
                .into_iter()
                .map(|c| format!("{}{}", base, c))
                .collect()
        }
    }
}

/// Todas las lecturas posibles de una forma verbal. Vacío si no es verbo conocido.
pub fn analyze(lex: &dyn VerbLexicon, form: &str) -> Vec<VerbAnalysis> {
    let mut out: Vec<VerbAnalysis> = Vec::new();
    let irregulars = lex.irregular_forms();

    for irr in irregulars.iter().filter(|i| i.form == form) {
        push_unique(
            &mut out,
            VerbAnalysis {
                infinitive: irr.infinitive.clone(),
                tense: irr.tense,
                person: irr.person,
                number: irr.number,
                irregular: true,
            },
        );
    }

    for e in lex.endings() {
        if e.ending.is_empty() || !form.ends_with(e.ending.as_str()) {
            continue;
        }
        let base = &form[..form.len() - e.ending.len()];
        if base.is_empty() {
            continue;
        }
        for inf in candidate_infinitives(&e, base) {
            if !lex.is_infinitive(&inf) || superseded(&irregulars, &inf, &e, form) {
                continue;
            }
            push_unique(
                &mut out,
                VerbAnalysis {
                    infinitive: inf,
                    tense: e.tense,
                    person: e.person,
                    number: e.number,
                    irregular: false,
                },
            );
        }
    }
    out
}

/// Perífrasis "ir a + infinitivo": "van" + "llegar" -> llegar, futuro, 3ª plural.
/// El parser verifica la preposición y pasa el infinitivo del auxiliar
/// (viene de `es_function_words`, tipo AUXILIARY); aquí no se escribe "ir".
pub fn periphrasis(
    lex: &dyn VerbLexicon,
    aux_infinitive: &str,
    aux_form: &str,
    inf_form: &str,
) -> Vec<VerbAnalysis> {
    let mut out = Vec::new();
    if !lex.is_infinitive(inf_form) {
        return out;
    }
    for a in analyze(lex, aux_form) {
        if a.infinitive == aux_infinitive && a.tense == Tense::Present {
            push_unique(
                &mut out,
                VerbAnalysis {
                    infinitive: inf_form.to_string(),
                    tense: Tense::Future,
                    person: a.person,
                    number: a.number,
                    irregular: false,
                },
            );
        }
    }
    out
}

/// ¿Es `word` una forma verbal válida (infinitivo o conjugada)?
/// Para que el corrector no "arregle" formas correctas.
pub fn is_known_form(lex: &dyn VerbLexicon, word: &str) -> bool {
    lex.is_infinitive(word) || !analyze(lex, word).is_empty()
}

/// Todas las formas válidas de todos los verbos conocidos.
/// Para que el corrector las use como vocabulario de Levenshtein.
pub fn all_forms(lex: &dyn VerbLexicon) -> Vec<String> {
    let irregulars = lex.irregular_forms();
    let endings = lex.endings();
    let mut out: Vec<String> = Vec::new();

    for inf in lex.infinitives() {
        out.push(inf.clone());
        for e in &endings {
            let form = match e.attaches_to {
                Attach::Infinitive => {
                    if conj_of(&inf, e.conjugation.as_str()).is_none() {
                        continue;
                    }
                    format!("{}{}", inf, e.ending)
                }
                Attach::Stem => {
                    if conj_of(&inf, e.conjugation.as_str()).is_none() || inf.len() < 3 {
                        continue;
                    }
                    format!("{}{}", &inf[..inf.len() - 2], e.ending)
                }
            };
            if superseded(&irregulars, &inf, e, &form) {
                continue;
            }
            out.push(form);
        }
        for i in irregulars.iter().filter(|i| i.infinitive == inf) {
            out.push(i.form.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mem {
        endings: Vec<Ending>,
        irr: Vec<IrregularForm>,
        infs: Vec<String>,
    }

    impl VerbLexicon for Mem {
        fn endings(&self) -> Vec<Ending> {
            self.endings.clone()
        }
        fn irregular_forms(&self) -> Vec<IrregularForm> {
            self.irr.clone()
        }
        fn is_infinitive(&self, word: &str) -> bool {
            self.infs.iter().any(|i| i == word)
        }
        fn infinitives(&self) -> Vec<String> {
            self.infs.clone()
        }
    }

    fn e(conj: &str, t: Tense, p: Person, n: Number, end: &str, a: Attach) -> Ending {
        Ending {
            conjugation: conj.to_string(),
            tense: t,
            person: p,
            number: n,
            ending: end.to_string(),
            attaches_to: a,
        }
    }

    fn irr(form: &str, inf: &str, t: Tense, p: Person, n: Number) -> IrregularForm {
        IrregularForm {
            form: form.to_string(),
            infinitive: inf.to_string(),
            tense: t,
            person: p,
            number: n,
        }
    }

    fn mem() -> Mem {
        use Attach::*;
        use Number::*;
        use Person::*;
        use Tense::*;
        Mem {
            endings: vec![
                e("ar", Present, First, Singular, "o", Stem),
                e("er", Present, First, Singular, "o", Stem),
                e("ir", Present, First, Singular, "o", Stem),
                e("ar", Present, Third, Plural, "an", Stem),
                e("ar", Past, Third, Singular, "o", Stem),
                e("ar", Past, Third, Plural, "aron", Stem),
                e("*", Future, Third, Plural, "an", Infinitive),
            ],
            irr: vec![
                irr("vendran", "venir", Future, Third, Plural),
                irr("vengo", "venir", Present, First, Singular),
                irr("vienen", "venir", Present, Third, Plural),
                irr("van", "ir", Present, Third, Plural),
            ],
            infs: vec!["enviar", "llegar", "venir", "ir"]
                .into_iter()
                .map(String::from)
                .collect(),
        }
    }

    #[test]
    fn irregular_futuro() {
        let r = analyze(&mem(), "vendran");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].infinitive, "venir");
        assert_eq!(r[0].tense, Tense::Future);
        assert!(r[0].irregular);
    }

    #[test]
    fn regular_pasado() {
        let r = analyze(&mem(), "enviaron");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].infinitive, "enviar");
        assert_eq!(r[0].tense, Tense::Past);
        assert_eq!(r[0].person, Person::Third);
        assert_eq!(r[0].number, Number::Plural);
    }

    #[test]
    fn futuro_regular_sobre_el_infinitivo() {
        let r = analyze(&mem(), "llegaran");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].tense, Tense::Future);
    }

    #[test]
    fn envio_sin_tilde_tiene_dos_lecturas() {
        let r = analyze(&mem(), "envio");
        assert_eq!(r.len(), 2);
        assert!(r
            .iter()
            .any(|a| a.tense == Tense::Present && a.person == Person::First));
        assert!(r
            .iter()
            .any(|a| a.tense == Tense::Past && a.person == Person::Third));
    }

    #[test]
    fn forma_regular_invalida_si_hay_irregular() {
        assert!(analyze(&mem(), "veno").is_empty());
    }

    #[test]
    fn palabra_desconocida_no_tiene_lecturas() {
        assert!(analyze(&mem(), "mesa").is_empty());
    }

    #[test]
    fn van_a_llegar_es_futuro_tercera_plural() {
        let r = periphrasis(&mem(), "ir", "van", "llegar");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].infinitive, "llegar");
        assert_eq!(r[0].tense, Tense::Future);
        assert_eq!(r[0].person, Person::Third);
        assert_eq!(r[0].number, Number::Plural);
    }

    #[test]
    fn all_forms_incluye_validas_y_excluye_superadas() {
        let f = all_forms(&mem());
        assert!(f.contains(&"enviaron".to_string()));
        assert!(f.contains(&"vendran".to_string()));
        assert!(f.contains(&"vengo".to_string()));
        assert!(!f.contains(&"veno".to_string()));
    }

    #[test]
    fn is_known_form_acepta_infinitivos_y_conjugadas() {
        assert!(is_known_form(&mem(), "venir"));
        assert!(is_known_form(&mem(), "vienen"));
        assert!(!is_known_form(&mem(), "vendrna"));
    }
}
