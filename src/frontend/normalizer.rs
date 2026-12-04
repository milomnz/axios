//! Normalizador de texto en español.
//!
//! Único módulo del proyecto donde está permitido el uso del crate `regex`.
//! Responsabilidades:
//! 1. Convertir a minúsculas y eliminar tildes/diéresis conservando la `ñ`.
//! 2. Quitar separadores de miles en cifras (`9.999` -> `9999`).
//! 3. Estandarizar signos de puntuación y balancear `¿?`.
//! 4. Convertir números escritos en palabras (`dos mil quince` -> `2015`)
//!    cargando los numerales desde SQLite o desde `data/espanol_base.txt`.

use regex::{Captures, Regex};
use rusqlite::Connection;
use std::collections::HashMap;

const ESPANOL_BASE: &str = include_str!("../../data/espanol_base.txt");

/// Normalizador configurable a partir del vocabulario numérico de SQLite.
#[derive(Debug, Clone)]
pub struct Normalizer {
    numerals: HashMap<String, u32>,
    thousands_sep_re: Regex,
    punctuation_re: Regex,
    open_q_run_re: Regex,
    close_q_run_re: Regex,
    open_q_space_re: Regex,
    close_q_space_re: Regex,
    question_clause_re: Regex,
    close_q_next_re: Regex,
    spaces_re: Regex,
    number_words_re: Option<Regex>,
}

impl Normalizer {
    /// Crea un normalizador usando los numerales de `data/espanol_base.txt`.
    pub fn new() -> Self {
        Self::from_numerals(load_default_numerals())
    }

    /// Carga los numerales españoles vigentes (`category = 'NUMBER'`) desde SQLite.
    /// Si la base aún no tiene numerales cargados, usa `data/espanol_base.txt` como respaldo.
    pub fn from_sqlite(conn: &Connection) -> rusqlite::Result<Self> {
        let mut stmt = conn.prepare(
            "SELECT l.word, c.value
               FROM lexicon l
               JOIN concepts c ON c.id = l.concept_id
              WHERE l.language = 'ES'
                AND c.category = 'NUMBER'
                AND l.valid_to IS NULL",
        )?;
        let mut numerals = HashMap::new();
        let rows = stmt.query_map([], |row| {
            let word: String = row.get(0)?;
            let value: i64 = row.get(1)?;
            Ok((word, value))
        })?;
        for row in rows {
            let (word, value) = row?;
            if let Ok(val) = u32::try_from(value) {
                numerals.insert(strip_accents_keep_enie(&word.to_lowercase()), val);
            }
        }
        if numerals.is_empty() {
            Ok(Self::new())
        } else {
            Ok(Self::from_numerals(numerals))
        }
    }

    /// Construye un normalizador a partir de un mapa explícito de numerales.
    pub fn from_numerals(numerals: HashMap<String, u32>) -> Self {
        let number_words_re = build_number_regex(&numerals);
        Self {
            numerals,
            thousands_sep_re: Regex::new(r"\b(\d+)\.(\d{3})\b").expect("regex válida"),
            punctuation_re: Regex::new(r#"[.,;:¡!"'«»()]"#).expect("regex válida"),
            open_q_run_re: Regex::new(r"¿+").expect("regex válida"),
            close_q_run_re: Regex::new(r"\?+").expect("regex válida"),
            open_q_space_re: Regex::new(r"¿[ \t]+").expect("regex válida"),
            close_q_space_re: Regex::new(r"[ \t]+\?").expect("regex válida"),
            question_clause_re: Regex::new(r"(¿[^¿?]*\?|[^¿?]+\?)").expect("regex válida"),
            close_q_next_re: Regex::new(r"\?([^\s?])").expect("regex válida"),
            spaces_re: Regex::new(r"[ \t\r]+").expect("regex válida"),
            number_words_re,
        }
    }

    /// Normaliza una entrada de texto completa preservando saltos de línea.
    pub fn normalize(&self, input: &str) -> String {
        input
            .split('\n')
            .map(|line| self.normalize_line(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn normalize_line(&self, line: &str) -> String {
        // 1. Minúsculas y eliminación de tildes conservando la `ñ`.
        let mut text = strip_accents_keep_enie(&line.to_lowercase());

        // 2. Separadores de miles en cifras escritas con punto (ej. 9.999 -> 9999).
        loop {
            let next = self
                .thousands_sep_re
                .replace_all(&text, "$1$2")
                .into_owned();
            if next == text {
                break;
            }
            text = next;
        }

        // 3. Estandarización de signos de puntuación e interrogación.
        text = self.punctuation_re.replace_all(&text, " ").into_owned();
        text = self.open_q_run_re.replace_all(&text, "¿").into_owned();
        text = self.close_q_run_re.replace_all(&text, "?").into_owned();
        text = self.open_q_space_re.replace_all(&text, "¿").into_owned();
        text = self.close_q_space_re.replace_all(&text, "?").into_owned();
        text = self.spaces_re.replace_all(&text, " ").trim().to_string();

        // Balancear signos de interrogación faltantes sin inventarlos en frases declarativas.
        if text.contains('?') {
            text = self
                .question_clause_re
                .replace_all(&text, |caps: &Captures| {
                    let clause = &caps[1];
                    if clause.starts_with('¿') {
                        clause.to_string()
                    } else {
                        let had_leading_space = clause.starts_with(char::is_whitespace);
                        let trimmed = clause.trim_start();
                        if had_leading_space {
                            format!(" ¿{trimmed}")
                        } else {
                            format!("¿{trimmed}")
                        }
                    }
                })
                .into_owned();
        }
        if let Some(last_open) = text.rfind('¿') {
            let has_close_after = text
                .rfind('?')
                .is_some_and(|last_close| last_close > last_open);
            if !has_close_after {
                text.push('?');
            }
        }

        text = self.close_q_next_re.replace_all(&text, "? $1").into_owned();
        text = self.open_q_space_re.replace_all(&text, "¿").into_owned();
        text = self.close_q_space_re.replace_all(&text, "?").into_owned();
        text = self.spaces_re.replace_all(&text, " ").trim().to_string();

        // 4. Conversión de números en palabras a dígitos arábigos.
        if let Some(re) = &self.number_words_re {
            text = re
                .replace_all(&text, |caps: &Captures| {
                    self.evaluate_number_phrase(&caps[0]).to_string()
                })
                .into_owned();
        }

        text = self.open_q_space_re.replace_all(&text, "¿").into_owned();
        text = self.close_q_space_re.replace_all(&text, "?").into_owned();
        self.spaces_re.replace_all(&text, " ").trim().to_string()
    }

    fn evaluate_number_phrase(&self, phrase: &str) -> u32 {
        let words: Vec<&str> = phrase.split_whitespace().collect();
        if let Some(mil_pos) = words
            .iter()
            .position(|&w| self.numerals.get(w) == Some(&1000))
        {
            let before = sum_under_thousand(&words[..mil_pos], &self.numerals);
            let multiplier = if before == 0 { 1 } else { before };
            let after = sum_under_thousand(&words[mil_pos + 1..], &self.numerals);
            multiplier * 1000 + after
        } else {
            sum_under_thousand(&words, &self.numerals)
        }
    }
}

impl Default for Normalizer {
    fn default() -> Self {
        Self::new()
    }
}

/// Función de conveniencia que normaliza usando el vocabulario base de `data/espanol_base.txt`.
pub fn normalize(input: &str) -> String {
    Normalizer::default().normalize(input)
}

fn load_default_numerals() -> HashMap<String, u32> {
    let mut map = HashMap::new();
    for line in ESPANOL_BASE.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('|').map(str::trim);
        if parts.next() == Some("NUMERAL_ES") {
            if let (Some(word), Some(val_str)) = (parts.next(), parts.next()) {
                if let Ok(val) = val_str.parse::<u32>() {
                    map.insert(strip_accents_keep_enie(&word.to_lowercase()), val);
                }
            }
        }
    }
    map
}

fn sum_under_thousand(words: &[&str], numerals: &HashMap<String, u32>) -> u32 {
    words
        .iter()
        .filter(|&&w| w != "y")
        .filter_map(|&w| numerals.get(w))
        .sum()
}

/// Elimina tildes y diéresis (incluyendo texto Unicode NFD) conservando la `ñ`.
fn strip_accents_keep_enie(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == 'n' && chars.peek() == Some(&'\u{0303}') {
            chars.next();
            out.push('ñ');
            continue;
        }
        if ('\u{0300}'..='\u{036f}').contains(&c) {
            continue;
        }
        let mapped = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            other => other,
        };
        out.push(mapped);
    }
    out
}

fn alt(words: &[String]) -> Option<String> {
    if words.is_empty() {
        return None;
    }
    let mut sorted = words.to_vec();
    sorted.sort_by(|a, b| {
        b.chars()
            .count()
            .cmp(&a.chars().count())
            .then_with(|| a.cmp(b))
    });
    sorted.dedup();
    let escaped: Vec<String> = sorted.into_iter().map(|w| regex::escape(&w)).collect();
    Some(format!("(?:{})", escaped.join("|")))
}

fn build_number_regex(numerals: &HashMap<String, u32>) -> Option<Regex> {
    let mut zeros = Vec::new();
    let mut units_strict = Vec::new();
    let mut units_compound = Vec::new();
    let mut teens = Vec::new();
    let mut veintis = Vec::new();
    let mut tens = Vec::new();
    let mut hundreds = Vec::new();
    let mut thousands = Vec::new();

    for (word, &val) in numerals {
        match val {
            0 => zeros.push(word.clone()),
            1..=9 => {
                units_compound.push(word.clone());
                // `un` y `una` sueltos son artículos indefinidos, no el número 1.
                if word != "un" && word != "una" {
                    units_strict.push(word.clone());
                }
            }
            10..=19 => teens.push(word.clone()),
            20..=29 => veintis.push(word.clone()),
            30 | 40 | 50 | 60 | 70 | 80 | 90 => tens.push(word.clone()),
            100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 | 900 => hundreds.push(word.clone()),
            1000 => thousands.push(word.clone()),
            _ => {}
        }
    }

    let zero_re = alt(&zeros);
    let units_strict_re = alt(&units_strict);
    let units_compound_re = alt(&units_compound);
    let teens_re = alt(&teens);
    let veintis_re = alt(&veintis);
    let tens_re = alt(&tens);
    let hundreds_re = alt(&hundreds);
    let thousand_re = alt(&thousands);

    // También soporta escritura sucia como "diez y seis" o "veinte y cinco".
    let ten_or_twenty: Vec<String> = numerals
        .iter()
        .filter(|(_, &v)| v == 10 || v == 20)
        .map(|(w, _)| w.clone())
        .collect();
    let ten_or_twenty_re = alt(&ten_or_twenty);

    let sub100_comp = build_sub100(
        tens_re.as_deref(),
        ten_or_twenty_re.as_deref(),
        veintis_re.as_deref(),
        teens_re.as_deref(),
        units_compound_re.as_deref(),
        units_compound_re.as_deref(),
    );
    let sub100_solo = build_sub100(
        tens_re.as_deref(),
        ten_or_twenty_re.as_deref(),
        veintis_re.as_deref(),
        teens_re.as_deref(),
        units_compound_re.as_deref(),
        units_strict_re.as_deref(),
    );

    let sub1000_comp = build_sub1000(
        hundreds_re.as_deref(),
        sub100_comp.as_deref(),
        sub100_comp.as_deref(),
    );
    let sub1000_solo = build_sub1000(
        hundreds_re.as_deref(),
        sub100_comp.as_deref(),
        sub100_solo.as_deref(),
    );

    let thousands_expr = thousand_re
        .as_deref()
        .map(|mil| match sub1000_comp.as_deref() {
            Some(sub) => format!(r"(?:(?:{sub}\s+)?{mil}(?:\s+{sub})?)"),
            None => mil.to_string(),
        });

    let mut top_branches = Vec::new();
    if let Some(th) = thousands_expr {
        top_branches.push(th);
    }
    if let Some(s1000) = sub1000_solo {
        top_branches.push(s1000);
    }
    if let Some(z) = zero_re {
        top_branches.push(z);
    }
    if top_branches.is_empty() {
        return None;
    }

    let pattern = format!(r"\b(?:{})\b", top_branches.join("|"));
    Some(Regex::new(&pattern).expect("regex de numerales válida"))
}

fn build_sub100(
    tens: Option<&str>,
    ten_or_twenty: Option<&str>,
    veintis: Option<&str>,
    teens: Option<&str>,
    units_after_y: Option<&str>,
    units_tail: Option<&str>,
) -> Option<String> {
    let mut branches = Vec::new();
    if let Some(t) = tens {
        if let Some(u) = units_after_y {
            branches.push(format!(r"{t}(?:\s+y\s+{u})?"));
        } else {
            branches.push(t.to_string());
        }
    }
    if let (Some(tt), Some(u)) = (ten_or_twenty, units_after_y) {
        branches.push(format!(r"{tt}\s+y\s+{u}"));
    }
    if let Some(v) = veintis {
        branches.push(v.to_string());
    }
    if let Some(tn) = teens {
        branches.push(tn.to_string());
    }
    if let Some(u) = units_tail {
        branches.push(u.to_string());
    }
    if branches.is_empty() {
        None
    } else {
        Some(format!("(?:{})", branches.join("|")))
    }
}

fn build_sub1000(
    hundreds: Option<&str>,
    sub100_after_hundred: Option<&str>,
    sub100_tail: Option<&str>,
) -> Option<String> {
    let mut branches = Vec::new();
    if let Some(h) = hundreds {
        if let Some(s) = sub100_after_hundred {
            branches.push(format!(r"{h}(?:\s+{s})?"));
        } else {
            branches.push(h.to_string());
        }
    }
    if let Some(s) = sub100_tail {
        branches.push(s.to_string());
    }
    if branches.is_empty() {
        None
    } else {
        Some(format!("(?:{})", branches.join("|")))
    }
}
