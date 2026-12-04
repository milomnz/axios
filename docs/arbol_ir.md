# Árbol de representación intermedia (IR)

Contrato entre el analizador sintáctico del español (Integrante 3) y los
generadores de Kethari y Ozh (Integrante 4). Código en `src/ir/mod.rs`.

La forma del árbol acordada inicialmente no cambió. El parser
(`src/frontend/parser.rs`, gramática en `docs/bnf.md`) produce exactamente
estos tipos y ya está conectado al léxico SQLite y a `translate`.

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
10. `ninguna` y `ninguno` se descartan y exigen negación verbal; esta va en
    `negated`. Sin `no`, el parser rechaza la oración en el `Span` del determinante.
11. Los pronombres átonos `nos`, `te` y `me` van en `object` ("nos escuchan").
    `los` y `las` solo se aceptan duplicados con `a + pronombre`
    ("no los vimos a ustedes"); en ese caso el objeto es el pronombre.
12. **Decisión final sobre posesivos:** `su` y `sus`, cuando tienen varias claves
    de poseedor, se rechazan con posición y una solicitud de aclaración; se debe
    usar `de + pronombre` (por ejemplo, `de ellos`). El parser no elige el sujeto
    como poseedor por defecto.
13. Tras el verbo, la valencia del verbo decide si un sintagma nominal es
    sujeto (intransitivo o copulativo) u objeto (transitivo).
14. "Quién" es el sujeto, salvo con "a quién" o con "ser", donde es objeto.

Las decisiones 7 a 12 están en `docs/bitacora.md` con su prueba.

## Estado de lo que faltaba (Integrante 3)

- Producir el árbol desde los tokens del corrector: **hecho** en el parser,
  conectado al léxico SQLite y a `translate`, con pruebas extremo a extremo en
  `tests/frontend_int3_tests.rs`.
- Completar el sujeto omitido a partir de la morfología verbal: **hecho**
  (regla 7). Depende de la tabla de personas de los pronombres.
- Posesivo con `de + pronombre` ("la nave de ustedes"): **hecho**; la clave
  queda en `NounPhrase.possessor`. Un poseedor sustantivo ("la nave de los
  humanos") sigue **fuera de alcance**, porque el IR solo admite un pronombre.
- Preguntas con "cuántos" sobre el sujeto y sobre el objeto: **verificado**.
  `Quantity::Unknown` alcanza (pares "¿Cuántas naves llegaron?" y "¿Cuántos ciclos esperarán?").
- Oraciones con más de un verbo o con complementos de lugar y tiempo:
  **fuera de alcance**. El parser responde con un error que indica la posición
  y explica el motivo.
- "A quién" ("¿A quién escuchan ustedes?" -> `QUIEN` como objeto): **hecho**.
- Números: sin cambios. El normalizador entrega el valor entero y la
  conversión a cifras de cada lengua la hace el generador.

## Pares conciliados con el Integrante 4

Los tres pares de `tests/pares_tests.rs` se corrigieron para coincidir con el
parser y la gramática documentada:

- "Llegó una nave": `una` es artículo y no deja cantidad en el IR.
- "¿Dónde están las naves?": el sustantivo lleva `plural: true` y Kethari usa `-esh`.
- "Enviamos dos mensajes": la forma es ambigua y el par usa presente, como el parser.

La prueba `cada_frase_en_espanol_recorre_todo_el_flujo` comprueba estos y los
demás pares desde el texto español hasta las traducciones esperadas.

## Ejemplos

"Quince naves llegaron" ->
`Sentence { tense: Past, verb: VENIR, subject: Noun(NAVE x15), object: None }`

"¿Cuándo llegan?" ->
`Question { sentence: { Present, VENIR, subject: ELLOS }, adjunct: CUANDO }`

"¿Quién es usted?" ->
`Question { sentence: { Present, SER, subject: TU, object: Wh(QUIEN) }, adjunct: None }`
