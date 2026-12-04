//! Pruebas del frontend en español (Integrante 2):
//! Normalizador (regex), Lexer AFD manual (char_indices) y Corrector Levenshtein (Mock + SQLite).

use axios_translator::db;
use axios_translator::frontend::lexer::{self, LexError};
use axios_translator::frontend::normalizer::{self, Normalizer};
use axios_translator::frontend::spellchecker::{
    self, SpanishLexicon, SqliteSpanishLexicon, levenshtein_distance,
};
use axios_translator::frontend::token::{Span, Token, TokenKind, reconstruct_text};
use axios_translator::frontend::{self};
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;

fn data(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(name)
}

fn initial_db() -> Connection {
    let mut conn = db::open_in_memory().unwrap();
    for f in [
        "manual_v0.7.txt",
        "deducciones_equipo.txt",
        "espanol_base.txt",
        "senales_semana1.txt",
    ] {
        db::load_file(&mut conn, &data(f)).unwrap();
    }
    conn
}

struct MockLexicon {
    words: HashSet<String>,
}

impl MockLexicon {
    fn from_slice(items: &[&str]) -> Self {
        Self {
            words: items.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl SpanishLexicon for MockLexicon {
    fn exists(&self, word: &str) -> bool {
        self.words.contains(word)
    }

    fn valid_words(&self) -> Vec<String> {
        let mut v: Vec<String> = self.words.iter().cloned().collect();
        v.sort();
        v
    }
}

#[test]
fn normalizador_convierte_numeros_en_palabras() {
    assert_eq!(normalizer::normalize("cero"), "0");
    assert_eq!(normalizer::normalize("uno"), "1");
    assert_eq!(normalizer::normalize("dos mil quince"), "2015");
    assert_eq!(normalizer::normalize("novecientos noventa y nueve"), "999");
    assert_eq!(
        normalizer::normalize("nueve mil novecientos noventa y nueve"),
        "9999"
    );
    assert_eq!(normalizer::normalize("quinientas veintiuna"), "521");
    assert_eq!(normalizer::normalize("diez y seis"), "16");
    assert_eq!(normalizer::normalize("veinte y cinco"), "25");
    assert_eq!(normalizer::normalize("un mil"), "1000");

    let conn = initial_db();
    let norm = Normalizer::from_sqlite(&conn).unwrap();
    assert_eq!(norm.normalize("dos mil quince naves"), "2015 naves");
    assert_eq!(
        norm.normalize("Llegaron 9.999 naves."),
        "llegaron 9999 naves"
    );
}

#[test]
fn normalizador_preserva_articulos_un_y_una() {
    assert_eq!(
        normalizer::normalize("¿Es él una criatura?"),
        "¿es el una criatura?"
    );
    assert_eq!(
        normalizer::normalize("Enviamos un mensaje."),
        "enviamos un mensaje"
    );
    assert_eq!(normalizer::normalize("treinta y una naves"), "31 naves");
    assert_eq!(normalizer::normalize("ciento un años"), "101 años");
}

#[test]
fn normalizador_no_combina_numeros_no_combinables() {
    assert_eq!(
        normalizer::normalize("entre treinta y cuarenta"),
        "entre 30 y 40"
    );
    assert_eq!(normalizer::normalize("uno y dos"), "1 y 2");
    assert_eq!(
        normalizer::normalize("enviamos veinte y llegaron diez"),
        "enviamos 20 y llegaron 10"
    );
}

#[test]
fn normalizador_estandariza_signos_y_conserva_enie() {
    assert_eq!(normalizer::normalize("cuando llegan?"), "¿cuando llegan?");
    assert_eq!(normalizer::normalize("¿cuando llegan"), "¿cuando llegan?");
    assert_eq!(
        normalizer::normalize("¿¿Cuándo   llegan??"),
        "¿cuando llegan?"
    );
    assert_eq!(
        normalizer::normalize("¿Cuántos años pasarán?"),
        "¿cuantos años pasaran?"
    );
    assert_eq!(normalizer::normalize("Queremos paz."), "queremos paz");
    assert_eq!(
        normalizer::normalize("¿Cuándo vienen? Quién habla?"),
        "¿cuando vienen? ¿quien habla?"
    );
}

#[test]
fn lexer_afd_produce_tokens_y_spans_exactos() {
    let input = "¿cuando llegan 2015 naves?";
    let tokens = lexer::tokenize(input).unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::new(TokenKind::QuestionMarkOpen, "¿", Span::new(0, 2, 1, 1)),
            Token::new(TokenKind::Word, "cuando", Span::new(2, 8, 1, 2)),
            Token::new(TokenKind::Word, "llegan", Span::new(9, 15, 1, 9)),
            Token::new(TokenKind::Number(2015), "2015", Span::new(16, 20, 1, 16)),
            Token::new(TokenKind::Word, "naves", Span::new(21, 26, 1, 21)),
            Token::new(TokenKind::QuestionMarkClose, "?", Span::new(26, 27, 1, 26)),
            Token::new(TokenKind::Eof, "", Span::new(27, 27, 1, 27)),
        ]
    );
    assert_eq!(reconstruct_text(&tokens), input);

    // Verifica que `ñ` (2 bytes, 1 char) mantiene la columna exacta para `?`.
    let enie_input = "¿cuantos años?";
    let enie_tokens = lexer::tokenize(enie_input).unwrap();
    assert_eq!(enie_tokens[2].lexeme, "años");
    assert_eq!(enie_tokens[2].span, Span::new(10, 15, 1, 10));
    assert_eq!(enie_tokens[3].kind, TokenKind::QuestionMarkClose);
    assert_eq!(enie_tokens[3].span, Span::new(15, 16, 1, 14));

    // Entrada multilínea.
    let multi = "hola\nmundo 7?";
    let multi_tokens = lexer::tokenize(multi).unwrap();
    assert_eq!(multi_tokens[0].span, Span::new(0, 4, 1, 1));
    assert_eq!(multi_tokens[1].span, Span::new(5, 10, 2, 1));
    assert_eq!(multi_tokens[2].kind, TokenKind::Number(7));
    assert_eq!(multi_tokens[2].span, Span::new(11, 12, 2, 7));
    assert_eq!(multi_tokens[3].kind, TokenKind::QuestionMarkClose);
    assert_eq!(multi_tokens[3].span, Span::new(12, 13, 2, 8));
}

#[test]
fn lexer_rechaza_entradas_invalidas_con_posicion() {
    assert_eq!(
        lexer::tokenize("10000"),
        Err(LexError::NumberOutOfRange {
            lexeme: "10000".into(),
            span: Span::new(0, 5, 1, 1),
        })
    );

    let normalized_over = normalizer::normalize("diez mil");
    assert_eq!(normalized_over, "10000");
    assert!(matches!(
        lexer::tokenize(&normalized_over),
        Err(LexError::NumberOutOfRange { .. })
    ));

    assert_eq!(
        lexer::tokenize("hola @ mundo"),
        Err(LexError::UnexpectedChar {
            ch: '@',
            span: Span::new(5, 6, 1, 6),
        })
    );

    assert_eq!(
        lexer::tokenize("¿15abc?"),
        Err(LexError::InvalidNumber {
            lexeme: "15abc".into(),
            span: Span::new(2, 7, 1, 2),
        })
    );

    assert_eq!(
        lexer::tokenize("nave2"),
        Err(LexError::InvalidWord {
            lexeme: "nave2".into(),
            span: Span::new(0, 5, 1, 1),
        })
    );
}

#[test]
fn distancia_levenshtein_propia() {
    assert_eq!(levenshtein_distance("cuando", "cuando"), 0);
    assert_eq!(levenshtein_distance("ano", "año"), 1);
    assert_eq!(levenshtein_distance("kuando", "cuando"), 1);
    assert_eq!(levenshtein_distance("yegan", "llegan"), 2);
    assert_eq!(levenshtein_distance("", "paz"), 3);
}

#[test]
fn corrector_con_mock_lexicon() {
    let mock = MockLexicon::from_slice(&["cuando", "llegan", "naves", "año", "uno", "paz"]);
    let tokens = lexer::tokenize("¿kuando yegan 2015 nabes ano?").unwrap();
    let corrected = spellchecker::correct_tokens(&mock, tokens);

    assert_eq!(
        reconstruct_text(&corrected),
        "¿cuando llegan 2015 naves año?"
    );
    assert!(!corrected[0].was_corrected); // ¿
    assert!(corrected[1].was_corrected); // kuando -> cuando
    assert!(corrected[2].was_corrected); // yegan -> llegan
    assert!(!corrected[3].was_corrected); // 2015 (número intacto)
    assert!(corrected[4].was_corrected); // nabes -> naves
    assert!(corrected[5].was_corrected); // ano -> año (desempate ñ/n frente a uno)
}

#[test]
fn corrector_con_sqlite_no_altera_validas_y_corrige_errores() {
    let conn = initial_db();
    let lexicon = SqliteSpanishLexicon::from_connection(&conn).unwrap();

    // Palabras válidas (incluyendo conjugaciones regulares, irregulares, plurales y funcionales) jamás se alteran.
    let valid_sentence =
        "¿cuando llegan llegaron vendran naves mensajes año años luces el una 2015?";
    let valid_tokens = lexer::tokenize(valid_sentence).unwrap();
    let checked_valid = spellchecker::correct_tokens(&lexicon, valid_tokens);
    assert!(
        checked_valid.iter().all(|t| !t.was_corrected),
        "alteró palabra válida: {checked_valid:?}"
    );
    assert_eq!(reconstruct_text(&checked_valid), valid_sentence);

    // Errores de tipeo reales.
    let typos = lexer::tokenize("¿kuando yegan ano anos nabes mensage kien 2015?").unwrap();
    let fixed = spellchecker::correct_tokens(&lexicon, typos);
    assert_eq!(
        reconstruct_text(&fixed),
        "¿cuando llegan año años naves mensaje quien 2015?"
    );
    assert!(fixed[1].was_corrected);
    assert!(fixed[2].was_corrected);
    assert!(fixed[3].was_corrected);
    assert!(fixed[4].was_corrected);
    assert!(fixed[5].was_corrected);
    assert!(fixed[6].was_corrected);
    assert!(fixed[7].was_corrected);
    assert!(!fixed[8].was_corrected); // Number(2015)

    // Palabras ajenas largas no se inventan ni se fuerzan.
    let unknown = lexer::tokenize("helicoptero presidente").unwrap();
    let checked_unknown = spellchecker::correct_tokens(&lexicon, unknown);
    assert_eq!(reconstruct_text(&checked_unknown), "helicoptero presidente");
    assert!(checked_unknown.iter().all(|t| !t.was_corrected));

    // Caso de README.md: "cuando yegan" -> "cuando llegan".
    let readme_case = lexer::tokenize("cuando yegan").unwrap();
    let readme_fixed = spellchecker::correct_tokens(&lexicon, readme_case);
    assert_eq!(reconstruct_text(&readme_fixed), "cuando llegan");
}

#[test]
fn corrector_incorpora_cambios_de_semana2_sin_recompilar() {
    let mut conn = initial_db();
    db::load_file(&mut conn, &data("senales_semana2.txt")).unwrap();
    let lexicon = SqliteSpanishLexicon::from_connection(&conn).unwrap();

    let tokens = lexer::tokenize("teritorio").unwrap();
    let fixed = spellchecker::correct_tokens(&lexicon, tokens);
    assert_eq!(fixed[0].lexeme, "territorio");
    assert!(fixed[0].was_corrected);
}

#[test]
fn pipeline_completo_frontend_y_translate() {
    let conn = initial_db();
    let res = frontend::analyze_sqlite(&conn, "kuando yegan dos mil quince nabes?").unwrap();
    assert_eq!(res.normalized, "¿kuando yegan 2015 nabes?");
    assert_eq!(res.corrected, "¿cuando llegan 2015 naves?");

    let out = axios_translator::translate(&conn, "kuando yegan dos mil quince nabes?");
    assert_eq!(
        out.record.normalized.as_deref(),
        Some("¿kuando yegan 2015 nabes?")
    );
    assert_eq!(
        out.record.corrected.as_deref(),
        Some("¿cuando llegan 2015 naves?")
    );
    let stage_names: Vec<&str> = out.trace.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        stage_names,
        [
            "Normalizador",
            "Lexer",
            "Corrector",
            "Parser español",
            "IR",
            "Generador Kethari",
            "Validador Kethari",
            "Generador Ozh",
            "Validador Ozh",
        ]
    );
    assert!(out.record.error_reason.is_none());
    assert!(out.record.kethari.valid);
    assert!(out.record.ozh.valid);

    // Error léxico queda reflejado en el pipeline.
    let out_err = axios_translator::translate(&conn, "diez mil naves");
    assert_eq!(out_err.record.normalized.as_deref(), Some("10000 naves"));
    assert!(out_err.record.corrected.is_none());
    assert!(
        out_err
            .record
            .error_reason
            .as_deref()
            .unwrap()
            .contains("9999")
    );
}
