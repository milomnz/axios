# Autómata Finito Determinista (AFD) del Analizador Léxico

Implementación de referencia: `src/frontend/lexer.rs` y `src/frontend/token.rs`.  
Pruebas asociadas: `lexer_afd_produce_tokens_y_spans_exactos` y `lexer_rechaza_entradas_invalidas_con_posicion` en `tests/frontend_int2_tests.rs`.

---

## 1. Definición Formal del Autómata

El analizador léxico del español se modela como un **Autómata Finito Determinista con salida (transductor determinista)** $M = (Q, \Sigma, \delta, q_0, F)$ que recorre la cadena UTF-8 en una sola pasada sobre `char_indices()`, sin expresiones regulares ni retroceso (*backtracking*).

### 1.1 Conjunto de estados $Q$

- **$q_0$ (`State::Start`):** estado inicial y estado de reposo entre tokens. Acepta el fin de entrada emitiendo `Eof`.
- **$q_W$ (`State::Word`):** acumula una palabra alfabética española guardando su inicio `(start_byte, start_line, start_col)`.
- **$q_N$ (`State::Number`):** acumula una secuencia de dígitos ASCII guardando su inicio `(start_byte, start_line, start_col)`.
- **Estados transitorios de emisión de delimitadores (colapsados en código sobre `Start`):**
  - Emisión directa de `QuestionMarkOpen` al leer `'¿'` y retorno inmediato a $q_0$.
  - Emisión directa de `QuestionMarkClose` al leer `'?'` y retorno inmediato a $q_0$.
- **Estados sumidero de error léxico ($Q_{\text{err}}$):** detienen el análisis informando el `Span` exacto:
  - $e_{\text{palabra}}$ (`LexError::InvalidWord`): palabra con dígitos mezclados (ej. `nave2`).
  - $e_{\text{num}}$ (`LexError::InvalidNumber`): número con letras mezcladas (ej. `15abc`).
  - $e_{\text{rango}}$ (`LexError::NumberOutOfRange`): entero fuera de `0..=9999` (ej. `10000`).
  - $e_{\text{char}}$ (`LexError::UnexpectedChar`): símbolo ajeno al alfabeto (ej. `@`, `-`).

### 1.2 Alfabeto de entrada $\Sigma$ (partición disjunta)

El universo de valores escalares Unicode (`char`) se particiona en **5 clases mutuamente excluyentes**, garantizando determinismo estricto ($|\delta(q, c)| = 1$):

| Clase | Definición en `src/frontend/lexer.rs` | Caracteres |
|---|---|---|
| **$L$** (Letra) | `is_spanish_letter(c)` | `a-z`, `A-Z`, `ñ`, `Ñ`, `á`, `é`, `í`, `ó`, `ú`, `ü`, `Á`, `É`, `Í`, `Ó`, `Ú`, `Ü` |
| **$D$** (Dígito) | `is_digit(c)` (`c.is_ascii_digit()`) | `0-9` |
| **$S$** (Espacio) | `is_space(c)` | `' '`, `'\t'`, `'\r'`, `'\n'` |
| **$I$** (Interrogación) | `c == '¿' \|\| c == '?'` | `'¿'` (`QuestionMarkOpen`), `'?'` (`QuestionMarkClose`) |
| **$O$** (Otro $\notin \Sigma$) | complemento $U \setminus (L \cup D \cup S \cup I)$ | cualquier otro carácter (`@`, `#`, `-`, `/`, etc.) |

### 1.3 Estado inicial y estados de aceptación

- **Estado inicial:** $q_0 = \text{Start}$ con coordenadas `(line = 1, col = 1)`.
- **Estados de aceptación al alcanzar `EOF`:** $F = \{q_0, q_W, q_N\}$ (en $q_N$ sujeto a la guarda aritmética de rango $0 \le \text{valor} \le 9999$).

---

## 2. Diagrama de Estados del AFD

### 2.1 Vista completa (estados operativos y transiciones a error)

```mermaid
stateDiagram-v2
    direction LR

    [*] --> Start : line=1, col=1

    Start --> Start : S (espacio) / avanzar line, col
    Start --> Start : I ('¿' o '?') / emitir QuestionMark
    Start --> Word : L (letra) / fijar inicio del Span
    Start --> Number : D (dígito) / fijar inicio del Span
    Start --> UnexpectedChar : O (otro) / error en (line, col)

    Word --> Word : L (letra) / col += 1
    Word --> Start : S (espacio) / emitir Word, avanzar
    Word --> Start : I ('¿' o '?') / emitir Word + QuestionMark
    Word --> InvalidWord : D (dígito) / consumir alfanum y rechazar
    Word --> UnexpectedChar : O (otro) / error en (line, col)

    Number --> Number : D (dígito) / col += 1
    Number --> Start : S (espacio) [0..9999] / emitir Number(n)
    Number --> Start : I ('¿' o '?') [0..9999] / emitir Number(n) + QuestionMark
    Number --> NumberOutOfRange : S, I o EOF [> 9999] / rechazar Span numérico
    Number --> InvalidNumber : L (letra) / consumir alfanum y rechazar
    Number --> UnexpectedChar : O (otro) / error en (line, col)

    Start --> Eof : EOF / emitir Eof
    Word --> Eof : EOF / emitir Word + Eof
    Number --> Eof : EOF [0..9999] / emitir Number(n) + Eof
    Eof --> [*]
```

### 2.2 Flujo detallado con acciones semánticas sobre el `Span`

```mermaid
flowchart TD
    Q0(["q0 · Start"])
    QW(["qW · Word (start_byte, start_line, start_col)"])
    QN(["qN · Number (start_byte, start_line, start_col)"])
    QF(["Aceptación · Emite TokenKind::Eof"])

    EW["Error · InvalidWord\n(ej. 'nave2')"]
    EN["Error · InvalidNumber\n(ej. '15abc')"]
    ER["Error · NumberOutOfRange\n(ej. '10000')"]
    EC["Error · UnexpectedChar\n(ej. '@', '-')"]

    Q0 -->|"S: espacio (' ', \\t, \\r, \\n)\nactualiza line/col"| Q0
    Q0 -->|"I: '¿' o '?'\nemite QuestionMarkOpen/Close"| Q0
    Q0 -->|"L: letra española\nguarda inicio y col += 1"| QW
    Q0 -->|"D: dígito 0-9\nguarda inicio y col += 1"| QN
    Q0 -->|"O: otro carácter"| EC
    Q0 -->|"EOF"| QF

    QW -->|"L: letra española\ncol += 1"| QW
    QW -->|"S: espacio\nemite Word(&input[start..byte])"| Q0
    QW -->|"I: '¿' o '?'\nemite Word y luego QuestionMark"| Q0
    QW -->|"D: dígito 0-9\nconsume resto alfanumérico"| EW
    QW -->|"O: otro carácter"| EC
    QW -->|"EOF\nemite Word(&input[start..len])"| QF

    QN -->|"D: dígito 0-9\ncol += 1"| QN
    QN -->|"S: espacio y valor <= 9999\nemite Number(u16)"| Q0
    QN -->|"I: '¿' o '?' y valor <= 9999\nemite Number(u16) y QuestionMark"| Q0
    QN -->|"S, I o EOF y valor > 9999"| ER
    QN -->|"L: letra española\nconsume resto alfanumérico"| EN
    QN -->|"O: otro carácter"| EC
    QN -->|"EOF y valor <= 9999\nemite Number(u16)"| QF
```

---

## 3. Tabla de Transición $\delta(q, c)$ y Salidas

| Estado actual $q$ | $L$ (Letra) | $D$ (Dígito `0-9`) | $S$ (Espacio) | $I$ (`¿` / `?`) | $O$ (Otro) | `EOF` |
|---|---|---|---|---|---|---|
| **`Start`** ($q_0$) | $\to$ `Word` *(marca inicio)* | $\to$ `Number` *(marca inicio)* | $\to$ `Start` *(avanza cursor)* | $\to$ `Start` *(emite `¿`/`?`)* | $\to$ `UnexpectedChar` | **Acepta:** emite `Eof` |
| **`Word`** ($q_W$) | $\to$ `Word` *(`col += 1`)* | $\to$ `InvalidWord` *(consume lexema)* | $\to$ `Start` *(emite `Word`)* | $\to$ `Start` *(emite `Word` + `¿`/`?`)* | $\to$ `UnexpectedChar` | **Acepta:** emite `Word` + `Eof` |
| **`Number`** ($q_N$) | $\to$ `InvalidNumber` *(consume lexema)* | $\to$ `Number` *(`col += 1`)* | si $\le 9999$: $\to$ `Start` *(emite `Number`)*; si no: `NumberOutOfRange` | si $\le 9999$: $\to$ `Start` *(emite `Number` + `¿`/`?`)*; si no: `NumberOutOfRange` | $\to$ `UnexpectedChar` | si $\le 9999$: **Acepta** *(emite `Number` + `Eof`)*; si no: `NumberOutOfRange` |

---

## 4. Justificación Lógica de su Integración en el Pipeline

El AFD ocupa exactamente la **segunda fase** del pipeline (`Normalizador` $\to$ **`Lexer AFD`** $\to$ `Corrector Levenshtein` $\to$ `Parser español`):

1. **Por qué recibe la salida del Normalizador (y no el texto crudo):**
   - **Unificación de numerales compuestos en un único estado:** Expresiones en palabras como `"dos mil quince"` (3 palabras) o cifras con punto `"9.999"` llegan al AFD como `"2015"` y `"9999"`. Esto permite reconocer cualquier cantidad en el único estado `Number` sin memoria sintáctica ni retroceso, y detectar excesos de rango como `"diez mil"` $\to$ `"10000"` $\to$ `NumberOutOfRange` con posición exacta.
   - **Separación limpia entre artículo indefinido (`un`/`una`) y cantidad (`1`):** El normalizador conserva `"un"` y `"una"` sueltos como texto alfabético y solo convierte a `"1"` la palabra `"uno"` o compuestos (`"treinta y una"` $\to$ `"31"`). Así el AFD clasifica automáticamente `"una"` como `TokenKind::Word` (artículo que el parser descarta según la señal 1 de Ozh) y `"1"` como `TokenKind::Number(1)`.
   - **Eliminación de puntuación ornamental sin ocultar errores reales:** El normalizador limpia puntos, comas y signos de exclamación decorativos, pero deja intactos símbolos inválidos (`@`, `-`) y mezclas alfanuméricas (`nave2`, `15abc`) para que el AFD los rechace con coordenadas precisas.

2. **Por qué precede al Corrector Ortográfico Levenshtein:**
   - **Inmunidad de números y delimitadores:** Al tipar cada unidad como `Word`, `Number(u16)`, `QuestionMarkOpen`, `QuestionMarkClose` o `Eof`, el corrector aplica distancia de edición exclusivamente sobre `TokenKind::Word`, sin tocar jamás cantidades ni signos `¿?`.
   - **Bloqueo temprano de entradas corruptas:** Si se usara una simple división por espacios en vez del AFD, un token corrupto como `"nave2"` llegaría al corrector como palabra y se transformaría silenciosamente en `"nave"` o `"naves"` (distancia de Levenshtein 1), violando la Condición 3 de Axios (*no adivinar ni inventar ante datos mal formados*). La transición `Word --D--> InvalidWord` lo impide.
   - **Conservación del `Span` original tras corregir:** Cuando el corrector reemplaza `"yegan"` (5 letras) por `"llegan"` (6 letras), conserva el `Span` medido por el AFD, manteniendo la trazabilidad de línea y columna.

3. **Por qué mantiene coordenadas duales (bytes UTF-8 vs. columnas Unicode):**
   - Caracteres propios del español como `'¿'` y `'ñ'` ocupan **2 bytes en UTF-8 pero 1 columna visual**. Iterar con `char_indices()` permite extraer el lexema con `&input[start_byte..end_byte]` en $O(1)$ sin copias intermedias, mientras `line` y `col` cuentan caracteres Unicode reales para reportar al funcionario la columna exacta donde ocurrió cualquier error léxico o sintáctico.
