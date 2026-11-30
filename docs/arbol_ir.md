# Árbol de representación intermedia (IR)

Contrato entre el analizador sintáctico del español (Integrante 3) y los
generadores de Kethari y Ozh (Integrante 4). Código en `src/ir/mod.rs`.

Es una primera versión que dejé armada para poder avanzar con los
generadores sin esperar al parser. Quien lo termine (Integrante 3) la completa
y la ajusta. Si cambia la forma del árbol, avisar al Integrante 4 y anotarlo
en la bitácora.

**Estado tras el analizador (Integrante 3): la forma del árbol no cambió.**
El parser (`src/frontend/parser.rs`, gramática en `docs/bnf.md`) produce
exactamente estos tipos. Falta conectarlo al léxico SQLite y a `translate`.

## Qué hay hecho

- `Ir`: `Sentence(SemanticSentence)` o `Question(SemanticQuestion)`.
- `SemanticSentence`: tiempo, negación, verbo, sujeto y objeto.
- `SemanticQuestion`: una oración más un interrogativo adjunto ("cuándo", "dónde").
- `Argument`: pronombre, sintagma nominal o interrogativo en lugar del argumento.
- `NounPhrase`: sustantivo, cantidad, plural y poseedor.
- Todo se nombra con la `semantic_key` de la tabla `concepts`, no con palabras.

## Reglas del contrato

1. El sujeto es obligatorio en las dos lenguas. Si el español lo omite
   ("¿Cuándo llegan?"), el analizador lo completa desde la persona del verbo
   (tercera persona del plural -> `ELLOS`).
2. `ir + a + infinitivo` llega como `Tense::Future`. Los generadores no ven la
   perífrasis.
3. Un interrogativo que es sujeto u objeto ("quién envió…", "qué quieren")
   va en su lugar como `Argument::Wh`. Uno que no lo es ("cuándo", "dónde")
   va en `adjunct`. Los generadores lo mueven a su posición.
4. Pregunta de sí o no: ni `adjunct`, ni `Wh`, ni cantidad `Unknown`.
5. `NounPhrase::is_plural()` es verdadero con `plural` o con una cantidad
   mayor que uno. Kethari pone `-esh` incluso con número; Ozh nunca marca plural.
6. El complemento de "ser" ("Es el una criatura") va en `object`.

### Aclaraciones del analizador (Integrante 3)

7. Sujeto omitido, según persona y número del verbo: 1ª singular `YO`,
   2ª singular `TU`, 3ª singular `EL`, 1ª plural `NOSOTROS`, 2ª plural `USTEDES`,
   3ª plural `ELLOS`.
8. Si una forma verbal admite varias lecturas que concuerdan con el sujeto
   (por ejemplo "enviamos", presente o pasado), se elige presente antes que
   pasado antes que futuro. Con "quién" el verbo concuerda en 3ª singular.
9. `un` y `una` son artículos: se descartan y no dejan cantidad (señal 1 de
   Ozh: "un mensaje" se transcribe sin número). `uno` y las cifras sí son cantidad.
10. `ninguna` y `ninguno` se descartan; la negación va en `negated`.
11. Los pronombres átonos `nos`, `te` y `me` van en `object` ("nos escuchan").
    `los` y `las` solo se aceptan duplicados con `a + pronombre`
    ("no los vimos a ustedes"); en ese caso el objeto es el pronombre.
12. `su`: el poseedor sigue al sujeto si este es un pronombre entre `EL`,
    `ELLOS`, `TU` o `USTEDES`; en cualquier otro caso es `USTEDES`.
13. Tras el verbo, la valencia del verbo decide si un sintagma nominal es
    sujeto (intransitivo o copulativo) u objeto (transitivo).
14. "Quién" es el sujeto, salvo con "a quién" o con "ser", donde es objeto.

Las decisiones 7 a 12 están en `docs/bitacora.md` con su prueba.

## Estado de lo que faltaba (Integrante 3)

- Producir el árbol desde los tokens del corrector: **hecho** en el parser,
  con la BNF en `docs/bnf.md`. Pendiente: conectar el léxico real y `translate`.
- Completar el sujeto omitido a partir de la morfología verbal: **hecho**
  (regla 7). Depende de la tabla de personas de los pronombres.
- Posesivo cuando el poseedor es un sustantivo ("el planeta de ellos"):
  **fuera de alcance**. El IR solo admite un pronombre; el parser responde con
  un error explicado. Pendiente: "de + pronombre" ("la nave de ustedes").
- Preguntas con "cuántos" sobre el sujeto y sobre el objeto: **verificado**.
  `Quantity::Unknown` alcanza (pares "¿Cuántas naves llegaron?" y "¿Cuántos ciclos esperarán?").
- Oraciones con más de un verbo o con complementos de lugar y tiempo:
  **fuera de alcance**. El parser responde con un error que indica la posición
  y explica el motivo.
- "A quién" ("¿A quién escuchan ustedes?" -> `QUIEN` como objeto): **hecho**.
- Números: sin cambios. El normalizador entrega el valor entero y la
  conversión a cifras de cada lengua la hace el generador.

## Pendientes con el Integrante 4

Tres pares de `tests/pares_tests.rs` no coinciden con la gramática documentada:

- "Llegó una nave": `una` es artículo, no cantidad 1.
- "¿Dónde están las naves?": el plural no está marcado, y Kethari exige `-esh`.
- "Enviamos dos mensajes": "enviamos" es ambiguo; el parser da presente.

## Ejemplos

"Quince naves llegaron" ->
`Sentence { tense: Past, verb: VENIR, subject: Noun(NAVE x15), object: None }`

"¿Cuándo llegan?" ->
`Question { sentence: { Present, VENIR, subject: ELLOS }, adjunct: CUANDO }`

"¿Quién es usted?" ->
`Question { sentence: { Present, SER, subject: TU, object: Wh(QUIEN) }, adjunct: None }`