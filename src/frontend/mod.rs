//! Procesamiento de la entrada en espanol.

pub mod lexer;
pub mod morphology;
pub mod normalizer;
pub mod parser;
pub mod spellchecker;
pub mod sqlite_lexicon;
pub mod token;

use lexer::LexError;
use normalizer::Normalizer;
use rusqlite::Connection;
use spellchecker::{SpanishLexicon, SqliteSpanishLexicon};
use std::fmt;
use token::{Token, reconstruct_text};

#[derive(Debug)]
pub enum FrontendError {
    Lex(LexError),
    Db(rusqlite::Error),
}

impl fmt::Display for FrontendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrontendError::Lex(e) => write!(f, "{e}"),
            FrontendError::Db(e) => write!(f, "error de base de datos: {e}"),
        }
    }
}

impl std::error::Error for FrontendError {}

impl From<LexError> for FrontendError {
    fn from(e: LexError) -> Self {
        FrontendError::Lex(e)
    }
}

impl From<rusqlite::Error> for FrontendError {
    fn from(e: rusqlite::Error) -> Self {
        FrontendError::Db(e)
    }
}

/// Salida del frontend tras normalizar, tokenizar y corregir la entrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendResult {
    pub normalized: String,
    pub corrected: String,
    pub tokens: Vec<Token>,
}

/// Ejecuta normalizador, lexer AFD y corrector usando cualquier `SpanishLexicon`.
pub fn analyze_with_lexicon<L: SpanishLexicon + ?Sized>(
    normalizer: &Normalizer,
    lexicon: &L,
    input: &str,
) -> Result<FrontendResult, LexError> {
    let normalized = normalizer.normalize(input);
    let raw_tokens = lexer::tokenize(&normalized)?;
    let tokens = spellchecker::correct_tokens(lexicon, raw_tokens);
    let corrected = reconstruct_text(&tokens);
    Ok(FrontendResult {
        normalized,
        corrected,
        tokens,
    })
}

/// Ejecuta el frontend completo consultando numerales y vocabulario vigente en SQLite.
pub fn analyze_sqlite(conn: &Connection, input: &str) -> Result<FrontendResult, FrontendError> {
    let normalizer = Normalizer::from_sqlite(conn)?;
    let lexicon = SqliteSpanishLexicon::from_connection(conn)?;
    Ok(analyze_with_lexicon(&normalizer, &lexicon, input)?)
}
