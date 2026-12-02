//! Analizador sintáctico del español (Integrante 3).
//!
//! Convierte el flujo de `Token` ya corregido en el `Ir` que leen los generadores.
//! La gramática está en `docs/bnf.md`; cada `parse_*` implementa un no terminal.
//!
//! Qué NO está escrito aquí: palabras del español. Todo lo léxico (categorías,
//! desinencias, valencia, personas de los pronombres) se pide al léxico mediante
//! el trait `GrammarLexicon`; la implementación real consulta SQLite.
//! Lo único fijo son las claves del contrato del IR (`CUANDO`, `DONDE`, `CUANTOS`,
//! `QUIEN`, `USTEDES`).

use crate::frontend::morphology::{self, Number, Person, VerbAnalysis, VerbLexicon};
use crate::frontend::token::{Span, Token, TokenKind};
use crate::ir::{Argument, Ir, NounPhrase, Quantity, SemanticQuestion, SemanticSentence, Tense};
use std::fmt;

// ---------- Claves del contrato del IR (no son palabras del español) ----------

const ADJUNCT_KEYS: [&str; 2] = ["CUANDO", "DONDE"];
const HOW_MANY_KEY: &str = "CUANTOS";
const WHO_KEY: &str = "QUIEN";
/// Poseedor de "su" cuando el sujeto no es un pronombre (decisión de bitácora).
const DEFAULT_OWNER: &str = "USTEDES";

// ---------- Contrato con el léxico ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Valence {
    Intransitive,
    Transitive,
    Copular,
}

/// Una lectura posible de una palabra. Una palabra puede tener varias
/// (homógrafos sin tilde: "el" es artículo o pronombre).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordClass {
    /// `semantic_key` de un pronombre.
    Pronoun(String),
    /// Posesivo: clave del pronombre poseedor ("su" trae varias).
    Possessive(String),
    /// Pronombre átono de objeto (nos, te, me).
    Clitic(String),
    Noun { key: String, plural: bool },
    /// `semantic_key` del interrogativo.
    Interrogative(String),
    Article,
    NegativeDeterminer,
    Negation,
    Preposition,
}

pub trait GrammarLexicon: VerbLexicon {
    fn classes(&self, word: &str) -> Vec<WordClass>;
    /// Infinitivo -> `semantic_key` del verbo ("llegar" -> "VENIR"). None si no se conoce.
    fn verb_key(&self, infinitive: &str) -> Option<String>;
    /// ¿Es el auxiliar de "ir a + infinitivo"? (`es_function_words`, AUXILIARY)
    fn is_auxiliary(&self, infinitive: &str) -> bool;
    /// ¿Es la preposición "a" (perífrasis "ir a" y objeto con "a" personal)?
    fn is_personal_a(&self, word: &str) -> bool;
    /// ¿Introduce un pronombre poseedor después del sustantivo? ("nave de ustedes")
    fn is_possessive_de(&self, word: &str) -> bool;
    fn valence(&self, verb_key: &str) -> Option<Valence>;
    /// ¿Puede el pronombre ser sujeto de un verbo con esa persona y número?
    /// ("ustedes" concuerda con 3ª plural; "usted" con 3ª singular).
    fn pronoun_agrees(&self, key: &str, person: Person, number: Number) -> bool;
    /// Pronombre del sujeto omitido para esa persona y número.
    fn tacit_pronoun(&self, person: Person, number: Number) -> Option<String>;
}

// ---------- Error ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "línea {}, columna {}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

impl std::error::Error for ParseError {}

// ---------- Estructuras internas ----------

/// Papel de un token en su contexto (resuelve los homógrafos mirando el siguiente).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Open,
    Close,
    Eof,
    Num(u16),
    Neg,
    Wh(String),
    Art,
    NegativeDeterminer,
    Poss(Vec<String>),
    Clitic(String),
    Pron(String),
    Noun,
    Prep,
    Verb,
    Unknown,
}

#[derive(Debug, Clone)]
struct Item {
    arg: Argument,
    /// Claves candidatas del poseedor cuando "su" es ambiguo; vacío si ya está resuelto.
    owners: Vec<String>,
    with_a: bool,
}

#[derive(Debug, Clone)]
struct ParsedSn {
    np: NounPhrase,
    owners: Vec<String>,
}

enum WhArg {
    Simple(String),
    Many(ParsedSn),
}

struct Nucleo {
    negated: bool,
    clitic: Option<Argument>,
    readings: Vec<VerbAnalysis>,
    span: Span,
}

struct Oracion {
    pre: Option<Item>,
    nuc: Nucleo,
    post: Vec<Item>,
}

struct Draft {
    question: bool,
    adjunct: Option<String>,
    wh_arg: Option<WhArg>,
    wh_a: bool,
    oracion: Oracion,
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    lex: &'a dyn GrammarLexicon,
    negative_determiner: Option<Span>,
}

/// Punto de entrada: tokens corregidos -> IR.
pub fn parse(tokens: &[Token], lex: &dyn GrammarLexicon) -> Result<Ir, ParseError> {
    let mut p = Parser { tokens, pos: 0, lex, negative_determiner: None };
    p.parse_entrada()
}

fn put(slot: &mut Option<Item>, it: Item, span: Span, what: &str) -> Result<(), ParseError> {
    if slot.is_some() {
        return Err(ParseError {
            span,
            message: format!("la oración ya tiene {}", what),
        });
    }
    *slot = Some(it);
    Ok(())
}

impl<'a> Parser<'a> {
    // ----- utilidades de lectura -----

    fn tok(&self, off: usize) -> Option<&'a Token> {
        self.tokens.get(self.pos + off)
    }

    fn word(&self, off: usize) -> Option<&'a str> {
        match self.tok(off) {
            Some(t) if t.kind == TokenKind::Word => Some(t.lexeme.as_str()),
            _ => None,
        }
    }

    fn advance(&mut self, n: usize) {
        self.pos += n;
    }

    fn span_here(&self) -> Span {
        match self.tok(0) {
            Some(t) => t.span,
            None => self
                .tokens
                .last()
                .map(|t| t.span)
                .unwrap_or(Span { start: 0, end: 0, line: 1, column: 1 }),
        }
    }

    fn unexpected(&self, expected: &str) -> ParseError {
        let span = self.span_here();
        let message = match self.tok(0) {
            Some(t) if t.kind == TokenKind::Word => {
                if self.role(0) == Role::Unknown {
                    let nota = if t.was_corrected { " (ya corregida por el sistema)" } else { "" };
                    format!("no conozco la palabra «{}»{}", t.lexeme, nota)
                } else {
                    format!("{}, pero encontré «{}»", expected, t.lexeme)
                }
            }
            Some(t) if t.kind == TokenKind::Eof => {
                format!("la oración termina antes de tiempo: {}", expected)
            }
            Some(t) => format!("{}, pero encontré «{}»", expected, t.lexeme),
            None => format!("la oración termina antes de tiempo: {}", expected),
        };
        ParseError { span, message }
    }

    fn classes(&self, off: usize) -> Vec<WordClass> {
        match self.word(off) {
            Some(w) => self.lex.classes(w),
            None => Vec::new(),
        }
    }

    fn is_prep_a(&self, off: usize) -> bool {
        self.word(off).is_some_and(|w| self.lex.is_personal_a(w))
    }

    /// Patrón LOCAL del clítico duplicado: artículo + verbo + "a" + pronombre
    /// ("los vimos a ustedes").
    fn is_doubled_clitic(&self) -> bool {
        self.is_verb_word(1) && self.is_prep_a(2) && matches!(self.role(3), Role::Pron(_))
    }

    fn is_verb_word(&self, off: usize) -> bool {
        match self.word(off) {
            Some(w) => self.lex.is_infinitive(w) || !morphology::analyze(self.lex, w).is_empty(),
            None => false,
        }
    }

    /// Sustantivo en `off`: prueba primero el compuesto de dos palabras ("ser vivo").
    /// Devuelve (clave, plural, tokens que ocupa).
    fn noun_at(&self, off: usize) -> Option<(String, bool, usize)> {
        if let (Some(a), Some(b)) = (self.word(off), self.word(off + 1)) {
            let joined = format!("{} {}", a, b);
            for c in self.lex.classes(&joined) {
                if let WordClass::Noun { key, plural } = c {
                    return Some((key, plural, 2));
                }
            }
        }
        for c in self.classes(off) {
            if let WordClass::Noun { key, plural } = c {
                return Some((key, plural, 1));
            }
        }
        None
    }

    /// ¿Empieza aquí el cuerpo de un sintagma nominal (cantidad o sustantivo)?
    fn starts_body(&self, off: usize) -> bool {
        match self.tok(off) {
            Some(t) => match t.kind {
                TokenKind::Number(_) => true,
                TokenKind::Word => {
                    self.noun_at(off).is_some()
                        || self.classes(off).iter().any(|c| {
                            matches!(c, WordClass::Interrogative(k) if k.as_str() == HOW_MANY_KEY)
                        })
                }
                _ => false,
            },
            None => false,
        }
    }

    /// Papel del token en `off`. Solo mira palabras vecinas, nunca otros roles
    /// (así no hay recursión).
    fn role(&self, off: usize) -> Role {
        let t = match self.tok(off) {
            Some(t) => t,
            None => return Role::Eof,
        };
        match &t.kind {
            TokenKind::QuestionMarkOpen => return Role::Open,
            TokenKind::QuestionMarkClose => return Role::Close,
            TokenKind::Eof => return Role::Eof,
            TokenKind::Number(n) => return Role::Num(*n),
            TokenKind::Word => {}
        }
        let cs = self.lex.classes(&t.lexeme);
        if cs.iter().any(|c| matches!(c, WordClass::Negation)) {
            return Role::Neg;
        }
        for c in &cs {
            if let WordClass::Interrogative(k) = c {
                return Role::Wh(k.clone());
            }
        }
        let next_body = self.starts_body(off + 1);
        let next_verb = self.is_verb_word(off + 1);
        if next_body && cs.iter().any(|c| matches!(c, WordClass::NegativeDeterminer)) {
            return Role::NegativeDeterminer;
        }
        if next_body && cs.iter().any(|c| matches!(c, WordClass::Article)) {
            return Role::Art;
        }
        let owners: Vec<String> = cs
            .iter()
            .filter_map(|c| match c {
                WordClass::Possessive(k) => Some(k.clone()),
                _ => None,
            })
            .collect();
        if next_body && !owners.is_empty() {
            return Role::Poss(owners);
        }
        if next_verb {
            for c in &cs {
                if let WordClass::Clitic(k) = c {
                    return Role::Clitic(k.clone());
                }
            }
        }
        for c in &cs {
            if let WordClass::Pronoun(k) = c {
                return Role::Pron(k.clone());
            }
        }
        for c in &cs {
            if let WordClass::Clitic(k) = c {
                return Role::Clitic(k.clone());
            }
        }
        if self.noun_at(off).is_some() {
            return Role::Noun;
        }
        if cs.iter().any(|c| matches!(c, WordClass::Article)) {
            return Role::Art;
        }
        if cs.iter().any(|c| matches!(c, WordClass::NegativeDeterminer)) {
            return Role::NegativeDeterminer;
        }
        if cs.iter().any(|c| matches!(c, WordClass::Preposition)) {
            return Role::Prep;
        }
        if self.is_verb_word(off) {
            return Role::Verb;
        }
        Role::Unknown
    }

    // ----- gramática -----

    /// <entrada> ::= [ "¿" ] <cuerpo> [ "?" ] EOF
    fn parse_entrada(&mut self) -> Result<Ir, ParseError> {
        let mut question = false;
        if self.role(0) == Role::Open {
            question = true;
            self.advance(1);
        }

        // <cuerpo> ::= WH_ADV <oracion> | [ PREP_A ] <wh_arg> <oracion> | <oracion>
        let mut wh_a = false;
        if self.is_prep_a(0) && matches!(self.role(1), Role::Wh(_)) {
            wh_a = true;
            self.advance(1);
        }
        let mut adjunct: Option<String> = None;
        let mut wh_arg: Option<WhArg> = None;
        if let Role::Wh(k) = self.role(0) {
            question = true;
            if ADJUNCT_KEYS.contains(&k.as_str()) {
                adjunct = Some(k);
                self.advance(1);
            } else if k.as_str() == HOW_MANY_KEY {
                wh_arg = Some(WhArg::Many(self.parse_sn()?));
            } else {
                self.advance(1);
                wh_arg = Some(WhArg::Simple(k));
            }
        }

        let oracion = self.parse_oracion()?;

        if self.role(0) == Role::Close {
            question = true;
            self.advance(1);
        }
        if self.role(0) != Role::Eof {
            return Err(self.unexpected("no entiendo el resto de la oración"));
        }
        self.build(Draft { question, adjunct, wh_arg, wh_a, oracion })
    }

    /// <oracion> ::= [ <sujeto> ] <nucleo> { <complemento> }
    fn parse_oracion(&mut self) -> Result<Oracion, ParseError> {
        let pre = match self.role(0) {
            Role::Pron(_) | Role::Art | Role::NegativeDeterminer | Role::Poss(_) | Role::Num(_) | Role::Noun => {
                Some(self.parse_sujeto()?)
            }
            _ => None,
        };
        let nuc = self.parse_nucleo()?;
        let mut post: Vec<Item> = Vec::new();
        loop {
            let with_a = self.is_prep_a(0);
            let off = if with_a { 1 } else { 0 };
            match self.role(off) {
                Role::Pron(k) => {
                    self.advance(off + 1);
                    post.push(Item { arg: Argument::Pronoun(k), owners: Vec::new(), with_a });
                }
                Role::Wh(k) if k.as_str() == HOW_MANY_KEY => {
                    self.advance(off);
                    let sn = self.parse_sn()?;
                    post.push(Item { arg: Argument::Noun(sn.np), owners: sn.owners, with_a });
                }
                Role::Art | Role::NegativeDeterminer | Role::Poss(_) | Role::Num(_) | Role::Noun => {
                    self.advance(off);
                    let sn = self.parse_sn()?;
                    post.push(Item { arg: Argument::Noun(sn.np), owners: sn.owners, with_a });
                }
                _ => break,
            }
        }
        Ok(Oracion { pre, nuc, post })
    }

    /// <sujeto> ::= PRON | <sn>
    fn parse_sujeto(&mut self) -> Result<Item, ParseError> {
        if let Role::Pron(k) = self.role(0) {
            self.advance(1);
            return Ok(Item { arg: Argument::Pronoun(k), owners: Vec::new(), with_a: false });
        }
        let sn = self.parse_sn()?;
        Ok(Item { arg: Argument::Noun(sn.np), owners: sn.owners, with_a: false })
    }

    /// <nucleo> ::= [ NEG ] { CLITICO } ( V | <perifrasis> )
    /// <perifrasis> ::= AUX_IR PREP_A V_INF      ("van a llegar" -> futuro)
    fn parse_nucleo(&mut self) -> Result<Nucleo, ParseError> {
        let mut negated = false;
        if self.role(0) == Role::Neg {
            negated = true;
            self.advance(1);
        }
        let mut clitic: Option<Argument> = None;
        loop {
            match self.role(0) {
                Role::Clitic(k) => {
                    self.advance(1);
                    clitic = Some(Argument::Pronoun(k));
                }
                // "no los vimos a ustedes": artículo antes del verbo = clítico duplicado.
                Role::Art if self.is_verb_word(1) => {
                    if self.is_doubled_clitic() {
                        self.advance(1);
                    } else {
                        return Err(ParseError {
                            span: self.span_here(),
                            message: "no sé a quién se refiere este pronombre; falta «a» + la persona"
                                .to_string(),
                        });
                    }
                }
                _ => break,
            }
        }

        let span = self.span_here();
        let word = match self.word(0) {
            Some(w) => w,
            None => return Err(self.unexpected("se esperaba un verbo")),
        };
        let all = morphology::analyze(self.lex, word);
        if all.is_empty() {
            return Err(self.unexpected("se esperaba un verbo"));
        }

        let mut readings: Vec<VerbAnalysis> = Vec::new();
        let mut consumed = 1;
        let aux = all
            .iter()
            .find(|r| self.lex.is_auxiliary(&r.infinitive))
            .map(|r| r.infinitive.clone());
        if let Some(aux_inf) = aux {
            if self.is_prep_a(1) {
                if let Some(inf) = self.word(2) {
                    readings = morphology::periphrasis(self.lex, &aux_inf, word, inf);
                    consumed = 3;
                }
            }
            if readings.is_empty() {
                return Err(ParseError {
                    span,
                    message: format!("«{}»: el verbo ir solo se entiende en «ir a + infinitivo»", word),
                });
            }
        } else {
            readings = all;
        }
        readings.retain(|r| self.lex.verb_key(&r.infinitive).is_some());
        if readings.is_empty() {
            return Err(ParseError {
                span,
                message: format!("no conozco el verbo «{}»", word),
            });
        }
        self.advance(consumed);
        Ok(Nucleo { negated, clitic, readings, span })
    }

    /// <sn> ::= [ ART | POSS ] [ <cantidad> ] SUST [ POSESIVO_DE PRON ]
    /// <cantidad> ::= NUMERO | WH_CUANTOS
    fn parse_sn(&mut self) -> Result<ParsedSn, ParseError> {
        let mut owners: Vec<String> = Vec::new();
        match self.role(0) {
            Role::Art => self.advance(1),
            Role::NegativeDeterminer => {
                self.negative_determiner = Some(self.span_here());
                self.advance(1);
            }
            Role::Poss(o) => {
                owners = o;
                self.advance(1);
            }
            _ => {}
        }
        let mut quantity: Option<Quantity> = None;
        match self.role(0) {
            Role::Num(n) => {
                if n > 9_999 {
                    return Err(ParseError {
                        span: self.span_here(),
                        message: format!("la cantidad {} supera el máximo de 9999", n),
                    });
                }
                quantity = Some(Quantity::Exact(u32::from(n)));
                self.advance(1);
            }
            Role::Wh(k) if k.as_str() == HOW_MANY_KEY => {
                quantity = Some(Quantity::Unknown);
                self.advance(1);
            }
            _ => {}
        }
        match self.noun_at(0) {
            Some((key, plural, used)) => {
                self.advance(used);
                let mut np = NounPhrase::new(&key);
                np.quantity = quantity;
                np.plural = plural;
                if owners.len() == 1 {
                    np.possessor = owners.pop();
                }
                if self.word(0).is_some_and(|w| self.lex.is_possessive_de(w)) {
                    let link_span = self.span_here();
                    if np.possessor.is_some() || !owners.is_empty() {
                        return Err(ParseError {
                            span: link_span,
                            message: "el sintagma nominal tiene dos poseedores".to_string(),
                        });
                    }
                    self.advance(1);
                    match self.role(0) {
                        Role::Pron(key) => {
                            np.possessor = Some(key);
                            self.advance(1);
                        }
                        _ => {
                            return Err(ParseError {
                                span: self.span_here(),
                                message: "se esperaba un pronombre poseedor después de «de»"
                                    .to_string(),
                            });
                        }
                    }
                }
                Ok(ParsedSn { np, owners })
            }
            None => Err(self.unexpected("se esperaba un sustantivo")),
        }
    }

    // ----- asignación de papeles y construcción del IR -----

    fn build(&self, d: Draft) -> Result<Ir, ParseError> {
        let Draft { question, adjunct, wh_arg, wh_a, oracion } = d;
        let Oracion { pre, nuc, post } = oracion;
        if let Some(span) = self.negative_determiner {
            if !nuc.negated {
                return Err(ParseError {
                    span,
                    message: "«ninguno/ninguna» requiere la negación «no»".to_string(),
                });
            }
        }
        let span = nuc.span;
        let verb_key = self.lex.verb_key(&nuc.readings[0].infinitive).unwrap_or_default();
        let valence = || -> Result<Valence, ParseError> {
            self.lex.valence(&verb_key).ok_or_else(|| ParseError {
                span,
                message: format!("falta la valencia del verbo {} en el léxico", verb_key),
            })
        };

        let mut subject: Option<Item> = pre;
        let mut object: Option<Item> = nuc
            .clitic
            .clone()
            .map(|a| Item { arg: a, owners: Vec::new(), with_a: false });

        // Interrogativo nominal: ocupa el hueco que queda.
        match wh_arg {
            None => {}
            Some(WhArg::Simple(k)) => {
                let as_subject = k.as_str() == WHO_KEY && !wh_a && valence()? != Valence::Copular;
                let it = Item { arg: Argument::Wh(k), owners: Vec::new(), with_a: false };
                if as_subject {
                    put(&mut subject, it, span, "sujeto")?;
                } else {
                    put(&mut object, it, span, "objeto")?;
                }
            }
            Some(WhArg::Many(sn)) => {
                let as_object = wh_a || valence()? == Valence::Transitive;
                let it = Item { arg: Argument::Noun(sn.np), owners: sn.owners, with_a: false };
                if as_object {
                    put(&mut object, it, span, "objeto")?;
                } else {
                    put(&mut subject, it, span, "sujeto")?;
                }
            }
        }

        // Constituyentes tras el verbo: primero los pronombres, luego los sustantivos.
        let (prons, others): (Vec<Item>, Vec<Item>) = post
            .into_iter()
            .partition(|i| matches!(i.arg, Argument::Pronoun(_)) && !i.with_a);
        for it in prons {
            if subject.is_none() {
                subject = Some(it);
            } else {
                put(&mut object, it, span, "objeto")?;
            }
        }
        for it in others {
            if it.with_a {
                put(&mut object, it, span, "objeto")?;
                continue;
            }
            match valence()? {
                Valence::Intransitive => {
                    if subject.is_some() {
                        return Err(ParseError {
                            span,
                            message: format!("el verbo {} no admite objeto", verb_key),
                        });
                    }
                    subject = Some(it);
                }
                Valence::Transitive => {
                    if object.is_none() {
                        object = Some(it);
                    } else {
                        put(&mut subject, it, span, "sujeto")?;
                    }
                }
                Valence::Copular => {
                    if subject.is_none() {
                        subject = Some(it);
                    } else {
                        put(&mut object, it, span, "complemento")?;
                    }
                }
            }
        }

        // Elegir la lectura del verbo que concuerda con el sujeto.
        let cands: Vec<&VerbAnalysis> = nuc
            .readings
            .iter()
            .filter(|r| match subject.as_ref().map(|i| &i.arg) {
                None => true,
                Some(Argument::Pronoun(k)) => self.lex.pronoun_agrees(k, r.person, r.number),
                Some(Argument::Noun(np)) => {
                    r.person == Person::Third && (r.number == Number::Plural) == np.is_plural()
                }
                Some(Argument::Wh(_)) => r.person == Person::Third && r.number == Number::Singular,
            })
            .collect();
        if cands.is_empty() {
            return Err(ParseError {
                span,
                message: "el verbo no concuerda con el sujeto".to_string(),
            });
        }
        // Si quedan varias, presente antes que pasado antes que futuro.
        let mut chosen: Option<&VerbAnalysis> = None;
        for t in [Tense::Present, Tense::Past, Tense::Future] {
            if let Some(r) = cands.iter().find(|r| r.tense == t) {
                chosen = Some(*r);
                break;
            }
        }
        let chosen = match chosen {
            Some(c) => c,
            None => {
                return Err(ParseError { span, message: "no pude elegir el tiempo verbal".to_string() })
            }
        };

        // Sujeto omitido: se completa con la persona y número del verbo.
        if subject.is_none() {
            let k = self.lex.tacit_pronoun(chosen.person, chosen.number).ok_or_else(|| ParseError {
                span,
                message: "no sé qué pronombre corresponde al sujeto omitido".to_string(),
            })?;
            subject = Some(Item { arg: Argument::Pronoun(k), owners: Vec::new(), with_a: false });
        }

        // "su": sigue al sujeto si es uno de los candidatos; si no, USTEDES.
        let subject_key: Option<String> = match subject.as_ref().map(|i| &i.arg) {
            Some(Argument::Pronoun(k)) => Some(k.clone()),
            _ => None,
        };
        let resolve = |it: Item| -> Argument {
            let Item { arg, owners, .. } = it;
            match arg {
                Argument::Noun(mut np) if !owners.is_empty() => {
                    let pick = match &subject_key {
                        Some(k) if owners.contains(k) => k.clone(),
                        _ => {
                            if owners.iter().any(|o| o.as_str() == DEFAULT_OWNER) {
                                DEFAULT_OWNER.to_string()
                            } else {
                                owners[0].clone()
                            }
                        }
                    };
                    np.possessor = Some(pick);
                    Argument::Noun(np)
                }
                other => other,
            }
        };

        let sentence = SemanticSentence {
            tense: chosen.tense,
            negated: nuc.negated,
            verb: verb_key.clone(),
            subject: subject.map(|i| resolve(i)),
            object: object.map(|i| resolve(i)),
        };
        if question {
            Ok(Ir::Question(SemanticQuestion { sentence, adjunct }))
        } else {
            Ok(Ir::Sentence(sentence))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::morphology::{Attach, Ending, IrregularForm};

    fn end(c: &str, t: Tense, p: Person, n: Number, e: &str, a: Attach) -> Ending {
        Ending {
            conjugation: c.to_string(),
            tense: t,
            person: p,
            number: n,
            ending: e.to_string(),
            attaches_to: a,
        }
    }

    fn irr(f: &str, i: &str, t: Tense, p: Person, n: Number) -> IrregularForm {
        IrregularForm {
            form: f.to_string(),
            infinitive: i.to_string(),
            tense: t,
            person: p,
            number: n,
        }
    }

    /// Léxico de prueba, en memoria. El real consulta SQLite.
    struct Mock;

    impl VerbLexicon for Mock {
        fn endings(&self) -> Vec<Ending> {
            use Attach::*;
            use Number::*;
            use Person::*;
            use Tense::*;
            vec![
                end("ar", Present, First, Plural, "amos", Stem),
                end("ar", Past, First, Plural, "amos", Stem),
                end("ar", Present, Third, Plural, "an", Stem),
                end("ar", Present, First, Singular, "o", Stem),
                end("ar", Past, Third, Singular, "o", Stem),
                end("ar", Past, Third, Plural, "aron", Stem),
                end("ar", Present, Third, Singular, "a", Stem),
                end("er", Present, First, Plural, "emos", Stem),
                end("*", Future, Third, Plural, "an", Infinitive),
            ]
        }
        fn irregular_forms(&self) -> Vec<IrregularForm> {
            use Number::*;
            use Person::*;
            use Tense::*;
            vec![
                irr("es", "ser", Present, Third, Singular),
                irr("quieren", "querer", Present, Third, Plural),
                irr("van", "ir", Present, Third, Plural),
            ]
        }
        fn is_infinitive(&self, w: &str) -> bool {
            self.infinitives().iter().any(|i| i == w)
        }
        fn infinitives(&self) -> Vec<String> {
            [
                "llegar", "enviar", "escuchar", "esperar", "visitar", "hablar", "querer", "ser",
                "ver", "ir",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect()
        }
    }

    fn noun(key: &str, plural: bool) -> Vec<WordClass> {
        vec![WordClass::Noun { key: key.to_string(), plural }]
    }

    impl GrammarLexicon for Mock {
        fn classes(&self, w: &str) -> Vec<WordClass> {
            let s = |x: &str| x.to_string();
            match w {
                "paz" => noun("PAZ", false),
                "mensaje" => noun("MENSAJE", false),
                "naves" => noun("NAVE", true),
                "ciclos" => noun("CICLO", true),
                "criatura" => noun("CRIATURA", false),
                "mundo" => noun("PLANETA", false),
                "el" => vec![WordClass::Article, WordClass::Pronoun(s("EL"))],
                "una" => vec![WordClass::Article],
                "no" => vec![WordClass::Negation],
                "a" => vec![WordClass::Preposition],
                "ustedes" => vec![WordClass::Pronoun(s("USTEDES"))],
                "nosotros" => vec![WordClass::Pronoun(s("NOSOTROS"))],
                "te" => vec![WordClass::Clitic(s("TU"))],
                "nos" => vec![WordClass::Clitic(s("NOSOTROS"))],
                "su" => vec![
                    WordClass::Possessive(s("EL")),
                    WordClass::Possessive(s("ELLOS")),
                    WordClass::Possessive(s("TU")),
                    WordClass::Possessive(s("USTEDES")),
                ],
                "cuando" => vec![WordClass::Interrogative(s("CUANDO"))],
                "quien" => vec![WordClass::Interrogative(s("QUIEN"))],
                "cuantas" | "cuantos" => vec![WordClass::Interrogative(s("CUANTOS"))],
                _ => Vec::new(),
            }
        }
        fn verb_key(&self, inf: &str) -> Option<String> {
            let k = match inf {
                "llegar" => "VENIR",
                "enviar" => "ENVIAR",
                "escuchar" => "ESCUCHAR",
                "esperar" => "ESPERAR",
                "visitar" => "VISITAR",
                "hablar" => "HABLAR",
                "querer" => "QUERER",
                "ser" => "SER",
                "ver" => "VER",
                _ => return None,
            };
            Some(k.to_string())
        }
        fn is_auxiliary(&self, inf: &str) -> bool {
            inf == "ir"
        }
        fn is_personal_a(&self, w: &str) -> bool {
            w == "a"
        }
        fn is_possessive_de(&self, w: &str) -> bool {
            w == "de"
        }
        fn valence(&self, key: &str) -> Option<Valence> {
            match key {
                "VENIR" | "HABLAR" => Some(Valence::Intransitive),
                "SER" => Some(Valence::Copular),
                "ENVIAR" | "ESCUCHAR" | "ESPERAR" | "VISITAR" | "QUERER" | "VER" => {
                    Some(Valence::Transitive)
                }
                _ => None,
            }
        }
        fn pronoun_agrees(&self, key: &str, p: Person, n: Number) -> bool {
            matches!(
                (key, p, n),
                ("YO", Person::First, Number::Singular)
                    | ("NOSOTROS", Person::First, Number::Plural)
                    | ("EL", Person::Third, Number::Singular)
                    | ("ELLOS", Person::Third, Number::Plural)
                    | ("USTEDES", Person::Third, Number::Plural)
            )
        }
        fn tacit_pronoun(&self, p: Person, n: Number) -> Option<String> {
            let k = match (p, n) {
                (Person::First, Number::Singular) => "YO",
                (Person::First, Number::Plural) => "NOSOTROS",
                (Person::Third, Number::Singular) => "EL",
                (Person::Third, Number::Plural) => "ELLOS",
                _ => return None,
            };
            Some(k.to_string())
        }
    }

    fn toks(words: &[&str]) -> Vec<Token> {
        let mut v: Vec<Token> = words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let kind = match *w {
                    "¿" => TokenKind::QuestionMarkOpen,
                    "?" => TokenKind::QuestionMarkClose,
                    _ => match w.parse::<u16>() {
                        Ok(n) => TokenKind::Number(n),
                        Err(_) => TokenKind::Word,
                    },
                };
                Token {
                    kind,
                    lexeme: w.to_string(),
                    span: Span { start: i, end: i + 1, line: 1, column: i + 1 },
                    was_corrected: false,
                }
            })
            .collect();
        let n = v.len();
        v.push(Token {
            kind: TokenKind::Eof,
            lexeme: String::new(),
            span: Span { start: n, end: n, line: 1, column: n + 1 },
            was_corrected: false,
        });
        v
    }

    fn run(words: &[&str]) -> Result<Ir, ParseError> {
        parse(&toks(words), &Mock)
    }

    fn pron(k: &str) -> Option<Argument> {
        Some(Argument::Pronoun(k.to_string()))
    }

    fn sn(key: &str) -> Option<Argument> {
        Some(Argument::Noun(NounPhrase::new(key)))
    }

    fn sentence(
        tense: Tense,
        verb: &str,
        subject: Option<Argument>,
        object: Option<Argument>,
    ) -> SemanticSentence {
        SemanticSentence { tense, negated: false, verb: verb.to_string(), subject, object }
    }

    fn question(s: SemanticSentence, adjunct: Option<&str>) -> Ir {
        Ir::Question(SemanticQuestion { sentence: s, adjunct: adjunct.map(str::to_string) })
    }

    #[test]
    fn queremos_paz() {
        let r = run(&["queremos", "paz"]).unwrap();
        let esperado = Ir::Sentence(sentence(Tense::Present, "QUERER", pron("NOSOTROS"), sn("PAZ")));
        assert_eq!(r, esperado);
    }

    #[test]
    fn cuando_llegan_completa_el_sujeto_omitido() {
        let r = run(&["¿", "cuando", "llegan", "?"]).unwrap();
        let esperado = question(sentence(Tense::Present, "VENIR", pron("ELLOS"), None), Some("CUANDO"));
        assert_eq!(r, esperado);
    }

    #[test]
    fn quien_envio_el_mensaje_elige_el_pasado_por_concordancia() {
        let r = run(&["¿", "quien", "envio", "el", "mensaje", "?"]).unwrap();
        let s = sentence(Tense::Past, "ENVIAR", Some(Argument::Wh("QUIEN".to_string())), sn("MENSAJE"));
        assert_eq!(r, question(s, None));
    }

    #[test]
    fn es_el_una_criatura_distingue_el_pronombre_del_articulo() {
        let r = run(&["¿", "es", "el", "una", "criatura", "?"]).unwrap();
        let s = sentence(Tense::Present, "SER", pron("EL"), sn("CRIATURA"));
        assert_eq!(r, question(s, None));
    }

    #[test]
    fn cuantas_naves_llegaron_es_el_sujeto() {
        let r = run(&["¿", "cuantas", "naves", "llegaron", "?"]).unwrap();
        let mut naves = NounPhrase::new("NAVE");
        naves.quantity = Some(Quantity::Unknown);
        naves.plural = true;
        let s = sentence(Tense::Past, "VENIR", Some(Argument::Noun(naves)), None);
        assert_eq!(r, question(s, None));
    }

    #[test]
    fn cuantos_ciclos_esperaran_es_el_objeto() {
        let r = run(&["¿", "cuantos", "ciclos", "esperaran", "?"]).unwrap();
        let mut ciclos = NounPhrase::new("CICLO");
        ciclos.quantity = Some(Quantity::Unknown);
        ciclos.plural = true;
        let s = sentence(Tense::Future, "ESPERAR", pron("ELLOS"), Some(Argument::Noun(ciclos)));
        assert_eq!(r, question(s, None));
    }

    #[test]
    fn te_escucho_prefiere_el_presente_y_el_clitico_es_objeto() {
        let r = run(&["te", "escucho"]).unwrap();
        let esperado = Ir::Sentence(sentence(Tense::Present, "ESCUCHAR", pron("YO"), pron("TU")));
        assert_eq!(r, esperado);
    }

    #[test]
    fn su_sigue_al_sujeto_omitido() {
        let r = run(&["visitaron", "su", "mundo"]).unwrap();
        let mut mundo = NounPhrase::new("PLANETA");
        mundo.possessor = Some("ELLOS".to_string());
        let esperado = Ir::Sentence(sentence(
            Tense::Past,
            "VISITAR",
            pron("ELLOS"),
            Some(Argument::Noun(mundo)),
        ));
        assert_eq!(r, esperado);
    }

    #[test]
    fn van_a_llegar_es_futuro() {
        let r = run(&["¿", "cuando", "van", "a", "llegar", "?"]).unwrap();
        let esperado = question(sentence(Tense::Future, "VENIR", pron("ELLOS"), None), Some("CUANDO"));
        assert_eq!(r, esperado);
    }

    #[test]
    fn a_quien_escuchan_ustedes_deja_quien_como_objeto() {
        let r = run(&["¿", "a", "quien", "escuchan", "ustedes", "?"]).unwrap();
        let s = sentence(
            Tense::Present,
            "ESCUCHAR",
            pron("USTEDES"),
            Some(Argument::Wh("QUIEN".to_string())),
        );
        assert_eq!(r, question(s, None));
    }

    #[test]
    fn palabra_desconocida_da_error_con_posicion() {
        let e = run(&["queremos", "zzz"]).unwrap_err();
        assert!(e.message.contains("zzz"), "{}", e);
        assert_eq!(e.span.column, 2);
    }
}
