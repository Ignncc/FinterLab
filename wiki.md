# FinterLab · Guía de desarrollo de supervivencia e importación

**28 de diciembre de 2026** · 0.9.8-beta.2 · Horizon `c666da0` · Rust → WASM → `.hmod` · [Estado de las betas](ROADMAP.md)

En un mundo local de supervivencia, el jugador construye a mano. Abre la biblioteca con **F8** y elige **Ver en mundo**. Usa **V** para mover el plano, **R** para girarlo y **Enter** para fijar la guía. Después, usa **Enter** o **Re Pág** para subir una capa y **Av Pág** para bajar. **F8 → Plano actual → Materiales** compara el trabajo pendiente con el inventario al abrir el menú.

En creativo, **Enter coloca bloques reales**. El servidor solo permite editar al dueño si está solo y en creativo. FinterEdit es otro proyecto.

Para retomar una tarea, consulta [AGENTS.md](AGENTS.md) y [el estado y las pruebas](DEVELOPMENT_STATUS.md). En `beta/0.9.8-smart-building`, `git diff v0.9.7-beta.2..HEAD -- finterlab/src/` muestra los cambios desde la base anterior. El [README](README.md) cubre instalación y uso.

## Colocación asistida

Prueba de concepto `274c6f1` e integración `deb3c9a`. Desde `4566120` (beta.1.1), [smart.rs](finterlab/src/smart.rs) conserva la preferencia `smart_placement` inicialmente apagada y usa **J** reasignable y F8. Horizon Extras [registra K](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/native_hooks/client_input_reads.rs#L110-L124) y [procesa la tecla física](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/interface/play_input.rs#L289-L300) incluso con modificadores. Si hay conflicto se deshabilita solo el atajo. Los dos botones de F8 y el teclado escriben y releen el mismo ajuste.

| Decisión | Contrato oficial de la Nightly fijada |
| --- | --- |
| Una acción por pulsación de Usar | [interaction_key_mapping_triggered](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/hooks/interaction_key_mapping_triggered.rs#L79-L97): distinguir `Press` y `Held`, mano principal. Consumir la acción asistida y sus repeticiones para evitar un segundo uso. |
| Destino apoyado | [crosshair_target](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/client_view.rs#L300-L306) devuelve la intersección real con alcance y oclusión. El holograma carece de colisión. Se intersecta la cara exterior con la celda contigua del plano orientado mediante un índice X/Z/Y. Se comprueba que esté cargada y vacía, incluso si aún figura como desconocida. Sin barrido adicional del plano. |
| Objeto y ranura | [block_item e item_block](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/block_states.rs#L64-L74) deben coincidir en ambos sentidos. [local_inventory y local_selected_slot](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/players.rs#L482-L493) conservan huecos y orden, excluyendo mano secundaria. `select_hotbar_slot` elige 0–8. Si solo está en 9–35, se aplica la política de reposición siguiente. |
| Interacción y orientación | [send_use_item_on](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/players.rs#L519-L557) envía apoyo, cara real y mano con cursor central y secuencia 0. La cara puede influir en el eje y la mirada en la dirección. Mitad, bisagra y conexiones dependen del juego. Se mantiene `survival::compare` y su conjunto de propiedades estructurales. No se fuerza cámara ni estado. |
| Resultado | Sin predicción local de este envío. Un `true` indica encolado. `Guide::scan_priority` relee primero el destino, comparte las 192 consultas con la comprobación inicial, la selección de errores y la capa, y alimenta la caché existente. Espera hasta 40 ciclos antes de avisar. No hay atribución inequívoca a un paquete: [client_block_changed](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/hooks/client_block_changed.rs#L4-L22) puede omitir estados iguales o reemplazos de columna. Evitamos un hook global por escritura. |

### Orientación de beta.2

[Tabla por familia y cuestionario](docs/0.9.8-beta.2.md#compatibilidad-de-orientación) · [Reglas](finterlab/src/orientation.rs) · [Interacción y reposición](finterlab/src/smart.rs).

**Alcance oficial.** El cliente lee la intersección real y [la rotación local](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/players.rs#L474-L480). El [envío de uso](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/modding/native_client_session.rs#L581-L600) fija el cursor a `[0.5, 0.5, 0.5]`. El [cuerpo del paquete es de solo lectura](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/hooks/client_packet_send_body.rs#L4-L12). No se modifica tráfico ni se simulan pulsaciones.

En el servidor, [state_for_placement](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/levels.rs#L1315-L1337) admite un contexto con punto exacto para consultar un estado hipotético. No transmite ese contexto al uso del jugador ni comprueba permisos o colisiones. [use_item_on_block](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-mod-vocab/src/host/levels.rs#L2350-L2365) crea un actor sin conexión con una pila por valor, por lo que no garantiza el consumo de la mano real. Se descartaron ambas rutas para ejecutar la colocación. La lógica de supervivencia no escribe en el mundo.

**Decisión por celda.** `cell` consulta el índice de la capa en la paleta orientada por `clipboard::oriented`. `Rule::read` clasifica la familia; `allows` evalúa la cara real y, solo cuando procede, la dirección al término del ciclo anterior y la actual. Se evita decidir en el límite entre dos direcciones. Esta comprobación no equivale a una confirmación del servidor. Fuentes de la Nightly:

- [Orden de las direcciones y giro horizontal](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L120-L176), [hornos](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L508-L518), [barriles, observadores y pistones](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L589-L606).
- [Pilares y puertas](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L982-L1015), [umbral 0,5 para la mitad](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L315-L322), [losas, escaleras y trampillas](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L1254-L1305). Se evita apoyar una losa sobre otra idéntica por la [regla de sustitución](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-world/src/level/place.rs#L380-L395).

Se descarta una orientación incompatible antes de seleccionar o intercambiar. En reposición se vuelve a comprobar el objetivo y su dirección; si cambian tras el clic de inventario se termina la verificación sin usar el bloque. Las reglas sin orientación conservan el flujo normal de Smart. Para ampliar la cobertura, añadir la familia en `Rule::read`, documentar el contrato en esta sección y probar tanto el caso permitido como el rechazado y la interrupción durante un intercambio.

`smart_orientation` y `smart_visual` se guardan por separado, activadas inicialmente bajo `smart_placement`. Con orientación desactivada, las familias direccionales usan la mano normal. El HUD reutiliza el texto mientras coincidan celda, cara, idioma y compatibilidad. No recorre el plano ni consulta bloques extra. `survival::compare` comprueba también `orientation` y `vertical_direction`. Las conexiones de vallas, muros y paneles y la forma de esquina de las escaleras pueden cambiar después de colocar: quedan fuera de la comparación estructural.

### Reposición y verificación de beta.1.1

1. [inventory.rs](finterlab/src/inventory.rs) admite bloques apilables sin componentes modificados y una ranura de destino vacía o con otro bloque simple. Se prefiere la barra. `smart_slot=0` conserva el modo manual; 1–9 se convierten a índices 0–8. La reposición se evalúa al pulsar Usar, incluso tras agotar una pila.
2. El canal tipado opcional `finterlab:inventory` v1 solicita una comparación de identificadores y cantidades. Solo se admite el propietario de un mundo integrado a solas en supervivencia y en la dimensión actual. El [payload se procesa como jugador](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/network/lan/raw_inbox.rs#L75-L92). [MenuRef requiere el jugador restaurado](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/modding/native_menu_refs.rs#L382-L435): la comprobación se difiere al final del ciclo. Menú personal 0, cursor vacío, [índices 9–35 y 36–44](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/modding/native_menu_refs.rs#L520-L529).
3. Tras respuesta afirmativa se revalidan mira, selección, guía, aire e inventario local. [swap_inventory_slots](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/modding/native_client_session.rs#L331-L371) usa un único SWAP cuando un extremo está en la barra. Se excluye el puente de tres clics entre dos ranuras de mochila. Hay [predicción local](https://github.com/horizon-rust/horizon/blob/c666da0ce8ba97d5542e9d321d40f9df10455e29/crates/horizon-client/src/game/network/remote/menus.rs#L31-L96); el éxito de la llamada no basta. Se solicita una segunda comparación con las pilas invertidas. Las respuestas se distinguen por operación y fase.
4. Un único intercambio en curso. Hasta 40 ciclos por fase, sin reintentos. Un cambio de objetivo anula el uso pendiente, aunque el intercambio puede haberse completado. Si falta confirmación después del clic, la asistencia queda bloqueada hasta volver al mundo. No hay transacción distribuida ni reversión automática. El servidor solo lee. Se siguen hasta ocho colocaciones distintas dentro del mismo presupuesto de 192 lecturas. Se conservan los parches de caché.

Para probar los tres archivos de referencia en Codespaces con los `.schem` en `dist/`: `FINTERLAB_PLANS="$PWD/dist" cargo test --locked --manifest-path finterlab/Cargo.toml --lib -- --nocapture smart:: inventory:: orientation:: shelf::tests::orientation shelf::tests::f8 panel:: guide:: survival:: format::tests::litematic_crosses clipboard::tests::tilt`. Sin la variable se usan volúmenes sintéticos para CI. Se simulan las observaciones del mundo y las interacciones. Tras compilar el verificador nativo en modo release, `python3 tools/guide_sample.py --orientation > dist/FinterLab-orientacion.schem` genera el ejercicio de 16 bloques, prueba ocho poses y valida la reimportación.

## Dos formas de mostrar el progreso

- **Guía de supervivencia:** `Guide::scan` lee el mundo por tandas. Un bloque completado vuelve a aparecer si se rompe. Las marcas se recalculan al recuperar la guía. La navegación y los materiales dependen de estas observaciones.
- **Colocación en creativo:** el servidor excluye destinos durante la comprobación y confirma escrituras mediante relectura. `progress.rs` retira del holograma los índices de origen recibidos. Una celda excluida no incrementa el recuento de colocadas. La máscara se descarta al terminar. No guardarla en `resume/` ni usarla para calcular materiales.

Ambos flujos actualizan las superficies vecinas. Ver [reglas de invalidación, cámara y límites](docs/rendering.md) y [cuestionario de beta.2](docs/0.9.7-beta.2.md).

## Regresión de importación en la nube

En Linux, `cargo build --release --manifest-path ci/plan/Cargo.toml` y `python3 tools/verify_plans.py` prueban Alpha y un plano de 300.000 bloques. El comprobador simula ocho orientaciones, historial y progreso; después vuelve a importar y compara la segunda exportación Sponge. También exige el rechazo de cuatro entradas dañadas. En Litematica prueba una segunda región a 40 millones de bloques: si su tabla de bloques tiene una longitud incorrecta, solo se conserva la primera región y se informa de la omisión; si es válida, el volumen combinado supera el límite. El tiempo y el máximo de memoria de los procesos nativos incluyen las simulaciones. Para medir FPS, GPU y memoria del mod hace falta Horizon.

Con el mismo comprobador, `python3 tools/guide_sample.py > FinterLab-prueba-23.schem` genera un ejercicio original de 5 × 3 × 2. Usa una ruta de salida nueva. El suelo lleva diez piedras. La construcción requiere además cinco troncos de roble, cuatro vidrios, una puerta de roble, tres velas rojas y dos losas de roble. Sin girar el plano, el tronco horizontal está en la posición relativa (0, 1, 1) y las velas en (1, 1, 1). Si ese tronco está vertical y solo hay una vela, con el resto terminado deberían aparecer 21/23 y dos errores. En la lista quedarían dos velas.

## Dónde hacer cada cambio

| Tarea | Punto de entrada | Qué comprobar |
| --- | --- | --- |
| Progreso y errores | [survival.rs](finterlab/src/survival.rs) · `compare`, `Guide::scan`, `hint` | Solo se cuentan bloques del plano dentro de altura. Una zona sin cargar queda por verificar. |
| Mundo e inventario | [guide.rs](finterlab/src/guide.rs) · `start_guide`, `tick_guide`, `inventory` | Todas las capas al fijar la guía. Si se elige una capa, esa capa tiene prioridad. El límite es de 192 lecturas por ciclo, hasta 96 en la primera pasada de la capa. |
| Materiales y menú | [survival.rs](finterlab/src/survival.rs) · `requirement`, `materials` → [shelf.rs](finterlab/src/shelf.rs) · `snapshot` → [panel.rs](finterlab/src/panel.rs) | La vista Y filtra la capa elegida y Plano suma todas. Ambas incluyen las posiciones sin verificar. Un inventario desconocido se muestra con un guion. |
| Holograma y giro | [scene.rs](finterlab/src/scene.rs) · `Pose`, [clipboard.rs](finterlab/src/clipboard.rs) · `oriented`, [render.rs](finterlab/src/render.rs) · `prepare`, `stage_frame` | Dibujar y comparar la misma orientación. Los aciertos desaparecen y los errores aparecen en rojo. |
| Superficies y capas | [sections.rs](finterlab/src/sections.rs) · `Grid`, [guide.rs](finterlab/src/guide.rs) · `layer` | Al completar o retirar un bloque, comprobar la cara del vecino en el límite entre secciones. Inicio vuelve a todas las capas sin borrar el progreso. |
| Recuperación | [resume.rs](finterlab/src/resume.rs), [resume_data.rs](finterlab/src/resume_data.rs) · `WorldKey`, `Snapshot` | Comprobar la carpeta y dimensión, el giro, los avisos y la lectura de guías antiguas. |
| Edición en creativo | [placement.rs](finterlab/src/placement.rs) · `Task::step_reporting`, [bridge.rs](finterlab/src/bridge.rs) · `apply_reply`, [progress.rs](finterlab/src/progress.rs) · `receive` | Separar exclusiones y escrituras confirmadas. Probar la cancelación durante comprobación y escritura, y el retorno a la vista editable. |
| Importación | [format.rs](finterlab/src/format.rs) · `decode_with`, `lite_region`, `lite_resolved`, `check_tiles` → [blueprint.rs](finterlab/src/blueprint.rs) | `clipboard::read_plan` resuelve cada región antes de mezclarla. `clipboard::resolve` sigue validando la colocación en el servidor. |
| Teclas y permisos | [shortcuts.rs](finterlab/src/shortcuts.rs), [lib.rs](finterlab/src/lib.rs) · `request`, [bridge.rs](finterlab/src/bridge.rs) · `validate` | Cerrar el chat con Enter debe dejar el mundo intacto. Colocación, deshacer y rehacer quedan en creativo. |

## Qué aprovechar de Litematica

[maruohon/litematica](https://github.com/maruohon/litematica) tiene varias ramas. La referencia de arquitectura es `ornithe/1.12.2` en `27efd02`, cuyo [lector declara v4][v4]. La referencia del árbol es `pre-rewrite/fabric/1.21.1-masa` en `dc426db`, que [declara v7 y subversión 1][v7]. Estas versiones corresponden al formato del plano. `MinecraftDataVersion` identifica los datos del juego.

Las referencias Java sirven para consultar el comportamiento. Los apartados siguientes distinguen funciones ya implementadas de propuestas como el aviso por terreno sobrante.

### 1. Retomar la construcción al volver al mundo

Implementado en 0.9.0 para guías fijadas de supervivencia. Litematica separa [los datos por mundo y dimensión][mundo] de [la posición y las opciones de cada plano][posicion].

El SDK fijado expone ClientServer.save_folder y Host.dimension. resume_data.rs guarda el plano portátil comprimido, el nombre, origen, transformación y capa. El nombre del archivo se deriva de la carpeta y dimensión; el contenido también verifica ambos valores. resume.rs recupera solo guías visuales de supervivencia del mundo correspondiente y empieza con todas las marcas Unknown. El mod guarda en el siguiente ciclo tras fijar o cambiar de capa. No guarda el historial creativo.

Para comprobarlo, gira el plano, fija una capa, coloca un bloque, sal y vuelve a entrar. La guía debería conservar el giro y la posición, reconocer el bloque y mantenerse oculta en otro mundo. Ocultar la guía elimina ese guardado. Cambiar a creativo lo preserva. La carpeta es un identificador estable al renombrar el mundo desde el juego, pero no equivale a un UUID si el usuario reutiliza manualmente la carpeta.

### 2. Explicar cada error

El [verificador][estados] separa faltantes, sobrantes, bloque equivocado y estado equivocado. También [revisa por chunks][chunks] y [ordena posiciones por distancia][cercanos].

`Guide::walk` prioriza los conflictos por distancia a la cámara entre las posiciones revisadas de la vista activa. `Reorient` muestra la orientación esperada y, desde 0.9.4, la encontrada al leer el bloque. En 0.9.5 `Guide::navigate` recorre un índice de un bit por celda en la capa activa o el plano entero. La selección manual se vuelve a comprobar dentro del presupuesto del ciclo. En 0.9.6-beta.4, Inicio, F8 → Todas las capas y `/flab layer all` pasan por `State::layer(0)`: cambian el alcance y sueltan la selección manual sin recrear `Guide`.

#### Aire y posiciones omitidas · investigación de 0.9.6-beta.4

La prueba `air_skipped_cells_and_uncovered_gaps_never_request_world_edits` combina una celda de aire explícito, un índice inválido, un bloque que el registro no reconoce y una posición entre dos regiones. Las cuatro acaban en cero: `imported` convierte las entradas inválidas en aire, `Blueprint::resolve_import` pone a cero los estados desconocidos y `lite_resolved` inicializa los huecos a cero. Los contadores no guardan sus posiciones. `Guide::new` evita leerlas y `Blueprint::cells` evita colocarlas. El archivo Sponge reexportado tampoco conserva esa distinción.

Para una futura opción de detección de sobrantes, habría que guardar la procedencia **antes** de sustituir las entradas. Un bit por celda (4 MiB para 33.554.432 celdas) podría indicar si se leyó aire explícito. En un solapamiento, un bloque válido debe prevalecer; una entrada omitida o una cobertura dudosa debe impedir marcar un sobrante. Un índice de aire explícito por sí solo no prueba que el autor quisiera excavar. La detección debería ser opcional, visual y compartir las 192 lecturas por ciclo. No debe cambiar materiales ni eliminar terreno.

La máscara tendría que girar y reflejarse junto al plano y guardarse con una nueva versión de la guía. En guías antiguas, zonas sin cobertura conocida y copias exportadas con pérdidas se debe asumir procedencia desconocida. Antes de activarla hacen falta pruebas de regiones solapadas y negativas, recarga, aire de cueva y límites de memoria. En 0.9.7-beta.2 se siguen omitiendo los ceros. `Mark::Excess` ya indica cantidades excesivas en posiciones del plano, por ejemplo más velas de las previstas.

### 3. Afinar la lista de materiales

Litematica [separa totales, faltantes, errores y existencias][cantidades] y [convierte una maceta con planta en dos objetos][maceta]. En 0.8.2, `Pending` separa posiciones completas y parciales. `Guide::rows` agrupa los ingredientes y descuenta la losa o maceta ya colocada. Una pieza que solo hay que reorientar cuenta como error y se considera reutilizable.

Al abrir F8, `layer_materials` recorre las marcas de la capa elegida en memoria. El botón de alcance alterna entre ese recuento y el global sin volver a leer el mundo. Desde 0.9.4 las cantidades parciales de nieve, velas, pepinos de mar, pétalos y hojarasca se descuentan por unidad.

## Compatibilidad 0.9.2

Un plano medieval de 28 × 36 × 16 (3.814 bloques, DataVersion 4786) se leía en 0.9.1, pero su tocadiscos vacío quedaba fuera de la lista de colocación; cinco entidades se omitían y dos cofres tenían nombres personalizados no portátiles. Se añadió el tocadiscos vacío. Los cuadros, marcos con objetos simples y vagonetas con contenedor vacío disponen ahora de metadatos tipados (anclaje, orientación, giro, variante, objeto simple o nombre literal). Los anclajes se validan y transforman junto con la posición, y el servidor recibe únicamente esos campos. El formato binario conserva compatibilidad con los checkpoints sin los nuevos tipos. No se copian inventarios de vagonetas, nombres de bloques ni datos complejos. La captura de estos nuevos tipos desde el mundo sigue omitiéndose. Se requiere comprobar la colocación real y la apariencia en Horizon.

## Compatibilidad 0.9.1

El informe medieval de 31 × 25 × 22 (2.652 bloques, formato 7.1, DataVersion 5023) contenía 16 fogatas y 3 vasijas no reconocidas por `default_kind`. Las fogatas vacías y vasijas con cuatro lados de ladrillo son ahora compatibles, junto con sus variantes admitidas. Los campos especiales (p. ej. patrones de cerámica o contenido en cocción) se omiten con aviso. También se reconoce la identidad vanilla `chest` para cofres trampa. No se conserva NBT desconocido ni se reproducen ticks del archivo. Los estados reconocidos por Horizon admiten vista previa aunque su entidad de bloque no esté permitida para colocación creativa; la resolución del servidor sigue siendo estricta.

## Si falla un plano

1. Revisar `Version`, `SubVersion`, `MinecraftDataVersion` y [las regiones del formato v7][regiones]. Comprobar tamaños negativos, paleta e índices que cruzan palabras de 64 bits. FinterLab combina las regiones en una sola cuadrícula.
2. Ante «Datos especiales de bloque incompatibles», comparar el bloque de la paleta con el identificador de `TileEntities` en `default_kind`. Tanto `bee_nest` como `beehive` usan `minecraft:beehive`. Se omiten los vínculos a flores del mundo original y los ocupantes internos. Las abejas libres se leen aparte.
3. Desde 0.9.1 se omiten y contabilizan actualizaciones pendientes de bloques o fluidos, sin reproducirlas. Se mantienen las comprobaciones de posición, identidad y tamaño.

## Verificación rápida

Desde la raíz, con Rust disponible, el [comprobador](ci/plan/main.rs) permite reproducir fallos sin iniciar Horizon. El segundo argumento tras `--` indica la versión de datos de **salida**. Usar un archivo de salida distinto del original.

```sh
cargo test --manifest-path ci/plan/Cargo.toml
cargo run --quiet --manifest-path ci/plan/Cargo.toml -- litematic 5023 < arbol.litematic > prueba.schem
```

## Historial de pruebas y decisiones anteriores a 0.9.7

En 0.8.2 el render empezó a combinar el poste y cuatro piezas laterales según las propiedades del estado orientado. En 0.9.0, render::connected_models generaliza la misma técnica a vallas y muros, incluyendo lados altos y bajos, y conserva un modelo primario por posición. Los detalles solo ocupan el presupuesto sobrante de la vista. La validación de creativo sigue contando una posición por panel. Dentro del juego, probar una L de vidrio normal y teñido, giro en Y, reflejo en X, un bloque equivocado y la desaparición al completar la ventana.

En 0.8.1 el holograma conserva el color del material esperado y usa esquinas rojas para los conflictos. Incluye modelos adicionales de alfombras, losas dobles, escaleras y trampillas, y reduce el panel de materiales a páginas con iconos nativos del inventario. La API de la Nightly fijada no expone una conversión general de los estados portátiles a los índices numéricos requeridos por `block_state_model`; algunas geometrías de estados complejos aún se aproximan.

En la [compilación de 0.9.2](https://github.com/Ignncc/FinterLab/actions/runs/52017050106) pasaron 125 pruebas Rust y 74 del comprobador (además de 51 pruebas aisladas con solapamiento). El SDK aceptó el paquete; SHA-256 `3c30789c38b0d3909b641de88b9aa0b12363f9b78792f14c7efe86318976c395`. El plano medieval de 3.814 bloques conserva exactamente las 16.128 posiciones (342 estados no vacíos), 340 entidades de bloque y las cinco entidades móviles/colgantes. Se verificaron las variantes de los cuadros, el objeto simple y giro del marco, los anclajes relativos y los nombres de ambas vagonetas. Dos nombres personalizados de cofres se omiten. Los diez planos previos volvieron a superar la comprobación en ocho orientaciones. No se subieron archivos privados del usuario al repositorio. La aparición, orientación y permanencia de estas entidades se debe comprobar todavía en Horizon, porque el comprobador simula la colocación.

En la [compilación de 0.9.1](https://github.com/Ignncc/FinterLab/actions/runs/52013146447) pasaron las 124 pruebas de la biblioteca Rust y las 73 del comprobador (más 51 aisladas de escena, con pruebas compartidas). SHA-256 del paquete aceptado por el SDK: `bd9a8455fc557f91f6071de7998083877cb10e9b4a1f7718dafa03ec4c2202d8`. La construcción medieval original fallaba en 0.9.0 con «Datos especiales de bloque incompatibles». Con 0.9.1 pasó la simulación 2.652/2.652, las ocho orientaciones, colocar/deshacer/rehacer y reexportación. Comparamos las 17.050 posiciones del original con Sponge v3 y coincidían exactamente, incluyendo 204 estados no vacíos y el texto de un cartel. No hubo datos omitidos en ese archivo. Los otros nueve planos pasaron las mismas pruebas de regresión. Falta verificar la colocación real de fogatas/vasijas y su aspecto en Horizon. No se compartieron los planos privados en GitHub.

En la [compilación de 0.9.0](https://github.com/Ignncc/FinterLab/actions/runs/52011425744) pasaron las 123 pruebas Rust, las 72 del comprobador de planos y las 51 aisladas de escena, con pruebas compartidas. El SDK aceptó el paquete para `c666da0`; se verificaron los 16 archivos Rust empaquetados y su módulo WebAssembly. SHA-256 de `finterlab-0.9.0.hmod`: `319b9b83724b276edcf76dbd448d302cf35fa416b8baad94b108e4d0951c795a`. El mismo comprobador repitió los seis planos locales y tres planos sintéticos (ventana, 272 combinaciones de paneles y prueba de 80 bloques con vallas y muros). Los nueve pasaron las ocho orientaciones y la reexportación fue idéntica.

**Prueba en Horizon pendiente:** importar el plano de 80 bloques, comparar vallas de roble y ladrillos del Nether, muros rectos sin poste y los giros de las esquinas. Variar la intensidad del holograma, fijarlo en supervivencia con una capa activa, dejar transcurrir un ciclo, salir y volver a entrar. Comprobar que los progresos se recalculan, que el plano no aparece en otro mundo/dimensión y que ocultarlo elimina el punto de recuperación. Los tests sin Horizon no confirman el aspecto final ni la interacción real de la API de renderizado y guardado.

En la [compilación de 0.8.2](https://github.com/Ignncc/FinterLab/actions/runs/52007941944) pasaron las 117 pruebas de la biblioteca Rust y las 69 del comprobador de planos. Hay pruebas compartidas entre ambas baterías. El SDK aceptó el paquete para `c666da0`. El SHA-256 del archivo `finterlab-0.8.2.hmod` es `75a9dbb11b6ce9858ad68eba666ccb54566aacaeb4f4b8896f23fae71d530b93`.

Con el comprobador WASM de esa compilación se ensayaron seis archivos locales sin subirlos al repositorio. La casa de 985 bloques dio el mismo resultado en Sponge y Litematica. Se probaron también otra casa de 444 bloques, la galería de 2.971, el árbol de 7.745 y la granja de 29.276. En los seis casos se completó el progreso simulado y se comprobó colocar, deshacer y rehacer en ocho orientaciones. El árbol omitió un objeto suelto y datos especiales de diez nidos. La prueba no reproduce el renderizado de Horizon.

Prueba manual pendiente con la ventana de 5 × 4 × 4 (48 bloques). En un lugar vacío, la segunda capa tiene seis paneles transparentes y una losa doble de roble. Colocar una losa simple debe bajar de dos a una las losas por usar. La tercera tiene seis paneles morados y un tulipán rojo en maceta. Alternar entre Y y Plano debe cambiar las cantidades sin mover la ventana.

En 0.8.0 se probó el árbol de 47 × 36 × 34 con `Version=7`, `SubVersion=1` y `MinecraftDataVersion=5023`. Se recuperaron 7.745 bloques, 10 nidos y 24 abejas libres. La simulación llegó a 7.745/7.745. Las dos casas dieron 985 y 444 bloques y la granja de hierro, 29.276. El comprobador ensaya ocho orientaciones con reflejos y simula el progreso. La interfaz, el inventario real y el rendimiento requieren pruebas en Horizon.

[Compilación verificada de 0.8.1](https://github.com/Ignncc/FinterLab/actions/runs/51974893835) · [Flujo de compilación](.github/workflows/wasm.yml). Cambiar solo este documento no activa la compilación. Al actualizarlo, indicar la versión comprobada y pasar únicamente las mejoras verificadas al resumen inicial.

[v4]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/schematic/LitematicaSchematic.java#L32-L71
[v7]: https://github.com/maruohon/litematica/blob/dc426db5b2ff93cc56790287d203d03944facf5d/src/main/java/fi/dy/masa/litematica/schematic/LitematicaSchematic.java#L63-L71
[mundo]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/data/DataManager.java#L328-L388
[posicion]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/schematic/placement/SchematicPlacement.java#L680-L730
[estados]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/schematic/verifier/VerifierResultType.java#L64-L98
[chunks]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/schematic/verifier/SchematicVerifier.java#L355-L409
[cercanos]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/schematic/verifier/SchematicVerifier.java#L569-L595
[cantidades]: https://github.com/maruohon/litematica/blob/27efd02b5f691a8999f1ac3854269f9fa202b5ca/src/main/java/litematica/materials/MaterialListUtils.java#L84-L115
[maceta]: https://github.com/maruohon/litematica/blob/dc426db5b2ff93cc56790287d203d03944facf5d/src/main/java/fi/dy/masa/litematica/materials/MaterialCache.java#L120-L141
[regiones]: https://github.com/maruohon/litematica/blob/dc426db5b2ff93cc56790287d203d03944facf5d/src/main/java/fi/dy/masa/litematica/schematic/LitematicaSchematic.java#L1190-L1297
