//! Pruebas de integración del Integrante 3: morfología y parser español -> IR.
//!
//! A diferencia de las pruebas unitarias del parser, estas cargan el vocabulario
//! real desde SQLite y atraviesan normalizador, lexer y corrector antes de parsear.

use axios_translator::db;
use axios_translator::frontend::{self, parser, sqlite_lexicon::SqliteGrammarLexicon};
use axios_translator::ir::{Argument, Ir, NounPhrase, Quantity, SemanticSentence, Tense};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(name)
}

fn initial_db() -> Connection {
    let mut conn = db::open_in_memory().unwrap();
    for file in [
        "manual_v0.7.txt",
        "deducciones_equipo.txt",
        "espanol_base.txt",
    ] {
        db::load_file(&mut conn, &data(file)).unwrap();
    }
    conn
}

fn parse_sqlite(conn: &Connection, input: &str) -> Result<Ir, parser::ParseError> {
    let frontend = frontend::analyze_sqlite(conn, input).unwrap();
    let grammar = SqliteGrammarLexicon::load(conn).unwrap();
    parser::parse(&frontend.tokens, &grammar)
}

fn pronoun(key: &str) -> Option<Argument> {
    Some(Argument::Pronoun(key.to_string()))
}

fn sentence(ir: Ir) -> SemanticSentence {
    match ir {
        Ir::Sentence(sentence) => sentence,
        Ir::Question(question) => question.sentence,
    }
}

#[test]
fn sujeto_tacito_y_perifrasis_se_resuelven_desde_sqlite() {
    let conn = initial_db();

    let Ir::Question(present) = parse_sqlite(&conn, "cuando llegan?").unwrap() else {
        panic!("se esperaba una pregunta");
    };
    assert_eq!(present.adjunct.as_deref(), Some("CUANDO"));
    assert_eq!(present.sentence.tense, Tense::Present);
    assert_eq!(present.sentence.subject, pronoun("ELLOS"));

    let Ir::Question(future) = parse_sqlite(&conn, "cuando van a llegar?").unwrap() else {
        panic!("se esperaba una pregunta");
    };
    assert_eq!(future.adjunct.as_deref(), Some("CUANDO"));
    assert_eq!(future.sentence.tense, Tense::Future);
    assert_eq!(future.sentence.verb, "VENIR");
    assert_eq!(future.sentence.subject, pronoun("ELLOS"));
}

#[test]
fn primera_persona_negacion_y_cliticos_llegan_al_ir() {
    let conn = initial_db();

    let affirmative = sentence(parse_sqlite(&conn, "Queremos paz").unwrap());
    assert_eq!(affirmative.tense, Tense::Present);
    assert_eq!(affirmative.verb, "QUERER");
    assert_eq!(affirmative.subject, pronoun("NOSOTROS"));
    assert_eq!(
        affirmative.object,
        Some(Argument::Noun(NounPhrase::new("PAZ")))
    );

    let negative = sentence(parse_sqlite(&conn, "No vimos ninguna nave").unwrap());
    assert!(negative.negated);
    assert_eq!(negative.tense, Tense::Past);
    assert_eq!(negative.verb, "VER");
    assert_eq!(negative.subject, pronoun("NOSOTROS"));
    assert_eq!(
        negative.object,
        Some(Argument::Noun(NounPhrase::new("NAVE")))
    );

    let doubled = sentence(parse_sqlite(&conn, "No los vimos a ustedes").unwrap());
    assert!(doubled.negated);
    assert_eq!(doubled.subject, pronoun("NOSOTROS"));
    assert_eq!(doubled.object, pronoun("USTEDES"));
}

#[test]
fn posesivo_cantidad_plural_e_interrogativo_se_conservan() {
    let conn = initial_db();

    let possessive = sentence(parse_sqlite(&conn, "Visitaron el mundo de ellos").unwrap());
    assert_eq!(possessive.subject, pronoun("ELLOS"));
    let Some(Argument::Noun(world)) = possessive.object else {
        panic!("se esperaba el mundo como objeto");
    };
    assert_eq!(world.noun, "PLANETA");
    assert_eq!(world.possessor.as_deref(), Some("ELLOS"));

    let quantified = sentence(parse_sqlite(&conn, "Quince naves llegaron").unwrap());
    let Some(Argument::Noun(naves)) = quantified.subject else {
        panic!("se esperaban las naves como sujeto");
    };
    assert_eq!(naves.noun, "NAVE");
    assert_eq!(naves.quantity, Some(Quantity::Exact(15)));
    assert!(naves.is_plural());

    let Ir::Question(question) = parse_sqlite(&conn, "Cuantas naves llegaron?").unwrap() else {
        panic!("se esperaba una pregunta");
    };
    let Some(Argument::Noun(ref naves)) = question.sentence.subject else {
        panic!("se esperaban las naves como sujeto interrogado");
    };
    assert_eq!(naves.quantity, Some(Quantity::Unknown));
    assert_eq!(question.wh_word(), Some("CUANTOS"));
}

#[test]
fn posesivos_y_plurales_adicionales_se_cargan_desde_sqlite() {
    let conn = initial_db();

    let homes = sentence(parse_sqlite(&conn, "Nuestros hogares esperan").unwrap());
    let Some(Argument::Noun(homes)) = homes.subject else {
        panic!("se esperaban los hogares como sujeto");
    };
    assert_eq!(homes.noun, "HOGAR");
    assert!(homes.plural);
    assert_eq!(homes.possessor.as_deref(), Some("NOSOTROS"));

    let error = parse_sqlite(&conn, "Cuando vienen sus naves?").unwrap_err();
    assert!(error.message.contains("posesivo ambiguo"));
    assert_eq!(error.span.column, 16); // El normalizador antepone «¿».

    for (input, expected) in [("Llegaron mundos", "PLANETA"), ("Llegaron criaturas", "CRIATURA")] {
        let clause = sentence(parse_sqlite(&conn, input).unwrap());
        let Some(Argument::Noun(noun)) = clause.subject else {
            panic!("se esperaba un sujeto nominal para {input}");
        };
        assert_eq!(noun.noun, expected);
        assert!(noun.plural);
    }
}

#[test]
fn posesivos_ambiguos_no_generan_traducciones() {
    let conn = initial_db();
    for input in ["Visitaron su mundo", "Cuando vienen sus naves?"] {
        let out = axios_translator::translate(&conn, input);
        assert!(out.record.error_reason.as_deref().unwrap().contains("posesivo ambiguo"));
        assert!(out.record.kethari.output.is_none());
        assert!(out.record.ozh.output.is_none());
    }
}

#[test]
fn de_mas_pronombre_se_convierte_en_poseedor() {
    let conn = initial_db();

    let Ir::Question(question) =
        parse_sqlite(&conn, "Donde esta la nave de ustedes?").unwrap()
    else {
        panic!("se esperaba una pregunta");
    };
    let Some(Argument::Noun(nave)) = question.sentence.subject else {
        panic!("se esperaba la nave como sujeto");
    };
    assert_eq!(nave.noun, "NAVE");
    assert_eq!(nave.possessor.as_deref(), Some("USTEDES"));
    assert_eq!(question.adjunct.as_deref(), Some("DONDE"));

    let output = axios_translator::translate(&conn, "Donde esta la nave de ustedes?");
    assert!(output.record.error_reason.is_none(), "{:?}", output.record.error_reason);
    assert!(output.record.kethari.valid);
    assert!(output.record.ozh.valid);
}

#[test]
fn ninguno_sin_no_se_rechaza_en_su_span() {
    let conn = initial_db();
    let error = parse_sqlite(&conn, "Vimos ninguna nave").unwrap_err();

    assert_eq!(error.span.line, 1);
    assert_eq!(error.span.column, 7);
    assert!(error.message.contains("requiere la negación"), "{error}");
}

#[test]
fn translate_ejecuta_parser_generadores_y_validadores() {
    let conn = initial_db();
    let output = axios_translator::translate(&conn, "cuando van a llegar?");

    assert!(
        output.record.error_reason.is_none(),
        "{:?}",
        output.record.error_reason
    );
    assert!(output.record.kethari.valid);
    assert!(output.record.ozh.valid);
    assert!(output
        .trace
        .iter()
        .any(|stage| stage.name == "Parser español"));
    assert!(output.trace.iter().any(|stage| stage.name == "IR"));
}
