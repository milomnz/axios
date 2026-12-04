# Memoria del proyecto Axios

Traductor de preguntas en español a Kethari y Ozh, escrito en Rust, con los
datos en SQLite. Este documento reúne lo que pide la memoria (BNF, autómata,
modelo de datos y análisis de errores) y enlaza el detalle de cada parte, que
está en su propio archivo de `docs/`.

| Integrante | Parte |
|---|---|
| 1 · Isabela Quintero | Base de datos, carga de archivos, léxico con fechas, historial y CLI |
| 2 · Milo | Normalizador, analizador léxico (AFD) y corrector |
| 3 · Samuel Herrera | Morfología del verbo, analizador sintáctico y árbol IR |
| 4 · Anderson Arenas | Generadores, validadores, pares de prueba y traducción de regreso |

## 1. Arquitectura

Una pregunta pasa por estas fases. Cada una tiene su módulo y ninguna lleva
palabras ni reglas escritas en el código: todo se lee de la base.

```mermaid
flowchart LR
    CLI["CLI<br/>src/cli"] --> REG["Registro<br/>(RECEIVED)"]
    REG --> NOR["Normalizador<br/>normalizer.rs"]
    NOR --> LEX["Lexer AFD<br/>lexer.rs"]
    LEX --> COR["Corrector<br/>spellchecker.rs"]
    COR --> MOR["Morfología<br/>morphology.rs"]
    MOR --> PAR["Parser<br/>parser.rs"]
    PAR --> IR["Árbol IR<br/>src/ir"]
    IR --> GK["Generador<br/>Kethari"]
    IR --> GO["Generador<br/>Ozh"]
    GK --> VK["Validador<br/>Kethari"]
    GO --> VO["Validador<br/>Ozh"]
    VK --> FIN["Historial<br/>(estado final)"]
    VO --> FIN
    DB[("SQLite<br/>axios.db")] -.-> NOR & COR & MOR & PAR & GK & GO & VK & VO
```

| Fase | Qué hace | Archivo |
|---|---|---|
| Registro | Guarda la pregunta antes de traducirla, para que ninguna se pierda | `src/db/history.rs` |
| Normalizador | Minúsculas, tildes, signos `¿?` y números en letras a cifras ("dos mil quince" → 2015). Único lugar con `regex` | `src/frontend/normalizer.rs` |
| Analizador léxico | AFD escrito a mano: tokens `Word`, `Number`, `¿`, `?` con línea y columna | `src/frontend/lexer.rs` |
| Corrector | Distancia de Levenshtein propia contra el vocabulario español vigente de la base | `src/frontend/spellchecker.rs` |
| Morfología | Infinitivo, tiempo, persona y número del verbo, con desinencias e irregulares de la base | `src/frontend/morphology.rs` |
| Parser | Descendente recursivo sobre la BNF; entrega el árbol IR | `src/frontend/parser.rs` |
| Árbol IR | Describe la pregunta con conceptos, sin palabras de ninguna lengua | `src/ir/mod.rs` |
| Generadores | Escriben Kethari (SOV, base 6) y Ozh (VSO, base 10) con el léxico y las reglas de la base | `src/backends/` |
| Validadores | Vuelven a leer cada traducción con su propio lexer y parser antes de aprobarla | `src/validation/` |
| Historial | Guarda lo corregido, cada traducción, si es válida y el motivo de cada fallo | `src/db/history.rs` |

La orden `traducir --traza` muestra la salida de cada fase.

## 2. Gramática BNF del español

Detalle completo: [`bnf.md`](bnf.md).

Los terminales son categorías, no palabras: el parser pregunta a la base si
una palabra es pronombre, sustantivo, verbo, interrogativo, artículo o
negación. Cada no terminal de la gramática es una función `parse_*` en
`src/frontend/parser.rs`. Ahí también están la asignación de sujeto y objeto
según la valencia del verbo, el sujeto omitido ("¿Cuándo llegan?" → ELLOS), los
posesivos y los casos fuera de alcance, que dan un error con posición.

## 3. Autómata del analizador léxico

Detalle completo, con el diagrama de estados y la tabla de transiciones:
[`automata_afd.md`](automata_afd.md).

- Estados: `Start` (inicial), `Word`, `Number` y cuatro estados de error.
- Alfabeto dividido en 5 clases: letra, dígito, espacio, `¿`/`?` y otro.
- Recorre el texto una sola vez con `char_indices()`, sin `regex` ni retroceso.
- Errores con línea y columna: palabra con dígitos (`nave2`), número con
  letras (`15abc`), número mayor que 9999 y carácter desconocido (`@`).

## 4. Árbol de representación intermedia

Detalle completo: [`arbol_ir.md`](arbol_ir.md).

El árbol nombra todo con la `semantic_key` de la tabla `concepts` (VENIR,
ELLOS, NAVE, CUANDO). Así el analizador del español y los generadores no
dependen el uno del otro. Por ejemplo, "¿Cuándo llegan?" queda como una
pregunta con verbo VENIR, en presente, sujeto ELLOS e interrogativo CUANDO.

## 5. Modelo de datos

Detalle completo, con el diagrama entidad-relación: [`modelo_datos.md`](modelo_datos.md).

- El significado (`concepts`) va separado de las palabras de cada lengua (`lexicon`).
- Cada palabra tiene vigencia: vale desde `valid_from` hasta `valid_to`. Una
  corrección cierra la fila vieja y abre una nueva; no se borra nada. Así la
  orden `palabra teka en <fecha>` responde qué significaba en ese momento.
- `sources` guarda cada archivo cargado, `signals` las señales y
  `corrections` cada corrección del manual.
- `translations` guarda cada pregunta: texto original, texto corregido,
  traducción, validez y motivo por lengua, y estado (`RECEIVED`, `TRANSLATED`,
  `PARTIAL` o `REJECTED`).
- `cargar` lee un archivo en una sola transacción: si una línea falla no se
  carga nada, y cargar dos veces el mismo archivo no duplica datos. La semana
  2 se incorpora así, sin recompilar.

## 6. Generadores y validadores

Detalle completo: [`memoria_traduccion_y_validacion.md`](memoria_traduccion_y_validacion.md).

| | Kethari | Ozh |
|---|---|---|
| Orden | sujeto, objeto, verbo | verbo, sujeto, objeto |
| Pasado / futuro | sufijo `-ok` / `-ime` | `ʔoka` / `venu` al inicio |
| Negación | prefijo `nu-` | `ne` antes del verbo |
| Pregunta | `ka` al final | prefijo `ʔa-` en el verbo |
| Números | base 6 (deducida de las señales) | base 10 |

## 7. Análisis de errores

Ninguna fase inventa: si algo no está respaldado por la base, la fase se
detiene y dice qué pasó y dónde. La pregunta queda en el historial con el
motivo.

| Fase | Situación | Qué responde el sistema |
|---|---|---|
| Carga | Línea con formato inválido | `malo.txt, linea 2: tipo de linea desconocido «BASURA». No se cargo nada del archivo` |
| Lexer | Carácter fuera del alfabeto | `carácter inesperado '@' en línea 1, columna 9` |
| Lexer | Palabra con dígitos | `palabra con dígitos mezclados «nave2» en línea 1, columna 9` |
| Lexer | Número mayor que 9999 | `número fuera de rango (máximo 9999): «10000» en línea 1, columna 9` |
| Corrector | Palabra mal escrita cercana a una conocida | La corrige y lo muestra: `Entendido como: cuando llegan` |
| Parser | Palabra que no está en el vocabulario | `no conozco la palabra «dinero»`, con línea y columna |
| Parser | Posesivo ambiguo (`su`, `sus`) | Pide aclararlo con `de él`, `de ellos` o `de ustedes` |
| Generador | La lengua no tiene palabra para el concepto | `KETHARI no tiene palabra para TIERRA en el manual` (después de la corrección de `teka`) |
| Validador | La frase generada no cumple la gramática | Se guarda como no válida y no se transmite |
| Historial | Solo una lengua sale bien | Estado `PARTIAL`: se guarda la válida y el motivo de la otra |

### Limitaciones conocidas

- **`su` y `sus` se rechazan.** "Su planeta" puede ser de él, de ellos o de
  ustedes, y el equipo decidió no elegir uno sin datos. "El planeta de
  ellos" sí se traduce. Ver la bitácora (2026-12-03).
- **El corrector solo conoce el vocabulario del manual.** Una palabra que no
  está en él puede corregirse hacia otra parecida ("guerra" → "querra"). En
  ese caso la oración no se traduce, porque el parser no la reconoce; no se
  inventa una traducción.
- **Ozh siempre usa la partícula `tho`** ("lo deducimos"), porque el
  traductor deduce y no observa. Ver la bitácora (2026-11-23).

## 8. Pruebas

Se ejecutan con `cargo test`. Resultado actual: **133 pruebas, todas pasan.**

| Archivo | Pruebas | Qué cubre |
|---|---|---|
| Pruebas dentro de `src/` | 39 | Normalizador, lexer, morfología, parser, fechas, hora, CLI |
| `tests/db_tests.rs` | 9 | Carga, idempotencia, corrección de `teka`, historial |
| `tests/frontend_int2_tests.rs` | 11 | Normalizador, AFD y corrector con la base |
| `tests/frontend_int3_tests.rs` | 8 | Morfología, parser y posesivos |
| `tests/kethari_tests.rs` | 15 | Generador Kethari contra las señales |
| `tests/ozh_tests.rs` | 16 | Generador Ozh contra las señales |
| `tests/numbers_tests.rs` | 5 | Números en base 6 y base 10 |
| `tests/validation_tests.rs` | 17 | Validadores: las señales pasan y los casos inválidos se rechazan |
| `tests/pares_tests.rs` | 6 | **31 pares** de pregunta y traducción esperada, de punta a punta |
| `tests/reverse_tests.rs` | 7 | Traducción de regreso al español |

## 9. Bitácora de decisiones

Las decisiones fechadas, con sus opciones y la prueba de cada una, están en
[`bitacora.md`](bitacora.md): 45 entradas repartidas entre los cuatro
integrantes, del 2026-11-20 al 2026-12-03.

## 10. Uso de herramientas de inteligencia artificial

La declaración está en la sección 9 de
[`memoria_traduccion_y_validacion.md`](memoria_traduccion_y_validacion.md).
El programa final no usa servicios de IA ni conexión de red para traducir.
