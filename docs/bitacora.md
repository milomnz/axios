# Bitacora de decisiones

## 2026-11-20 · Integrante 1 · Como guardar los cambios de significado

**Problema.** El sistema debe incorporar correcciones del manual y responder que se creia en un momento que significaba cada palabra.

**Opciones.** (a) Actualizar la fila del lexico y guardar el valor viejo en una tabla de auditoria. (b) No modificar filas: cada fila tiene `valid_from` y `valid_to`, y una correccion cierra una y abre otra.

**Decision.** (b). Con (a), la consulta "que significaba en la fecha t" tiene que reconstruir el pasado desde la auditoria. Con (b) es un solo `WHERE valid_from <= t AND (valid_to IS NULL OR t < valid_to)`.

**Prueba.** `la_correccion_de_la_semana_2_versiona_teka` en `tests/db_tests.rs`, y `axios palabra teka en <fecha>`.

## 2026-11-20 · Integrante 1 · Desde cuando vale una correccion

**Problema.** La correccion de `teka` llega en el archivo de la semana 2, sin fecha propia. Las señales traen el dia (8, 9, 10) pero no una fecha del calendario.

**Opciones.** (a) Vigente desde el dia de la señal. (b) Vigente desde el momento en que se carga el archivo.

**Decision.** (b). Lo que se quiere auditar es que creia el sistema cuando tradujo algo, y antes de cargar el archivo el sistema creia que `teka` era "tierra". El "dia" de las señales es un numero de noche, no una fecha.

**Prueba.** `la_correccion_de_la_semana_2_versiona_teka`.

## 2026-11-20 · Integrante 1 · Que pasa con "tierra" en Kethari tras la correccion

**Problema.** Tras la correccion, `teka` significa "territorio reclamado". El manual no da otra palabra Kethari para "tierra".

**Opciones.** (a) Dejar `teka` tambien como "tierra". (b) "Tierra" se queda sin palabra en Kethari.

**Decision.** (b). La correccion dice que el significado anterior era un error; mantenerlo seria transmitir algo que el manual ya no respalda. Una pregunta con "tierra" no se traducira a Kethari y dira por que. En Ozh sigue siendo `mak`.

**Prueba.** `la_correccion_de_la_semana_2_versiona_teka` y `reaplicar_correcciones_o_recargar_el_manual_no_deshace_nada`.

## 2026-11-20 · Integrante 1 · Base numerica de Kethari

**Problema.** El manual solo da cifras Kethari del 0 al 5 y no dice como se forman los numeros mayores.

**Opciones.** (a) Base 10 como Ozh, sin poder escribir 6 a 9. (b) Base 6.

**Decision.** (b), porque es lo unico que explica las tres señales con numeros: `ra-sel` = 2·6+3 = 15 (dia 3), `ti-vo` = 1·6+0 = 6 (dia 7) y `mok-ra` = 4·6+2 = 26 (dia 10, que la semana 2 traduce como veintiseis). Se carga desde `data/deducciones_equipo.txt` como fuente `TEAM`, separada del manual.

**Prueba.** `el_manual_queda_en_la_base` comprueba la regla; la conversion la prueba el generador Kethari.

## 2026-11-20 · Integrante 1 · La señal desconocida del dia 6

**Problema.** "Ya los escuchamos." no tiene transcripcion ni pertenece a ninguna de las dos lenguas.

**Opciones.** (a) Descartarla. (b) Guardarla sin transcripcion y sin aportar palabras.

**Decision.** (b). Es una de las 15 señales registradas y debe quedar, pero no se sabe en que lengua esta ni que palabras tiene, asi que no respalda ninguna traduccion.

**Prueba.** `carga_las_15_senales_de_la_semana_1`.

## 2026-11-20 · Integrante 1 · anul y anir

**Problema.** Las dos se traducen "nosotros", pero el manual dice que linguistica no cree que sean sinonimos.

**Opciones.** (a) Marcar una como inclusiva y otra como exclusiva. (b) Guardar las dos para el mismo concepto con la nota del manual.

**Decision.** (b). Con las señales disponibles no se puede demostrar la diferencia, y la condicion 3 prohibe inventar. Que forma usa el generador lo decide el integrante 4 y lo anota aqui.

**Prueba.** `el_manual_queda_en_la_base`.

## 2026-11-20 · Integrante 1 · Hora de los registros

**Problema.** Hay que guardar cuando llego cada pregunta y cada archivo, y comparar fechas en `historial desde` y `palabra en`.

**Opciones.** (a) Hora UTC. (b) Hora local, con milisegundos, como texto `AAAA-MM-DD HH:MM:SS.mmm`.

**Decision.** (b). Quien consulta escribe fechas locales, y el texto en ese formato se ordena igual que el tiempo. Los milisegundos evitan empates entre una carga y una traduccion hechas en el mismo segundo. Una fecha sin hora vale como inicio del dia en `historial desde` y como final del dia en `palabra en`.

**Prueba.** `completa_fechas` en `src/db/mod.rs`.

## 2026-11-22 · Integrante 1 · Espanol sin tildes en la base

**Problema.** Las preguntas llegan muchas veces sin tildes, y en la base habia palabras con tilde ("cuando" con tilde, "vendran" con tilde). Comparar las dos formas obliga a quitar tildes en cada consulta.

**Opciones.** (a) Guardar con tildes y quitarlas al comparar. (b) Guardar el espanol sin tildes, igual que queda la pregunta despues del normalizador.

**Decision.** (b). La base y la salida del normalizador usan la misma forma, asi el corrector y la morfologia comparan directamente. Se pierde la diferencia entre "tu" pronombre y "tu" posesivo, "el" pronombre y "el" articulo, y "que" interrogativo y "que" conjuncion; esa diferencia la resuelve el analizador sintactico por la posicion en la oracion. La ñ se conserva, porque el enunciado la trata aparte de las tildes ("sin tildes, sin ñ") y "año" no es "ano". Las palabras de Kethari y Ozh no se tocan (ʔ y ü son parte de la transcripcion), ni los archivos de senales, que se cargan tal como los entrega Axios.

**Prueba.** `el_manual_queda_en_la_base` en `tests/db_tests.rs`.

## 2026-11-23 · Integrante 4 · Forma del árbol de representación intermedia

**Problema.** Los generadores necesitan el árbol del Integrante 3, que aún no existe. Esperar al parser bloquea el desarrollo de Kethari y Ozh.

**Opciones.** (a) Esperar a que el parser entregue su árbol. (b) Definir una versión inicial del árbol como contrato, desarrollar los generadores contra ella y dejar al Integrante 3 completarla.

**Decisión.** (b). El árbol nombra todo con `semantic_key` de la tabla `concepts`, para no depender de ninguna lengua, y separa el interrogativo que es argumento (`Argument::Wh`) del que no lo es (`adjunct`). Lo pendiente queda en `docs/arbol_ir.md`.

**Prueba.** Pruebas del módulo `ir` en `src/ir/mod.rs`.

## 2026-11-23 · Integrante 4 · Plural en el árbol

**Problema.** Kethari marca plural con `-esh` aunque haya número ("quince naves" -> `kumesh`). Ozh no marca plural nunca. El analizador podría marcar el plural gramatical o no.

**Opciones.** (a) Confiar solo en el campo `plural` del parser. (b) Que el generador también considere plural toda cantidad mayor que uno.

**Decisión.** (b), con `NounPhrase::is_plural()`. Así un parser que olvide marcar el plural no produce `kum` en lugar de `kumesh` en Kethari.

**Prueba.** `la_cantidad_mayor_que_uno_hace_plural` en `src/ir/mod.rs`.

## 2026-11-23 · Integrante 4 · De dónde sale la base numérica al generar números

**Problema.** Kethari cuenta en base 6 y Ozh en base 10. El generador necesita saber cual usar, que separador y como se llama cada cifra.

**Opciones.** (a) Dejar 6 y 10 como constantes en el generador. (b) Leer base, separador y cifras de la base de datos.

**Decisión.** (b). El enunciado prohibe escribir reglas dentro del código, y así una corrección futura del manual se aplica con `cargar` sin recompilar. Si falta una regla o una cifra, el generador devuelve un error en lugar de suponer un valor. El cero se escribe como una sola cifra (`vo`, `zu`) y el máximo es 9.999.

**Prueba.** `kethari_usa_base_6_como_en_las_senales`, `ozh_usa_base_10_como_en_las_senales` y `sin_reglas_en_la_base_no_se_inventa_nada` en `tests/numbers_tests.rs`.

## 2026-11-23 · Integrante 4 · Cuál forma de "nosotros" usa el generador de Kethari

**Problema.** El manual da `anul` y `anir` para "nosotros" y lingüistica no cree que sean sinónimos. En las señales, `anir` aparece en oraciones en pasado (días 1, 4 y 10) y `anul` en presente y futuro (días 2 y 7), pero son cinco casos y no hay una regla explícita.

**Opciones.** (a) Elegir según el tiempo verbal, imitando las señales. (b) Usar siempre la primera forma cargada.

**Decisión.** (b). Cinco observaciones no demuestran una regla, y una regla de ese tipo en el código sería inventar lo que el manual no dice. Las dos formas están respaldadas por señales, así que la que sale es válida; el validador de Kethari debe aceptar ambas. Si Axios aclara la diferencia, se cambia en la base.

**Prueba.** `dia_1_enviamos_mensajes_usa_anul_aunque_la_senal_diga_anir` y `dia_4_no_los_vimos_a_ustedes_lleva_nu_antes_del_verbo_y_ok_despues` en `tests/kethari_tests.rs`.

## 2026-11-23 · Integrante 4 · Orden de poseedor y cantidad en Kethari

**Problema.** El manual dice que el poseedor va delante de lo poseído y que los números van delante del sustantivo, pero no dice que va primero cuando hay ambos ("sus quince naves").

**Opciones.** (a) Poseedor, número, sustantivo. (b) Número, poseedor, sustantivo.

**Decisión.** (a), porque el poseedor se refiere al grupo completo y no al sustantivo solo. Ninguna señal registrada trae los dos a la vez, así que queda como supuesto a corregir si Axios publica un ejemplo.

**Prueba.** `el_poseedor_va_delante_de_lo_poseido` en `tests/kethari_tests.rs` cubre el poseedor solo.

## 2026-11-23 · Integrante 4 · Interrogativo de cantidad ("cuántos")

**Problema.** En "cuántas naves llegaron", la cantidad es lo que se pregunta. El árbol no trae un número y la palabra interrogativa debe ocupar su posición de interrogativo.

**Opciones.** (a) Dejar `cuantos` junto al sustantivo. (b) Tratarlo como cualquier otro interrogativo: sale al inicio en Kethari y al final en Ozh.

**Decisión.** (b), por la regla 3.3.7 (la palabra interrogativa va al principio). Ninguna señal lo confirma; es una aplicación de la regla general.

**Prueba.** `cuantas_naves_pone_el_interrogativo_al_inicio` en `tests/kethari_tests.rs`.

## 2026-11-23 · Integrante 4 · Qué partícula evidencial usa el generador de Ozh

**Problema.** Toda oración en Ozh lleva `zi` (lo vimos), `mar` (nos lo dijeron) o `tho` (lo deducimos) después del verbo. El español de los funcionarios no dice cómo se sabe lo que se pregunta, y el manual admite que no se sabe a qué se refiere la partícula en las preguntas (3.5). En las señales se reparten así: `zi` en los días 1, 4 y 8; `mar` en 5, 6 y 7; `tho` en 2, 3, 9 y 10, sin un patrón que permita predecir cuál va.

**Opciones.** (a) `zi`, que afirma haber visto. (b) `mar`, que afirma que otros lo dijeron. (c) `tho`, que solo dice que se dedujo. (d) Elegir por el tiempo o el sujeto, imitando las señales.

**Decisión.** (c) como valor por defecto, guardado en la base como `EVIDENTIAL_DEFAULT` y no en el código. Es la que menos afirma sobre lo que sabemos, y el director de Axios advirtió que una palabra equivocada puede sonar a amenaza. (d) se descartó porque los datos no sostienen una regla. `generate_with` permite elegir otra de las tres; cualquier partícula fuera del manual se rechaza.

**Prueba.** `la_particula_por_defecto_sale_de_la_base` y `una_particula_fuera_del_manual_se_rechaza` en `tests/ozh_tests.rs`. Los demás casos fijan la partícula de cada señal con `generate_with` para comprobar el resto de la gramática.

## 2026-11-23 · Integrante 4 · Pasado sin `ʔoka` en la señal del día 4

**Problema.** La señal del día 4 en Ozh, `ne ʔim zi ʔenka gor` ("No vimos ninguna nave"), está en pasado en español pero no lleva `ʔoka`, y el manual (3.4.3) dice que el pasado se marca con `ʔoka` al inicio. Las otras señales en pasado (días 1 y 8) sí lo llevan.

**Opciones.** (a) Seguir la señal y omitir `ʔoka` si hay negación. (b) Seguir la regla del manual y poner siempre `ʔoka` en pasado.

**Decisión.** (b). Una sola señal no basta para crear una excepción, y el decodificador "todavía se está calibrando". El generador produce `ʔoka ne ʔim zi ʔenka gor`; el validador de Ozh debe aceptar ambas formas al leer señales ajenas.

**Prueba.** `dia_4_en_pasado_el_manual_pide_oka_aunque_la_senal_no_lo_traiga` en `tests/ozh_tests.rs`.

## 2026-11-23 · Integrante 4 · Orden de cantidad, sustantivo y poseedor en Ozh

**Problema.** Ozh pone el número delante del sustantivo y el poseedor detrás, y el manual no dice cómo se combinan.

**Opciones.** (a) Número, sustantivo, poseedor. (b) Sustantivo, poseedor, número.

**Decisión.** (a), porque respeta las dos reglas sin mover ninguna. Ninguna señal trae ambos a la vez; queda como supuesto.

**Prueba.** `dia_8_visitaron_nuestro_mundo_pone_el_poseedor_detras` cubre el poseedor; el orden con ambos no tiene señal que lo confirme.

## 2026-11-23 · Integrante 4 · Cómo lee el validador lo que generó el generador

**Problema.** El enunciado pide que el validador sea un analizador independiente y que rechace frases inválidas. Si usará el código de los generadores, un error de los generadores pasaría como válido.

**Opciones.** (a) Comparar la frase con la que produciría el generador. (b) Un lexer y un parser propios por lengua, que solo comparten con los generadores la lectura de la base.

**Decisión.** (b). El lexer de cada lengua reconoce palabras completas contra el vocabulario vigente y solo parte los afijos que la gramática define (`nu-`, `-ok`, `-ime`, `-esh` en Kethari; `ʔa-` en Ozh). Las palabras no se parten buscando otras dentro, así que `ʔenka` en Ozh no se lee como `ʔen` más `ka`. El parser comprueba la forma de la frase según la gramática documentada al inicio de `src/validation/kethari.rs` y `src/validation/ozh.rs`. Todo lo que no reconoce se rechaza con la posición del problema.

**Prueba.** `acepta_todas_las_senales_registradas_de_kethari`, `acepta_todas_las_senales_registradas_de_ozh` y `lee_lo_que_generan_los_generadores` en `tests/validation_tests.rs`; el resto son casos que deben rechazarse.

## 2026-11-23 · Integrante 4 · Qué acepta el validador que el generador no produce

**Problema.** Las señales reales no siempre siguen al pie de la letra las reglas del manual (el día 4 de Ozh no trae `ʔoka`; `anul` y `anir` se alternan). Un validador demasiado estricto rechazaría lo que las propias voces dijeron.

**Opciones.** (a) Validar exactamente lo que el generador produce. (b) Aceptar todo lo que la gramática permite y las señales muestran.

**Decisión.** (b). El validador acepta `ʔoka` ausente, las dos formas de "nosotros" y las tres partículas evidenciales, y las 20 señales con transcripción pasan. Rechaza lo que el manual no respalda: palabras desconocidas, orden incorrecto, `ka` fuera de lugar, partícula evidencial ausente, números mayores que uno con sustantivo singular y cifras mal formadas.

**Prueba.** Las dos pruebas que recorren los archivos de señales, y las de rechazo en `tests/validation_tests.rs`.

## 2026-11-24 · Integrante 4 · Cómo se reúnen generador y validador

**Problema.** La orden `traducir` necesita, para cada lengua, la traducción, el resultado del validador y el motivo cuando algo falla. Si las dos lenguas se tratan juntas, un error en una impediría transmitir la otra.

**Opciones.** (a) Fallar toda la pregunta si una lengua falla. (b) Cada lengua con su propio resultado.

**Decisión.** (b), con `translate_ir` en `src/backends/mod.rs`. Una salida que el validador rechaza se conserva con su motivo pero se marca como no válida, para que no se transmita y quede auditable en el historial. La traza anota generador y validador de cada lengua. La condición 1 de Axios se cumple igual: siempre hay respuesta, con la traducción o con una explicación.

**Prueba.** `una_lengua_sin_palabra_no_bloquea_a_la_otra_y_explica_el_motivo` y `la_traza_anota_generador_y_validador_de_cada_lengua` en `tests/pares_tests.rs`.

## 2026-11-24 · Integrante 4 · Frases ambiguas al leer Kethari y Ozh

**Problema.** Al leer una frase, un pronombre pegado a un sustantivo admite dos lecturas. En Kethari, `anul parn` es "nosotros" y "paz" (sujeto y objeto) o "nuestra paz" (poseedor y poseído); en Ozh pasa lo mismo con un pronombre después de un sustantivo. La gramática del manual no lo resuelve y ningún verbo trae marcada su transitividad.

**Opciones.** (a) Elegir una lectura por regla fija. (b) Devolver todas las lecturas válidas, con la preferida primero.

**Decisión.** (b). El validador sigue aceptando la frase si alguna lectura es válida. `Reading.ir` trae la preferida (la que separa sujeto y objeto) y `Reading.alternatives` las demás. Así no se descarta una lectura que podría ser la correcta, y quien use el árbol decide. En las pruebas de pares, el árbol original debe estar entre las lecturas.

**Prueba.** `los_validadores_recuperan_el_arbol_de_cada_par_entre_sus_lecturas` en `tests/pares_tests.rs` y `una_frase_ambigua_devuelve_las_dos_lecturas` en `tests/reverse_tests.rs`.

## 2026-11-23 · Integrante 4 · Sustantivo seguido de pronombre en Ozh

**Problema.** En Ozh el poseedor va detrás de lo poseído, así que `thüm ʔenka` es "nuestro mundo". Pero un sustantivo sujeto seguido de un pronombre objeto tendría la misma forma.

**Opciones.** (a) Leerlo siempre como poseedor. (b) Intentar las dos lecturas.

**Decisión.** (a). Con el orden verbo, sujeto, objeto, las dos lecturas son frases válidas, y el validador solo debe decidir si la frase es válida, no cuál de ellas fue la intención. Si se hace la traducción de regreso al español (bonus), esta ambigüedad habrá que resolverla ahí.

**Prueba.** `dia_8_visitaron_nuestro_mundo_pone_el_poseedor_detras` y `acepta_todas_las_senales_registradas_de_ozh`.

## 2026-11-24 · Integrante 4 · Alcance de la traducción de regreso al español

**Problema.** El bonus pide traducir de Kethari y Ozh al español. El español de la base va sin tildes (decisión del Integrante 1), y ninguna de las dos lenguas tiene artículos, generó ni, en Ozh, plural.

**Opciones.** (a) Agregar reglas de acentuación, artículos y concordancia en el código. (b) Escribir el español que la base respalda: palabras de la base, desinencias y formas irregulares de las tablas, números en cifras, poseedor como "de nosotros" y "a" delante de un pronombre objeto.

**Decisión.** (b). La condición 3 de Axios es no inventar y las reglas del español viven en la base; agregar artículos o tildes por código sería escribir reglas fuera de ella. El resultado es español comprensible pero sin pulir ("¿Quien envio mensaje?").

**Prueba.** `tests/reverse_tests.rs`.

## 2026-11-28 · Integrante 3 · Datos morfológicos del español fuera del código

**Problema.** El analizador debe reconocer presente, pasado y futuro de los verbos conocidos, incluidas formas irregulares, pero el enunciado prohíbe escribir el léxico o las reglas dentro del código fuente y exige incorporar cambios sin recompilar.

**Opciones.** (a) Programar una función distinta para conjugar cada verbo. (b) Leer de SQLite las desinencias regulares, las formas irregulares y los infinitivos vigentes mediante un contrato independiente del almacenamiento.

**Decisión.** (b). `VerbLexicon` separa el algoritmo morfológico de su fuente de datos. Las desinencias indican conjugación, tiempo, persona, número y si se agregan a la raíz o al infinitivo; las excepciones se consultan como formas irregulares. De este modo la morfología no contiene la lista de verbos del manual y una forma nueva puede cargarse como dato.

**Prueba.** `irregular_futuro`, `regular_pasado`, `futuro_regular_sobre_el_infinitivo`, `forma_regular_invalida_si_hay_irregular` e `is_known_form_acepta_infinitivos_y_conjugadas` en `src/frontend/morphology.rs`.

## 2026-11-28 · Integrante 3 · Conservar las lecturas morfológicas ambiguas

**Problema.** Al normalizar sin tildes, formas diferentes pueden quedar escritas igual. Por ejemplo, `envio` puede representar presente en primera persona (`envío`) o pasado en tercera persona (`envió`), y `-amos` puede pertenecer al presente o al pasado.

**Opciones.** (a) Elegir un tiempo dentro del analizador morfológico. (b) Devolver todas las lecturas válidas y dejar que el parser use la concordancia y el contexto para escoger.

**Decisión.** (b). `morphology::analyze` devuelve una lista de análisis. El parser descarta las lecturas que no concuerdan con el sujeto; si todavía quedan varias, prefiere presente, luego pasado y finalmente futuro. Esta preferencia es necesaria porque, sin tildes ni contexto adicional, algunas frases no tienen una solución única. En particular, `enviamos` se interpreta como presente por defecto; los pares que exijan pasado deben usar una forma no ambigua o documentar otra decisión.

**Prueba.** `envio_sin_tilde_tiene_dos_lecturas` en `src/frontend/morphology.rs`, `quien_envio_el_mensaje_elige_el_pasado_por_concordancia` y `te_escucho_prefiere_el_presente_y_el_clitico_es_objeto` en `src/frontend/parser.rs`.

## 2026-11-28 · Integrante 3 · Futuro perifrástico con «ir a»

**Problema.** El expediente exige reconocer tanto el futuro simple como expresiones del tipo `van a llegar`. El verbo conjugado de la perífrasis es `ir`, pero el concepto que se debe enviar es `VENIR` y no el auxiliar.

**Opciones.** (a) Entregar `IR` como verbo principal y dejar la conversión al generador. (b) Reconocer en el parser la secuencia auxiliar + preposición + infinitivo y producir directamente el verbo principal en futuro.

**Decisión.** (b). El léxico identifica qué infinitivo actúa como auxiliar y qué palabra es la preposición de la construcción. La persona y el número se toman de la forma conjugada del auxiliar; el infinitivo final aporta el verbo semántico. El IR queda así independiente de la forma particular usada en español.

**Prueba.** `van_a_llegar_es_futuro_tercera_plural` en `src/frontend/morphology.rs` y `van_a_llegar_es_futuro` en `src/frontend/parser.rs`.

## 2026-11-28 · Integrante 3 · Asignación de sujeto y objeto mediante la valencia

**Problema.** En español el sujeto puede aparecer antes o después del verbo, y un sintagma nominal posterior no siempre es objeto: `Queremos paz` contiene un objeto, mientras que `Llegaron quince naves` contiene un sujeto pospuesto.

**Opciones.** (a) Tratar siempre el primer sintagma como sujeto y el segundo como objeto. (b) Combinar posición, preposición, concordancia y valencia del verbo: intransitiva, transitiva o copulativa.

**Decisión.** (b). Un constituyente anterior al verbo se propone como sujeto. Después del verbo, los transitivos reciben objeto, los intransitivos reciben sujeto y los copulativos separan sujeto y complemento. La valencia debe proceder del léxico, no de comparaciones con verbos escritos dentro del parser. Los interrogativos nominales ocupan el hueco correspondiente con las mismas reglas.

**Prueba.** `queremos_paz`, `cuantas_naves_llegaron_es_el_sujeto`, `cuantos_ciclos_esperaran_es_el_objeto`, `es_el_una_criatura_distingue_el_pronombre_del_articulo` y `a_quien_escuchan_ustedes_deja_quien_como_objeto` en `src/frontend/parser.rs`.

## 2026-11-28 · Integrante 3 · Pronombre para el sujeto omitido

**Problema.** El español permite omitir el sujeto, pero Kethari y Ozh lo exigen. Una frase como `¿Cuándo llegan?` debe producir un sujeto explícito en el IR antes de llegar a los generadores.

**Opciones.** (a) Dejar `subject = None` y hacer que cada generador adivine el sujeto. (b) Completarlo en el parser con la persona y el número obtenidos del verbo y una correspondencia consultada al léxico.

**Decisión.** (b). El parser completa el sujeto una sola vez para que ambos generadores reciban la misma interpretación. Se usan `YO`, `TU`, `EL`, `NOSOTROS`, `USTEDES` y `ELLOS` para primera, segunda y tercera persona singular y plural respectivamente. Por tanto, una tercera persona plural omitida se representa como `ELLOS`.

**Prueba.** `cuando_llegan_completa_el_sujeto_omitido`, `queremos_paz` y `van_a_llegar_es_futuro` en `src/frontend/parser.rs`.

## 2026-11-28 · Integrante 3 · «un» y «una» como artículos, no como cantidad

**Problema.** `un` y `una` pueden aparecer dentro de numerales compuestos, pero también son artículos. Si siempre se convierten en el número uno, `Llegó una nave` produciría una cantidad que las señales no respaldan: la señal 1 de Ozh traduce `un mensaje` como `vesh`, sin `ois`.

**Opciones.** (a) Convertir todo `un` o `una` en `Number(1)`. (b) Conservarlos como artículos cuando están sueltos y convertirlos únicamente como parte de un numeral que el normalizador haya reconocido; `uno` y la cifra `1` sí son cantidades explícitas.

**Decisión.** (b). El parser descarta los artículos porque ninguna de las dos lenguas alienígenas los posee. La distinción debe conservarse desde el normalizador y el lexer: un artículo llega como palabra y una cantidad ya reconocida llega como token numérico.

**Prueba.** `es_el_una_criatura_distingue_el_pronombre_del_articulo` en `src/frontend/parser.rs`. La señal 1 de Ozh (`ʔoka dra zi ʔenka vesh`) es la evidencia lingüística de la decisión.

## 2026-11-28 · Integrante 3 · Negación indefinida con «ninguno» y «ninguna»

**Problema.** En `No vimos ninguna nave`, `ninguna` no expresa la cantidad numérica cero en las señales: la salida de Ozh contiene `gor` sin cifra. Tampoco debe perderse el hecho de que la oración es negativa.

**Opciones.** (a) Convertir `ninguna` en cantidad exacta cero. (b) Tratarla como determinante sin cantidad, descartarla del sintagma y exigir que el núcleo verbal esté negado.

**Decisión.** (b). El IR conserva `negated = true` y deja la nave sin cantidad. Esto coincide con la señal registrada y evita inventar una representación numérica que no aparece en ella. `ninguno` y `ninguna` se cargan como palabras funcionales, no como números.

**Prueba.** La regla está documentada en `docs/bnf.md` y los datos correspondientes están en `data/espanol_base.txt`. `primera_persona_negacion_y_cliticos_llegan_al_ir` prueba `No vimos ninguna nave` por el flujo SQLite real, y `ninguno_sin_no_se_rechaza_en_su_span` comprueba el rechazo sin `no` y su columna exacta, ambos en `tests/frontend_int3_tests.rs`.

## 2026-11-28 · Integrante 3 · Clíticos como objetos y rechazo de referentes desconocidos

**Problema.** Los pronombres átonos `me`, `te` y `nos` funcionan como objetos. En cambio, formas sin tilde como `los`, `las` y `la` también pueden ser artículos, y en una frase aislada el sistema no siempre sabe a quién representan.

**Opciones.** (a) Elegir siempre un pronombre posible. (b) Usar el contexto sintáctico: reconocer los clíticos inequívocos como objetos y aceptar `los`/`las`/`la` solamente cuando una construcción duplicada `a + pronombre` identifica el referente; en otro caso, rechazar con una explicación.

**Decisión.** (b). `te escucho` produce `TU` como objeto. En `no los vimos a ustedes`, el complemento explícito identifica el objeto como `USTEDES` y evita duplicarlo en el IR. Si el referente no puede demostrarse, el parser no lo inventa.

**Prueba.** `te_escucho_prefiere_el_presente_y_el_clitico_es_objeto` en `src/frontend/parser.rs`. La señal 4 de Kethari (`anir ulesh nukorok`) respalda la resolución de `no los vimos a ustedes`, comprobada además por el flujo SQLite real en `primera_persona_negacion_y_cliticos_llegan_al_ir` de `tests/frontend_int3_tests.rs`.

## 2026-11-28 · Integrante 3 · Cómo se reconoce una pregunta

**Problema.** Las entradas pueden llegar sin `¿`, sin `?` o sin ambos signos. El parser debe distinguir preguntas de afirmaciones sin depender exclusivamente de una puntuación que el funcionario puede omitir.

**Opciones.** (a) Exigir siempre los dos signos. (b) Considerar pregunta toda entrada con al menos un signo de interrogación o con un interrogativo inicial; sin signos ni interrogativo, tratarla como afirmación.

**Decisión.** (b). El parser acepta apertura, cierre, ambos o ninguno y marca como pregunta la presencia de `qué`, `cuándo`, `dónde`, `cuántos` o `quién` en la construcción interrogativa. Esto tolera las entradas incompletas descritas por el expediente sin convertir arbitrariamente una afirmación en pregunta.

**Prueba.** `cuando_llegan_completa_el_sujeto_omitido`, `quien_envio_el_mensaje_elige_el_pasado_por_concordancia` y `a_quien_escuchan_ustedes_deja_quien_como_objeto` en `src/frontend/parser.rs`; la producción formal está en `docs/bnf.md`.

## 2026-11-28 · Integrante 3 · Resolución provisional del posesivo «su»

**Problema.** Al quitar tildes y género, `su` puede corresponder a `EL`, `ELLOS`, `TU` en tratamiento de usted o `USTEDES`. El expediente exige posesivos, pero no aporta una señal que desambigüe esas lecturas.

**Opciones.** (a) Rechazar siempre `su` por ambiguo. (b) Elegir al sujeto cuando su clave está entre los poseedores posibles y, si no coincide, usar `USTEDES` como destinatario por defecto. (c) Extender el IR para conservar varios poseedores posibles.

**Decisión.** Se implementó provisionalmente (b) para poder producir un IR único con el contrato actual: `visitaron su mundo` asigna el mundo a `ELLOS`. Esta decisión no está demostrada por el manual ni por las señales y deberá revisarse con el equipo antes de la entrega. Si se aplica estrictamente la condición de no inventar, debe sustituirse por (a) o por (c).

**Prueba histórica.** La antigua prueba `su_sigue_al_sujeto_omitido` comprobaba ese comportamiento provisional. Fue sustituido por la decisión posterior sobre posesivos ambiguos.

## 2026-11-30 · Integrante 3 · Límite de cantidades y errores con posición

**Problema.** El expediente solo exige cantidades entre 0 y 9.999 y pide tokens con posición exacta. El parser no debe aceptar silenciosamente una cantidad fuera de alcance ni devolver un error sin indicar dónde ocurrió.

**Opciones.** (a) Recortar o aceptar cualquier valor y dejar el fallo a los generadores. (b) Rechazar en el parser toda cantidad superior a 9.999 y asociar cada error al `Span` del token responsable.

**Decisión.** (b). El lexer rechaza las cantidades superiores a 9.999 antes de construir el IR; el parser también valida el límite de los tokens que recibe. Las palabras desconocidas, problemas de concordancia y estructuras incompletas también conservan línea y columna para explicar por qué la entrada no pudo traducirse.

**Prueba.** `palabra_desconocida_da_error_con_posicion` en `src/frontend/parser.rs` comprueba un error sintáctico con posición. `lexer_rechaza_entradas_invalidas_con_posicion` comprueba el rechazo de `10000` y su `Span`; `pipeline_completo_frontend_y_translate` comprueba que `diez mil naves` se normaliza a `10000 naves` y se rechaza en el flujo de `translate`, ambas en `tests/frontend_int2_tests.rs`. El par «Llegaron 9999 naves» en `tests/pares_tests.rs` cubre el límite permitido de extremo a extremo.

## 2026-11-30 · Integrante 3 · Adaptador SQLite como instantánea del léxico vigente

**Problema.** La morfología y el parser dependen de los contratos `VerbLexicon` y `GrammarLexicon`, pero consultar SQLite dentro de cada método ocultaría errores porque esos traits no devuelven `Result`. Además, la valencia, la concordancia pronominal y la preposición `a` no estaban representadas de forma inequívoca en la base.

**Opciones.** (a) Consultar SQLite en cada método y convertir silenciosamente cualquier error en una lista vacía. (b) Cargar antes del análisis una instantánea validada de todos los datos vigentes y ejecutar el parser sobre ella. (c) Escribir las palabras y correspondencias faltantes directamente en Rust.

**Decisión.** (b). `SqliteGrammarLexicon::load` realiza todas las consultas al comienzo y devuelve un error si la base no puede leerse. La instantánea contiene desinencias, irregulares, infinitivos, clases de palabra, auxiliares, `a` personal, valencias y concordancia de pronombres. Se añadieron datos cargables `VALENCIA`, `PERSONAL_A` y `PRONOMBRE_ES`; así el adaptador no decide por cadenas de verbos o pronombres escritas en el código.

**Prueba.** `morfologia_lee_desinencias_e_irregulares_de_sqlite`, `clases_reales_conservan_plural_posesivo_y_clitico`, `parser_funciona_con_el_adaptador_sqlite` y `preposicion_personal_no_se_confunde_con_otras_preposiciones` en `src/frontend/sqlite_lexicon.rs`.
## 2026-11-29 · Integrante 2 · Articulos indefinidos un/una frente al numeral 1

**Problema.** En `data/espanol_base.txt`, `un` y `una` estan registrados tanto como articulos (`FUNCIONAL|un|ARTICLE`) como numerales (`NUMERAL_ES|un|1`). Si el normalizador convierte todo `un` o `una` suelto en `1`, frases como "Enviamos un mensaje" o "¿Es el una criatura?" pierden su articulo antes del parser.

**Opciones.** (a) Convertir tambien `un` y `una` sueltos a `1`. (b) Convertir `un` y `una` solo dentro de numerales compuestos (`treinta y una`, `ciento un`, `un mil`, `mil una`) y dejar `un`/`una` sueltos intactos para el analizador sintactico.

**Decision.** (b). Solo `uno` (y los compuestos como `veintiun`, `treinta y un`, `ciento una`, `un mil`) representan un valor numerico inequivoco sin ambiguedad con el articulo indefinido.

**Prueba.** `normalizador_preserva_articulos_un_y_una` y `normalizador_convierte_numeros_en_palabras` en `tests/frontend_int2_tests.rs`.

## 2026-11-29 · Integrante 2 · Estandarizacion de signos de interrogacion y conservacion de ñ

**Problema.** Los funcionarios envian texto sucio sin signo `¿`, sin signo `?` al final, con signos repetidos (`¿¿...??`), o sin `ñ` ("anos", "ano"). Al mismo tiempo, las oraciones declarativas ("Queremos paz.") no deben convertirse en preguntas.

**Opciones.** (a) Agregar `¿?` a toda entrada sin signos. (b) Estandarizar y balancear `¿?` unicamente en clausulas que ya contienen al menos un signo `?` o `¿`, eliminando puntuacion decorativa y tildes pero conservando la `ñ`.

**Decision.** (b), alineado con la decision del 2026-11-22 sobre el español en SQLite. Si una pregunta trae `?` sin `¿` se antepone `¿`, y si trae `¿` sin `?` se cierra con `?`; las afirmaciones quedan sin signos de pregunta.

**Prueba.** `normalizador_estandariza_signos_y_conserva_enie` en `tests/frontend_int2_tests.rs`.

## 2026-11-29 · Integrante 2 · AFD lexico sobre char_indices con Span en bytes y linea/columna en caracteres

**Problema.** Caracteres UTF-8 multibyte como `¿` (2 bytes) o `ñ` (2 bytes) hacen que el desplazamiento en bytes difiera del numero de columna visible por el usuario.

**Opciones.** (a) Guardar todo en bytes o todo en indices de caracteres. (b) Recorrer la entrada con `char_indices()` en un AFD explicito, guardando `start`/`end` en bytes (para hacer slicing `&input[start..end]`) y `line`/`column` 1-indexados en caracteres Unicode.

**Decision.** (b). Permite recuperar el lexema exacto en $O(1)$ con los bytes y reportar errores lexicos (`UnexpectedChar`, `NumberOutOfRange`, `InvalidNumber`, `InvalidWord`) en la columna real que ve el funcionario.

**Prueba.** `lexer_afd_produce_tokens_y_spans_exactos` y `lexer_rechaza_entradas_invalidas_con_posicion` en `tests/frontend_int2_tests.rs`.

## 2026-11-29 · Integrante 2 · Umbral de Levenshtein, desempate ñ/n y expansion morfologica desde SQLite

**Problema.** La funcion `db::spanish_words` devuelve infinitivos, sustantivos en singular, funcionales e irregulares, pero no conjugaciones regulares ("llegan", "llegaron") ni plurales ("naves", "mensajes"). Si el corrector no los reconoce como validos, los deformaria al infinitivo o singular. Ademas, errores de una letra sin `ñ` ("ano") empatan en distancia 1 con otras palabras ("uno").

**Opciones.** (a) Hardcodear listas de palabras conjugadas y plurales en el corrector. (b) Construir `SqliteSpanishLexicon` combinando en memoria las tablas vigentes de SQLite (`lexicon`, `es_function_words`, `es_irregular_forms`, `es_verb_endings` y plurales regulares de sustantivos/posesivos), aplicando umbral maximo 0/1/2 segun longitud y priorizando dentro de ese umbral la equivalencia fonetica/ortografica del español (`ñ/n`, `ll/y`, `qu/c/k`, `b/v`, `g/j`, `z/c/s`, `h` muda) para resolver casos reales como `"yegan" -> "llegan"` y `"kien" -> "quien"` sin alterar `levenshtein_distance` ni codificar vocabulario.

**Decision.** (b). Respeta la regla de no codificar vocabulario en Rust, nunca altera palabras validas ni numeros, y reacciona automaticamente a cargas nuevas (`cargar senales_semana2.txt`).

**Prueba.** `corrector_con_sqlite_no_altera_validas_y_corrige_errores` y `corrector_incorpora_cambios_de_semana2_sin_recompilar` en `tests/frontend_int2_tests.rs`.

## 2026-12-01 · Integrante 3 · Verificación integral de morfología y parser

**Problema.** Las pruebas unitarias del parser usaban un léxico simulado y no demostraban que las decisiones morfológicas y sintácticas funcionaran después del normalizador, lexer, corrector y carga real desde SQLite.

**Opciones.** (a) Conservar únicamente pruebas unitarias aisladas. (b) Añadir pruebas de integración que construyan la base inicial, procesen texto español por el frontend real y comparen el IR; incluir además una traducción que alcance generadores y validadores.

**Decisión.** (b). La cobertura integral incluye sujeto tácito, perífrasis de futuro, primera persona plural, negación indefinida, clítico duplicado, posesivo, cantidad, plural, interrogativo de cantidad y error con `Span`. Los determinantes negativos se cargan desde `es_negative_determiners`, sin escribir las palabras españolas dentro del parser.

**Prueba.** Los siete casos de `tests/frontend_int3_tests.rs` atraviesan SQLite y el frontend real. `translate_ejecuta_parser_generadores_y_validadores` confirma además que el IR producido es aceptado por ambos generadores y validadores.

## 2026-12-01 · Integrante 3 · Posesivos pospuestos y variantes plurales

**Problema.** Las formas `nuestros`, `sus`, `hogares`, `mundos` y `criaturas` no estaban cargadas. Además, el parser rechazaba `la nave de ustedes`, aunque el IR ya puede guardar un pronombre en `NounPhrase.possessor`.

**Opciones.** (a) Codificar las formas y la palabra `de` directamente en el parser. (b) Agregar las variantes al archivo del español y representar en SQLite qué enlace introduce un pronombre poseedor.

**Decisión.** (b). Las variantes se cargan con `FORMA_ES`. `POSESIVO_DE|de` alimenta `es_possessive_de`, y el parser acepta únicamente `de + pronombre`; un poseedor sustantivo continúa fuera de alcance. No fue necesario cambiar el IR ni los generadores.

**Prueba.** `posesivos_y_plurales_adicionales_se_cargan_desde_sqlite` cubre las formas nuevas. `de_mas_pronombre_se_convierte_en_poseedor` comprueba el IR y el paso por ambos generadores y validadores. `preposicion_personal_no_se_confunde_con_otras_preposiciones` verifica que `de` no se confunda con la `a` personal ni con `en`.
## 2026-12-01 · Integrante 4 · Tres pares que el parser resuelve distinto a mis árboles a mano

**Problema.** Al conectar el parser con los generadores, tres de los 30 pares escritos a mano no coincidían con lo que sale de punta a punta: «Llegó una nave», «¿Dónde están las naves?» y «Enviamos dos mensajes».

**Opciones.** (a) Forzar al parser para que dé lo que yo había supuesto. (b) Corregir mis pares donde el parser sigue lo que dicen el manual y la gramática.

**Decisión.** (b) en los tres casos.
- «una nave»: `una` es artículo y no cantidad; la señal 1 de Ozh transcribe «un mensaje» sin número. Salen `kum vinok` y `ʔoka sur tho gor`.
- «las naves»: el plural gramatical sí se marca y Kethari lo exige, así que sale `kumesh`. Ozh no marca plural, por eso al comparar árboles se ignora esa marca.
- «enviamos»: es igual en presente y en pasado. El parser prefiere el presente (regla 8 de `docs/arbol_ir.md`), así que el par queda en presente. Quien quiera el pasado debe escribir «enviamos ayer» o usar otra forma, y eso hoy queda fuera de alcance.

**Prueba.** `cada_frase_en_espanol_recorre_todo_el_flujo` en `tests/pares_tests.rs` pasa las 30 frases por `translate` y compara con las dos traducciones esperadas.

## 2026-12-03 · Integrante 1 · Marcas de tiempo repetidas en el mismo milisegundo

**Problema.** La prueba `la_correccion_de_la_semana_2_versiona_teka` fallaba cuando se ejecutaba sola: la carga inicial y la de la semana 2 recibían el mismo `loaded_at`, porque la hora solo tiene milisegundos. Entonces el instante "antes de la corrección" coincidía con el `valid_from` de la versión nueva, y la consulta histórica devolvía TERRITORIO_RECLAMADO en lugar de TIERRA.

**Opciones.** (a) Esperar con `sleep` entre cargas. (b) Guardar más precisión (microsegundos). (c) Que cada marca sea estrictamente posterior a la última registrada.

**Decisión.** (c). `db::now()` toma la hora actual y, si no es mayor que la última marca de `sources` o `translations`, usa el milisegundo siguiente. (a) depende de la velocidad de la máquina y alarga todo. (b) solo hace el empate menos probable, no imposible. Con (c), "antes" y "después" de una corrección nunca comparten marca, y el orden de las marcas es el orden real de las operaciones.

**Prueba.** `la_hora_nunca_se_repite_ni_retrocede` en `src/db/mod.rs` (cruza segundo, día y año sin depender del reloj) y `la_correccion_de_la_semana_2_versiona_teka`, que pasó 20 ejecuciones seguidas.

## 2026-12-03 · Integrante 3 · Aclaración de posesivos ambiguos

**Problema.** `su` y `sus` pueden referirse a distintos poseedores; ni siquiera la coincidencia con el sujeto permite determinar el referente con certeza.

**Opciones.** (a) Seguir asignando el poseedor según el sujeto o por defecto. (b) Rechazar los casos ambiguos y pedir una aclaración. (c) Extender el IR y la interfaz para conservar y elegir entre varias lecturas.

**Decisión.** (b), por decisión de Samuel: el parser rechaza un posesivo con varias claves posibles y pide una forma explícita, como `el mundo de ellos`. Los posesivos no ambiguos y `de + pronombre` siguen admitidos. Esto evita elegir una interpretación no confirmada, pero limita la aceptación directa de `su planeta`, que el enunciado menciona expresamente; el equipo debe valorar y justificar esa limitación.

**Prueba.** `su_ambiguo_se_rechaza` en `src/frontend/parser.rs` y `posesivos_ambiguos_no_generan_traducciones`, `posesivos_y_plurales_adicionales_se_cargan_desde_sqlite` y `de_mas_pronombre_se_convierte_en_poseedor` en `tests/frontend_int3_tests.rs`.

## Cierre definitivo de la decisión sobre `su` y `sus`

La entrada anterior queda confirmada como decisión final del equipo: no se
asigna automáticamente `su` o `sus` al sujeto ni a un poseedor por defecto.
Cuando hay varias claves posibles, el parser devuelve un error con posición y
solicita una aclaración explícita (`de él`, `de ellos` o `de ustedes`). La forma
`de + pronombre` sí se transforma en `NounPhrase.possessor` y los posesivos que
no son ambiguos continúan aceptándose. Esta política evita inventar información
semántica y está cubierta por las pruebas de rechazo y de posesivo pospuesto.
