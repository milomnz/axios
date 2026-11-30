pub mod cli;
pub mod db;
pub mod error;
pub mod frontend;

use db::{LanguageRecord, QuestionRecord};
use frontend::{lexer, normalizer::Normalizer, spellchecker::{self, SqliteSpanishLexicon}, token};
use rusqlite::Connection;

/// Salida de una fase, para el modo traza.
#[derive(Debug, Clone)]
pub struct Stage {
    pub name: String,
    pub output: String,
}

/// Resultado del pipeline. Lo que la CLI necesita para mostrar y registrar.
#[derive(Debug, Clone, Default)]
pub struct PipelineOutput {
    pub record: QuestionRecord,
    pub trace: Vec<Stage>,
}

/// Traduce una pregunta en español a Kethari y Ozh.
///
/// Aqui se encadenan las fases: normalizador, lexer, corrector, morfologia,
/// parser, IR, generadores y validadores. Mientras una fase no este integrada,
/// la pregunta se rechaza con el motivo y queda registrada igual.
pub fn translate(conn: &Connection, input: &str) -> PipelineOutput {
    let mut trace = Vec::new();
    let mut record = QuestionRecord {
        kethari: LanguageRecord::default(),
        ozh: LanguageRecord::default(),
        ..Default::default()
    };

    let norm = match Normalizer::from_sqlite(conn) {
        Ok(n) => n,
        Err(e) => {
            record.error_reason = Some(format!("error al cargar numerales: {e}"));
            return PipelineOutput { record, trace };
        }
    };

    let normalized = norm.normalize(input);
    trace.push(Stage { name: "Normalizador".into(), output: normalized.clone() });
    record.normalized = Some(normalized.clone());

    let raw_tokens = match lexer::tokenize(&normalized) {
        Ok(tokens) => {
            let summary = tokens.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
            trace.push(Stage { name: "Lexer".into(), output: summary });
            tokens
        }
        Err(e) => {
            trace.push(Stage { name: "Lexer".into(), output: format!("error: {e}") });
            record.error_reason = Some(e.to_string());
            return PipelineOutput { record, trace };
        }
    };

    let lexicon = match SqliteSpanishLexicon::from_connection(conn) {
        Ok(lex) => lex,
        Err(e) => {
            record.error_reason = Some(format!("error al cargar vocabulario español: {e}"));
            return PipelineOutput { record, trace };
        }
    };

    let corrected_tokens = spellchecker::correct_tokens(&lexicon, raw_tokens);
    let corrected = token::reconstruct_text(&corrected_tokens);
    trace.push(Stage { name: "Corrector".into(), output: corrected.clone() });
    record.corrected = Some(corrected);
    record.error_reason = Some("el analizador sintactico del español todavia no esta integrado".into());

    PipelineOutput { record, trace }
}
