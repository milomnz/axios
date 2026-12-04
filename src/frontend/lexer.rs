//! Analizador léxico manual implementado como Autómata Finito Determinista (AFD).
//!
//! Definición formal del AFD:
//! - Q = { Start, Word, Number } (más aceptación implícita de delimitadores y EOF)
//! - Σ = Letras españolas (a-z, A-Z, ñ, Ñ, vocales con tilde/diéresis), dígitos (0-9),
//!       signos de interrogación ('¿', '?') y espacios (' ', '\t', '\r', '\n').
//! - q₀ = Start
//! - F = { Start, Word, Number } al alcanzar EOF o un separador válido.
//! - δ:
//!   - Start  --espacio--> Start
//!   - Start  --'¿'/'?'--> Start (emite QuestionMarkOpen / QuestionMarkClose)
//!   - Start  --letra----> Word
//!   - Start  --dígito---> Number
//!   - Word   --letra----> Word
//!   - Word   --espacio--> Start (emite Word)
//!   - Word   --'¿'/'?'--> Start (emite Word y luego signo)
//!   - Word   --dígito---> Error(InvalidWord)
//!   - Number --dígito---> Number
//!   - Number --espacio--> Start (emite Number(0..=9999) o Error(NumberOutOfRange))
//!   - Number --'¿'/'?'--> Start (emite Number(0..=9999) y luego signo)
//!   - Number --letra----> Error(InvalidNumber)
//!
//! Implementado carácter a carácter sobre `char_indices()`, sin expresiones regulares.

use crate::frontend::token::{Span, Token, TokenKind};
use std::fmt;
use std::iter::Peekable;
use std::str::CharIndices;

/// Errores léxicos detectados por el AFD con su ubicación exacta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexError {
    UnexpectedChar { ch: char, span: Span },
    NumberOutOfRange { lexeme: String, span: Span },
    InvalidNumber { lexeme: String, span: Span },
    InvalidWord { lexeme: String, span: Span },
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LexError::UnexpectedChar { ch, span } => {
                write!(f, "carácter inesperado '{ch}' en {span}")
            }
            LexError::NumberOutOfRange { lexeme, span } => {
                write!(
                    f,
                    "número fuera de rango (máximo 9999): «{lexeme}» en {span}"
                )
            }
            LexError::InvalidNumber { lexeme, span } => {
                write!(f, "número mal formado «{lexeme}» en {span}")
            }
            LexError::InvalidWord { lexeme, span } => {
                write!(f, "palabra con dígitos mezclados «{lexeme}» en {span}")
            }
        }
    }
}

impl std::error::Error for LexError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Start,
    Word {
        start_byte: usize,
        start_line: usize,
        start_col: usize,
    },
    Number {
        start_byte: usize,
        start_line: usize,
        start_col: usize,
    },
}

/// Analizador léxico AFD sobre una cadena UTF-8.
pub struct Lexer<'a> {
    input: &'a str,
    state: State,
    line: usize,
    col: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            state: State::Start,
            line: 1,
            col: 1,
        }
    }

    /// Ejecuta el AFD de principio a fin y retorna el flujo de tokens terminado en `Eof`.
    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        let mut chars = self.input.char_indices().peekable();

        while let Some((byte_idx, ch)) = chars.next() {
            match self.state {
                State::Start => self.step_start(byte_idx, ch, &mut tokens)?,
                State::Word {
                    start_byte,
                    start_line,
                    start_col,
                } => {
                    if is_spanish_letter(ch) {
                        self.col += 1;
                    } else if is_space(ch) {
                        self.emit_word(start_byte, byte_idx, start_line, start_col, &mut tokens);
                        self.state = State::Start;
                        self.advance_space(ch);
                    } else if ch == '¿' || ch == '?' {
                        self.emit_word(start_byte, byte_idx, start_line, start_col, &mut tokens);
                        self.state = State::Start;
                        self.emit_question_mark(byte_idx, ch, &mut tokens);
                    } else if is_digit(ch) {
                        let (end_byte, lexeme) =
                            consume_alnum(self.input, start_byte, byte_idx, ch, &mut chars);
                        return Err(LexError::InvalidWord {
                            lexeme,
                            span: Span::new(start_byte, end_byte, start_line, start_col),
                        });
                    } else {
                        return Err(LexError::UnexpectedChar {
                            ch,
                            span: Span::new(
                                byte_idx,
                                byte_idx + ch.len_utf8(),
                                self.line,
                                self.col,
                            ),
                        });
                    }
                }
                State::Number {
                    start_byte,
                    start_line,
                    start_col,
                } => {
                    if is_digit(ch) {
                        self.col += 1;
                    } else if is_space(ch) {
                        self.emit_number(start_byte, byte_idx, start_line, start_col, &mut tokens)?;
                        self.state = State::Start;
                        self.advance_space(ch);
                    } else if ch == '¿' || ch == '?' {
                        self.emit_number(start_byte, byte_idx, start_line, start_col, &mut tokens)?;
                        self.state = State::Start;
                        self.emit_question_mark(byte_idx, ch, &mut tokens);
                    } else if is_spanish_letter(ch) {
                        let (end_byte, lexeme) =
                            consume_alnum(self.input, start_byte, byte_idx, ch, &mut chars);
                        return Err(LexError::InvalidNumber {
                            lexeme,
                            span: Span::new(start_byte, end_byte, start_line, start_col),
                        });
                    } else {
                        return Err(LexError::UnexpectedChar {
                            ch,
                            span: Span::new(
                                byte_idx,
                                byte_idx + ch.len_utf8(),
                                self.line,
                                self.col,
                            ),
                        });
                    }
                }
            }
        }

        let end_byte = self.input.len();
        match self.state {
            State::Start => {}
            State::Word {
                start_byte,
                start_line,
                start_col,
            } => {
                self.emit_word(start_byte, end_byte, start_line, start_col, &mut tokens);
            }
            State::Number {
                start_byte,
                start_line,
                start_col,
            } => {
                self.emit_number(start_byte, end_byte, start_line, start_col, &mut tokens)?;
            }
        }

        tokens.push(Token::new(
            TokenKind::Eof,
            "",
            Span::new(end_byte, end_byte, self.line, self.col),
        ));
        Ok(tokens)
    }

    fn step_start(
        &mut self,
        byte_idx: usize,
        ch: char,
        tokens: &mut Vec<Token>,
    ) -> Result<(), LexError> {
        if is_space(ch) {
            self.advance_space(ch);
        } else if ch == '¿' || ch == '?' {
            self.emit_question_mark(byte_idx, ch, tokens);
        } else if is_spanish_letter(ch) {
            self.state = State::Word {
                start_byte: byte_idx,
                start_line: self.line,
                start_col: self.col,
            };
            self.col += 1;
        } else if is_digit(ch) {
            self.state = State::Number {
                start_byte: byte_idx,
                start_line: self.line,
                start_col: self.col,
            };
            self.col += 1;
        } else {
            return Err(LexError::UnexpectedChar {
                ch,
                span: Span::new(byte_idx, byte_idx + ch.len_utf8(), self.line, self.col),
            });
        }
        Ok(())
    }

    fn advance_space(&mut self, ch: char) {
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
    }

    fn emit_question_mark(&mut self, byte_idx: usize, ch: char, tokens: &mut Vec<Token>) {
        let kind = if ch == '¿' {
            TokenKind::QuestionMarkOpen
        } else {
            TokenKind::QuestionMarkClose
        };
        let span = Span::new(byte_idx, byte_idx + ch.len_utf8(), self.line, self.col);
        tokens.push(Token::new(kind, ch.to_string(), span));
        self.col += 1;
    }

    fn emit_word(
        &self,
        start_byte: usize,
        end_byte: usize,
        start_line: usize,
        start_col: usize,
        tokens: &mut Vec<Token>,
    ) {
        let lexeme = &self.input[start_byte..end_byte];
        let span = Span::new(start_byte, end_byte, start_line, start_col);
        tokens.push(Token::new(TokenKind::Word, lexeme, span));
    }

    fn emit_number(
        &self,
        start_byte: usize,
        end_byte: usize,
        start_line: usize,
        start_col: usize,
        tokens: &mut Vec<Token>,
    ) -> Result<(), LexError> {
        let lexeme = &self.input[start_byte..end_byte];
        let span = Span::new(start_byte, end_byte, start_line, start_col);
        let value = lexeme
            .parse::<u16>()
            .ok()
            .filter(|&n| n <= 9999)
            .ok_or_else(|| LexError::NumberOutOfRange {
                lexeme: lexeme.to_string(),
                span,
            })?;
        tokens.push(Token::new(TokenKind::Number(value), lexeme, span));
        Ok(())
    }
}

/// Función de conveniencia que ejecuta el AFD sobre `input`.
pub fn tokenize(input: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(input).tokenize()
}

fn consume_alnum(
    input: &str,
    start_byte: usize,
    current_byte: usize,
    current_ch: char,
    chars: &mut Peekable<CharIndices<'_>>,
) -> (usize, String) {
    let mut end_byte = current_byte + current_ch.len_utf8();
    while let Some(&(next_byte, next_ch)) = chars.peek() {
        if is_spanish_letter(next_ch) || is_digit(next_ch) {
            end_byte = next_byte + next_ch.len_utf8();
            chars.next();
        } else {
            break;
        }
    }
    (end_byte, input[start_byte..end_byte].to_string())
}

fn is_spanish_letter(c: char) -> bool {
    matches!(
        c,
        'a'..='z'
            | 'A'..='Z'
            | 'ñ'
            | 'Ñ'
            | 'á'
            | 'é'
            | 'í'
            | 'ó'
            | 'ú'
            | 'ü'
            | 'Á'
            | 'É'
            | 'Í'
            | 'Ó'
            | 'Ú'
            | 'Ü'
    )
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}
