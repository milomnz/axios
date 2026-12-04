# Gramática BNF del español de Axios (v1)

Entrada: el flujo de `Token` de `frontend/token.rs`. Salida: el `Ir` de `src/ir/mod.rs`.
Oráculo: los 31 pares de `tests/pares_tests.rs`.

## Terminales: categorías, no palabras

El parser nunca compara con cadenas como "no", "ir" o "su". Pregunta al léxico a qué categoría
pertenece cada palabra. Fuente de cada categoría:

| Terminal | Qué es | Fuente en la BD |
|---|---|---|
| `PRON` | yo, tú/usted, él, nosotros, ustedes, ellos | `concepts.category = PRONOUN` y sus formas en `lexicon` / `FORMA_ES` |
| `SUST` | sustantivo (singular o plural) | `NOUN`; las formas plurales están cargadas en `espanol_base.txt` |
| `V`, `V_INF` | verbo conjugado / infinitivo | `VERB` + `es_verb_endings` + `es_irregular_forms` |
| `WH_ADV` | cuándo, dónde | `INTERROGATIVE` (`CUANDO`, `DONDE`) |
| `WH_QUIEN`, `WH_QUE`, `WH_CUANTOS` | interrogativos nominales | `INTERROGATIVE` (`QUIEN`, `QUE`, `CUANTOS`) |
| `NUMERO` | cantidad 0..9999 | token `Number(u16)` del normalizador |
| `ART`, `NEG`, `PREP_A`, `AUX_IR` | artículo, "no", "a", "ir" | `es_function_words` (ARTICLE, NEGATION, PREPOSITION, AUXILIARY) |
| `POSS` | mi, tu, su, nuestro... | `FORMA_ES` con nota «posesivo» |
| `POSESIVO_DE` | enlace de un poseedor pospuesto (`de + PRON`) | `es_possessive_de` |
| `CLITICO` | nos, te, me; `los`/`las`/`la` solo cuando sigue `a + PRON` | `FORMA_ES` con nota «clitico»; `los`/`la`/`las` también existen como `ARTICLE` |
| `NINGUNO` | ninguno, ninguna | `es_negative_determiners`; el parser exige `NEG` |
| `QOPEN`, `QCLOSE`, `EOF` | ¿  ?  fin | `TokenKind` |

## Gramática

```
<entrada>      ::= [ QOPEN ] <cuerpo> [ QCLOSE ] EOF

<cuerpo>       ::= WH_ADV <oracion>
                 | [ PREP_A ] <wh_arg> <oracion>      ; "¿A quién escuchan ustedes?"
                 | <oracion>

<wh_arg>       ::= WH_QUIEN | WH_QUE | WH_CUANTOS SUST

<oracion>      ::= [ <sujeto> ] <nucleo> { <complemento> }

<sujeto>       ::= PRON | <sn>

<nucleo>       ::= [ NEG ] { CLITICO } ( V | <perifrasis> )
<perifrasis>   ::= AUX_IR PREP_A V_INF            ; "van a llegar" -> futuro

<complemento>  ::= [ PREP_A ] ( PRON | <sn> )

<sn>           ::= [ ART | POSS | NINGUNO ] [ <cantidad> ] SUST [ POSESIVO_DE PRON ]
<cantidad>     ::= NUMERO | WH_CUANTOS
```

Un procedimiento por no terminal: `parse_entrada`, `parse_cuerpo`, `parse_wh_arg`, `parse_oracion`,
`parse_sujeto`, `parse_nucleo`, `parse_perifrasis`, `parse_complemento`, `parse_sn`, `parse_cantidad`.

`parse_oracion` decide si hay sujeto antes del verbo mirando la categoría del primer token:
`PRON`, `ART`, `POSS`, `NUMERO`, `NINGUNO`, `SUST` empiezan un sujeto; `NEG`, `CLITICO`, `V`, `AUX_IR`
empiezan el núcleo. Los homógrafos (ver abajo) necesitan mirar el token siguiente.

## Asignación de papeles (acciones semánticas)

La gramática solo agrupa. Los papeles sujeto/objeto se asignan al terminar la oración:

1. Todo constituyente **antes** del verbo (sin `wh`) es el sujeto.
2. Tras el verbo, un `PRON` sin `PREP_A` es el sujeto si todavía no hay; con `PREP_A` es objeto.
3. Tras el verbo, un `<sn>` depende de la **valencia** del verbo:
   - intransitivo o copulativo: es el sujeto (`Llegaron quince naves`, `¿Dónde está tu planeta?`);
   - transitivo: es el objeto (`Queremos paz`).
4. Con verbo copulativo (`SER`) el segundo constituyente es el complemento, y va en `object`
   (`¿Es él una criatura?`, `¿Quién es usted?`).
5. `wh_arg` ocupa el hueco que queda:
   - `WH_QUE` -> siempre objeto;
   - `WH_QUIEN` -> sujeto, salvo con `PREP_A` o con verbo copulativo, donde es objeto;
   - `WH_CUANTOS SUST` -> sujeto con verbo intransitivo, objeto con transitivo
     (`¿Cuántas naves llegaron?` frente a `¿Cuántos ciclos esperarán?`).
6. `CLITICO` es siempre el **objeto** (nos -> `NOSOTROS`, te -> `TU`).
7. Si al final no hay sujeto, se completa con la persona y número del verbo (tabla abajo).
8. `ART` y `NINGUNO` se descartan. `NINGUNO` exige `NEG` en el núcleo.
9. `POSESIVO_DE PRON` asigna directamente la clave del pronombre a
   `NounPhrase.possessor`; no admite un segundo poseedor en el mismo sintagma.

### Sujeto tácito -> pronombre

| Persona y número | Clave |
|---|---|
| 1ª singular | `YO` |
| 2ª singular | `TU` |
| 3ª singular | `EL` |
| 1ª plural | `NOSOTROS` |
| 2ª plural | `USTEDES` |
| 3ª plural | `ELLOS` (pares 5, 12, 21) |

### Poseedor de `su`

`su` y `sus` tienen varios poseedores posibles en el léxico. La decisión final
del equipo es rechazar estas formas cuando no hay información suficiente para
identificar al poseedor y pedir una aclaración mediante `de + pronombre`, por
ejemplo «el mundo de ellos». Así no se inventa una referencia que el texto no
proporciona. La forma «su planeta» del enunciado debe aclararse como «el planeta
de él», «el planeta de ellos» o «el planeta de ustedes» antes de traducirse.

## Homógrafos y lecturas ambiguas (sin tildes)

| Caso | Regla |
|---|---|
| `el` / `él` | `ART` si lo que sigue puede iniciar un `<sn>` sin ser otro artículo; si no, `PRON` (`Es el una criatura`) |
| `tu` / `tú` | `POSS` si lo que sigue es sustantivo o cantidad; si no, `PRON` |
| `los` / `la` / `las` | `ART` si lo que sigue es sustantivo o cantidad; `CLITICO` si lo que sigue es verbo. Como clítico solo se acepta con duplicación `a + PRON` (señal 4); sin ella, error explicado, porque no se puede saber si se refiere a ellos o a ustedes y el documento prohíbe inventar |
| `un`, `una` | como palabras sueltas son `ART`: se descartan y no dejan cantidad (documento, señal 1 de Ozh: «un mensaje» -> `vesh`; Kethari no tiene artículos). `uno` y las cifras sí son cantidad. El par «Llegó una nave» refleja esta decisión |
| `llegó`/`llego`, `envió`/`envio`, `escucho` | `analyze` devuelve las lecturas; se elige la que concuerda con el sujeto. Con sujeto tácito y varias lecturas, **presente** (par 28) |
| `-amos` (presente/pasado) | presente por defecto cuando no hay información suficiente para distinguirlo. El par «Enviamos dos mensajes» refleja esta decisión |

## Plural

`NounPhrase.plural` es verdadero si la palabra está en plural. Con cantidad distinta de uno el plural
se cumple en español de todos modos, y `is_plural()` del IR ya cubre ambos casos. El par
«¿Dónde están las naves?» marca `plural: true`; Kethari lo representa con el sufijo `-esh`.

## Lo que sale directamente del documento

- `usted` y `tú` son `TU`; `ella` es `EL`; `ellas` es `ELLOS` (léxico 3.1).
- `ser vivo` son DOS palabras pero un solo sustantivo (`CRIATURA`): el parser debe reconocerlo antes de tratar `ser` como verbo.
- Señal 4: `no los vimos a ustedes` deja un solo objeto, `USTEDES`: el clítico `los` se descarta cuando le sigue `a + PRON`.
- `ir a + infinitivo` es futuro (sección 5.3).

## Casos fuera de alcance (error claro con `Span`)

Oraciones con más de un verbo, complementos de lugar o tiempo, poseedor sustantivo (`la nave de los
humanos`), palabras que no están en el léxico (se retienen y se explican, no se inventan), imperfecto.
`De + pronombre` sí está soportado (`la nave de ustedes`).

## Decisiones para la bitácora

1. Sujeto tácito 3ª plural -> `ELLOS`.
2. `su`/`sus` ambiguos -> pedir un poseedor explícito con `de + pronombre`.
3. Lectura preferida ante ambigüedad: concordancia con el sujeto; si no hay, presente.
4. `-amos` -> presente por defecto (par 19 actualizado).
5. `un`/`una` -> artículo, se descarta (señal 1 del documento); `uno` y las cifras son cantidad.
6. Pregunta: con `¿?` o con interrogativo inicial; sin ninguno, afirmación.
7. Imperfecto y perfecto compuesto: no soportados.
8. `los`/`las` clítico: solo con `a + PRON`; si no, explicación (condición 3 del documento: no se inventa nada).
9. `ninguna`/`ninguno` -> se descarta y exige `NEG`.
10. `de + pronombre` -> `NounPhrase.possessor`; `de + sustantivo` queda fuera de alcance.
