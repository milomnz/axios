//! Definición de tokens y spans para el frontend en español.

use std::fmt;

/// Posición exacta de un token en la cadena de entrada del lexer.
///
/// - `start` y `end` son desplazamientos en bytes UTF-8 (`&input[start..end]`).
/// - `line` y `column` son posiciones 1-indexadas contadas en caracteres Unicode (`char`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

impl Span {
    pub fn new(start: usize, end: usize, line: usize, column: usize) -> Self {
        Self {
            start,
            end,
            line,
            column,
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "línea {}, columna {}", self.line, self.column)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Word,              // Palabras (verbos, sustantivos, pronombres, etc.)
    Number(u16),       // Valores numéricos resueltos (0 a 9999)
    QuestionMarkOpen,  // ¿
    QuestionMarkClose, // ?
    Eof,               // Fin de entrada
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub span: Span,
    pub was_corrected: bool, // Útil para el modo traza e historial de correcciones
}

impl Token {
    pub fn new(kind: TokenKind, lexeme: impl Into<String>, span: Span) -> Self {
        Self {
            kind,
            lexeme: lexeme.into(),
            span,
            was_corrected: false,
        }
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mark = if self.was_corrected { "*" } else { "" };
        match self.kind {
            TokenKind::Word => write!(
                f,
                "Word({}{})@{}:{}",
                self.lexeme, mark, self.span.line, self.span.column
            ),
            TokenKind::Number(n) => {
                write!(f, "Number({})@{}:{}", n, self.span.line, self.span.column)
            }
            TokenKind::QuestionMarkOpen => write!(
                f,
                "QuestionMarkOpen(¿)@{}:{}",
                self.span.line, self.span.column
            ),
            TokenKind::QuestionMarkClose => write!(
                f,
                "QuestionMarkClose(?)@{}:{}",
                self.span.line, self.span.column
            ),
            TokenKind::Eof => write!(f, "Eof@{}:{}", self.span.line, self.span.column),
        }
    }
}

/// Reconstruye el texto limpio a partir del flujo de tokens.
///
/// No inserta espacios después de `¿` ni antes de `?`, y separa palabras o
/// números consecutivos (así como `?` seguido de `¿`) con un espacio simple.
pub fn reconstruct_text(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut prev: Option<(&TokenKind, usize)> = None;

    for token in tokens {
        if matches!(token.kind, TokenKind::Eof) {
            continue;
        }
        if let Some((prev_kind, prev_line)) = prev {
            if token.span.line > prev_line {
                for _ in prev_line..token.span.line {
                    out.push('\n');
                }
            } else if !matches!(token.kind, TokenKind::QuestionMarkClose)
                && !matches!(prev_kind, TokenKind::QuestionMarkOpen)
            {
                out.push(' ');
            }
        }
        match token.kind {
            TokenKind::QuestionMarkOpen => out.push('¿'),
            TokenKind::QuestionMarkClose => out.push('?'),
            TokenKind::Word | TokenKind::Number(_) => out.push_str(&token.lexeme),
            TokenKind::Eof => {}
        }
        prev = Some((&token.kind, token.span.line));
    }

    out
}
