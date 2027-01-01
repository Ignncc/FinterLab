# FinterLab · continuidad de 0.9.9-beta.4.2

## Horizon Nightly 0632bb9 · 1 de enero de 2027

- [Candidata y guía](docs/0.9.9-beta.4.2.md) en `beta/0.9.9-polish` para Minecraft 26.4.1. Se fijaron el SDK, la herramienta de compilación y la dependencia de Windows de horizon-core. Main y las etiquetas se mantienen sin cambios.
- [Actions 53159313338](https://github.com/Ignncc/FinterLab/actions/runs/53159313338) en `bfa4d2e31dcef258956bc51354902cd38ac3787d` completó build, plan-checker, SDK y ci/check.py. Pasaron 283 pruebas de biblioteca. Se excluyó large_outline_cube_24, que usa el plano externo de Codespaces.
- Artefacto 18410146281, `finterlab-0.9.9-beta.4.2.hmod` de 2.640.497 bytes. SHA-256 `4ce1dadab1767122b8c8067b975d4f55a9466d4ef54d09dabd879348a2596cb5`. Tras descargarlo, se verificaron el ZIP, el SDK declarado, las fuentes y el módulo. Coincide byte a byte con el .hmod de Actions 53158963104.
- El catálogo de 26.4.1 cubre las rutas de los 25 bloques nuevos. De sus 2.115 estados, 2.105 tienen modelo y 10 de muros vacíos usan reserva en F8. Los cuatro estados del tocadiscos tienen modelo. Pendientes la prueba en Horizon y la publicación en Releases.

## Vista previa e importación · 30 de diciembre de 2026

- [Candidata de prueba](docs/0.9.9-beta.4.1.md) en la rama beta/0.9.9-polish con Horizon c666da0. Se mantienen la estable, main y las etiquetas. Sin publicación nueva en Releases.
- [Actions 52862938988](https://github.com/Ignncc/FinterLab/actions/runs/52862938988) en `a0fd7ef3eeb2833f7826ca6bfad6a06cb205d577` completó build y plan-checker. Biblioteca con 282 pruebas correctas, 1 excluida por requerir el archivo externo del cubo, y universal_plan correcto. SDK y ci/check.py correctos. Artefacto 18286244044, finterlab-0.9.9-beta.4.1.hmod de 4643386 bytes con SHA-256 `3b405a598e922ce5d40f76c30aee234e219022da8a7a940fb177845e78fe5607`. Verificados ZIP, módulo WASM y archivos fuente.
- La miniatura de Builds y Proyecto conserva coordenadas contiguas y ordena las escenas al girar. El presupuesto local incluye caras especiales. Si hace falta reducir la resolución, el visor lo indica. La prueba de interfaz usa la geometría de un cofre y conserva la comprobación de una sola escena para el plano mínimo.
- Comprobación independiente de dos archivos privados sin subirlos al repositorio. De 885 a 3.537 posiciones y de 953 a 10.475 en los ocho ángulos. La casa grande ocupa cuatro partes e incluye 1.038 losas, 757 escaleras y 96 estantes. Su aviso original cuenta 23 ranuras especiales, 4 diseños de vasija, 1 librería, 2 soportes vacíos y 1 horno inactivo. Se eliminan las 3 falsas alertas. Las otras 28 se desglosan al pasar el cursor sobre el aviso. Los archivos recuperados de una sesión conservan solo el total.
- tools/verify_catalog.py revisa 35.720 combinaciones de 26.3, incluidas 67 sin caras que ahora tienen una forma de referencia en F8. Pendientes la revisión visual y el rendimiento dentro de Horizon, especialmente transparencias y uniones entre escenas. No se han cambiado la colocación ni el protocolo.

## Hologramas · 30 de diciembre de 2026

- El usuario solicitó la implementación directa de la cobertura de bloques en la rama de beta, incluidos estantes de madera, escaleras y losas. Se conserva el SDK c666da0. [Guía de prueba y límites](docs/0.9.9-beta.4.md).
- [Actions 52829637855](https://github.com/Ignncc/FinterLab/actions/runs/52829637855) para `40ebe6ef6547af5563fdda1a63ee4f5bc2420d97` completó build y plan-checker. Biblioteca con 274 pruebas correctas y 1 ignoradas, universal_plan correcto. WASM, SDK y ci/check.py correctos. El archivo oficial finterlab-0.9.9-beta.4.hmod de 4627453 bytes tiene SHA-256 `1864ae2459ae17f00f7fb454d69b655cefd171f7e779474b61f5f5ff2fb063e1`. Se verificaron ambos ZIP, el módulo y la coincidencia de los archivos Rust con GitHub.
- El índice generado usa 2.540 rutas de modelos con caras y 2.516 formas giradas con bloqueo UV. La auditoría estática de 26.3 identifica 34.346 estados con modelo, 1.307 con representación especial y 67 que requieren reserva geométrica. No traduce ordinales locales a IDs globales.
- Para regenerar el índice de registro, ejecutar `python3 tools/gen_catalog.py /ruta/a/26.3-summary` desde la raíz. Para revisar las combinaciones de propiedades, ejecutar `python3 tools/verify_catalog.py /ruta/a/26.3-summary` sobre los mismos metadatos de misode/mcmeta. No empaquetar los archivos del juego.
- Pendientes de validación dentro del cliente la apariencia, los tiempos de carga y el rendimiento al recargar recursos. No se cambió main, Latest ni las etiquetas. La beta se distribuye como candidata para pruebas.

## Interface Polish · 30 de diciembre de 2026

- Usuario confirma funcionamiento global de beta.2.1 en Horizon, solicita recuadros oscuros y autoriza iniciar beta.3. Base remota comprobada: `afacb6aaf33667e2ba11f6262c4b0f2c8aae75b3`. No se informa un desglose individual de las cinco pruebas anteriores.
- Recuadros pasivos en los grupos visibles de Controles y en las acciones contextuales de Construcción, Proyecto, Guía y capas y Smart Outline. Conservados registro de atajos, coordenadas de clic, escala, renderizado, HUD, materiales y SDK `c666da0`.
- Candidata `3f766adc41290fe15b52752d8d6b855932b2c8e7`. [Actions 52813416427](https://github.com/Ignncc/FinterLab/actions/runs/52813416427) correcta: cuatro pruebas dirigidas de interfaz, `universal_plan` (1), compilación WASM, Horizon SDK y `ci/check.py` sin fallos. Artefacto `18266177875` descargado; ZIP con SHA-256 `f469a11dbc1cc9aaf24c0f71b8bc435aa46288946de9a83ab2693806e8bdb8c9`. El .hmod de 4.587.293 bytes coincide con el registro de Actions: SHA-256 `80698b2536e7589ac906769db3e75e8d7748d3865f58951dbc664d6756a52776`. Plano universal de 514 bytes intacto: SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`.
- Prerelease de GitHub pendiente: el conector disponible no crea Releases y la sesión web no está autenticada. No se ha creado etiqueta ni cambiado Latest. La prueba en Horizon sigue pendiente.
- [Guía de pruebas](docs/0.9.9-beta.3.md). Beta.4 (compatibilidad visual de bloques) queda planificada, sin implementar; mantener `main` y `v0.9.8` Latest intactos.

## Interface Overhaul & Outline Fixes · 30 de diciembre de 2026

- [Prerelease `v0.9.9-beta.2.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.2.1) publicada en `4f49a0eef46adf617697b5e65f2d958704e8ceaa`. [Actions 52665896883](https://github.com/Ignncc/FinterLab/actions/runs/52665896883) correcta en una ejecución: `build` (267 pruebas, una omitida por el cubo externo, WASM de 18.180.942 bytes, SDK y `ci/check.py`) y `plan-checker` (94, incluida `universal_plan`).
- Verificadas la etiqueta, las notas, los 30 archivos Rust, el README, el SHA-512 del WASM y las dos descargas públicas byte a byte. [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.2.1/finterlab-0.9.9-beta.2.1.hmod) de 4.585.082 bytes, SHA-256 `52bfb7b645b7489f09afde1a220aa1a0fbe1a3a18039e8b607a6ec98fd47bfc6`, coincidente con Actions. [Plano](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.2.1/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`.
- Pasaron tres pruebas auxiliares con datos en memoria: TSV, HUD y ayudas tras desplazar la lista. En el macizo de 300.000 bloques, Outline pasó de 920 a 132 líneas exteriores y de 932 a cero interiores. En la prueba de habitación hueca se conservaron 60 líneas interiores. La preparación de modelos sintéticos del macizo tardó más en el entorno compartido. Son mediciones de CPU nativa; el rendimiento en Horizon está pendiente.
- El usuario descartó Classic Vanilla y señaló cambios de tamaño, ayudas alejadas del cursor y geometría indebida al entrar en el holograma. Autorización limitada a beta.2.1. Se mantiene `main` en `bee823e`, con `v0.9.8` estable y Latest.
- Base `v0.9.9-beta.2` (`0dad4fe`), rama sincronizada inicialmente en `57f0400`. Secuencia: `bc215c5` banco comparativo, `2e58403` visibilidad, `cb2f33f` filtros y vistas, `aa41b05` controles, `e8a7cec` HUD, `621a643` interfaz y `4f49a0e` candidata.
- [Guía de interfaz, inventario de acciones y pruebas](docs/0.9.9-beta.2.1.md) · [Matriz y resultados](docs/validacion-0.9.9-beta.2.1.md) · [Diagnóstico del contorno](docs/rendering.md). Codespaces: `cargo check --locked --tests`, 268 pruebas de biblioteca con el cubo externo, 61 aisladas y 94 del verificador. Pasaron `tools/verify_plans.py` y las ocho poses y reexportación de cada uno de los tres planos históricos. Estas comprobaciones excepcionales responden a la petición de beta.2.1.
- En esta entrega faltaba la validación manual; el usuario confirmó posteriormente que funciona bien, sin desglose individual, y autorizó beta.3 (ver sección anterior).

## Vanilla UI & Rendering Fixes · 30 de diciembre de 2026

- Base de `beta/0.9.9-polish`: `d9c6e27`, solo documentación después de `v0.9.9-beta.1`. Autorizadas beta.2 y regresión completa. `main` en `bee823e`, Latest `v0.9.8`. Mantener la Nightly, API y permisos. Esperar resultados y autorización antes de otra versión.
- [Prerelease `v0.9.9-beta.2`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.2) en `0dad4fe3602063ce02cca419bfa952313c87e401`. [Actions 52657154793](https://github.com/Ignncc/FinterLab/actions/runs/52657154793) correcta en una ejecución: `build` (260 pruebas de biblioteca, una ignorada por el cubo externo, WASM de 18.134.345 bytes, SDK `c666da0` y `ci/check.py`) y `plan-checker` (94, incluida `universal_plan`). Los avisos de portabilidad de `cp -n` no afectaron a la verificación de los idiomas.
- [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.2/finterlab-0.9.9-beta.2.hmod) de 4.555.845 bytes, SHA-256 `66d810b30ce49af05fe214009452b76b90c7d5490d7010239356aa80e2c7352e`, cotejado con Actions y Releases. [Plano](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.2/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`. Verificados etiqueta, notas, 29 fuentes Rust, README, SHA-512 del módulo y llamadas `widget_button`, `gui_nine_slice` e `item_stack`. Las dos descargas públicas coinciden byte a byte con los adjuntos originales.
- `bb9e94e` banco de Outline; `4dfcaed` transformaciones y validación previa en `clipboard`, `bridge`, `lang`, HUD y F8; `7699149` máscaras y cachés en `sections`, `outline` y `render`; `ad8ed72` panel, preferencias y deslizadores; `2ea4e02` ayudas; `ee54f86` conflictos y lectura única de pulsaciones; `3e4ed48` iconos, validación temprana, historial simulado y control del paquete; `f8dbc5c` entidades y temporización de ayudas.
- `shortcuts::Bindings` compara los registros de `all_keybinds()` por propietario, contexto, tecla y modificadores. En `c666da0`, `client_input_reads.rs` enumera combinaciones de depuración sin indicar la tecla F3 adicional. Se separan esas combinaciones y la O predeterminada de `key.friends`, sin acción encontrada en el juego local en `play_keys.rs`. Se respetan las reasignaciones y las teclas de otros mods. La R física del usuario requiere contrastar sus opciones. `input_key` solo procesa `Press`. Recuperación del menú con `/flab`.
- En Codespaces, `cargo check --locked --tests` y `FINTERLAB_PLANS="$PWD/dist" cargo test --locked --manifest-path finterlab/Cargo.toml -- --include-ignored`: 261 de biblioteca. Proyecto temporal Cargo con dependencias y módulos de `ci/plan/main.rs`, sin su prueba de integración: 61 con `--skip format:: --skip resume_data::`, 65 incluyendo persistencia. Verificador completo: 94, con solapamiento. `tools/verify_plans.py` correcto. Los tres archivos históricos pasaron `check-plan schem 5023`, ocho poses y comparación de los bytes descomprimidos. El verificador usa índices de paleta y simula el mundo. Las pruebas de anillos e historial inclinado usan estados canónicos de ejemplo.
- [Comparación de CPU, alcance y límites](docs/rendering.md). [Guía de prueba de beta.2](docs/0.9.9-beta.2.md). Quedan pendientes la evaluación visual y los eventos físicos, la persistencia real y la confirmación de transformaciones y escrituras en Horizon.

## Interface & Experience · 29 de diciembre de 2026

- Base `bee823e` limpia y sincronizada con `origin/main` y `origin/beta/0.9.9-polish`. Autorizada la beta.1 y la regresión completa, incluidos los tres planos grandes o históricos. [Prerelease `v0.9.9-beta.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.1) en `3d1ac8837f443a05c669cdaeaeea37fb0aeeddb1`. `main` permanece en `bee823e`; estable y Latest `v0.9.8` en `4db4dd2`.
- [Actions 52613319580](https://github.com/Ignncc/FinterLab/actions/runs/52613319580) correcta para ese SHA: `build` (248 pruebas, una ignorada que requiere el cubo externo, WASM de 18.107.809 bytes, SDK `c666da0`, `ci/check.py`) y `plan-checker` (94, incluida `universal_plan`). Sin cambios de API, permisos o dependencias. Las advertencias de `cp -n` son de portabilidad; la verificación comprobó todos los idiomas del paquete.
- [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.1/finterlab-0.9.9-beta.1.hmod) de 4.536.336 bytes, SHA-256 `894bd5c768081bc9755c0ee5d2fbf9f92c4a91dc390f7731cddbb3bf7af4d960`, cotejado con Actions y GitHub Releases. [Plano](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.1/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`. Etiqueta, notas, 29 fuentes Rust, README y SHA-512 del módulo verificados. Ambas descargas públicas coinciden byte a byte.
- Se reprodujo en la base una expectativa obsoleta en `special_blocks_facing_and_live_connections`: beta.5 clasifica las uniones incorrectas como `Reconnect`. `f46a683` verifica ese estado y que sea un conflicto sin cambiar la lógica. La interfaz usa `Page`, las preferencias registradas y `set_keybind`. Se conserva el camino de Enter por `request` y `start_guide`. Los modelos de las miniaturas se preparan por selección. El orden por bloques lee un archivo por ciclo; el coste de decodificar un archivo individual sigue dependiendo de su volumen.
- Codespaces: `cargo check --locked --tests` y `FINTERLAB_PLANS="$PWD/dist" cargo test --locked --manifest-path finterlab/Cargo.toml -- --include-ignored` correctos (249). El antiguo script aislado `rustc` ahora requiere `format` por Smart Materials: se enlazó también el importador mediante un proyecto temporal Cargo con dependencias de `ci/plan` (61 pruebas excluyendo `format::`). Verificador completo: 94 pruebas, con solapamiento. `tools/verify_plans.py` correcto con entradas dañadas, regiones y 300.000 bloques. El verificador procesó los tres `.schem` existentes de 23, 13.824 y 300.000 bloques, ocho poses y reexportación idéntica al descomprimir.
- [Cinco pruebas en Horizon pendientes](docs/0.9.9-beta.1.md). Validar la apariencia, el coste de indexar archivos grandes, las combinaciones físicas, el arrastre, la persistencia real y la interacción con el servidor. No se midieron FPS. Esperar resultados y autorización para avanzar.

## Sincronización de ramas · 29 de diciembre de 2026

- `main` (`c88d6e6`, versión 0.9.2) y `beta/0.9.8-smart-building` (`99c692b`) divergieron desde `5081f76`. El único commit exclusivo de `main` orientaba las nuevas sesiones en `AGENTS.md`. Se conservan ambos historiales y las referencias a 0.9.7, con instrucciones actualizadas para la estable.
- Referencia funcional: `v0.9.8` (`4db4dd2`). El único commit posterior de la rama histórica registra la publicación en `AGENTS.md` y `DEVELOPMENT_STATUS.md`. La integración solo difiere de la etiqueta en esos dos documentos. Verificar con `git diff --exit-code v0.9.8 main -- . ':(exclude)AGENTS.md' ':(exclude)DEVELOPMENT_STATUS.md'`. Se reutiliza la validación de la estable.
- `beta/0.9.9-polish` parte de `main` sincronizada, con la versión 0.9.8 intacta. Esperar autorización para comenzar Interface & Experience.

## 0.9.8 estable · Smart Building Update · 29 de diciembre de 2026

- [Release estable y Latest `v0.9.8`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8) en `4db4dd232a8b9aa1fbe204ed02f18b4aa14c3c4c`. [Actions 52557124944](https://github.com/Ignncc/FinterLab/actions/runs/52557124944) correcta para ese SHA: `build` (14 pruebas, WASM de 18.102.685 bytes, comprobación del SDK y `ci/check.py`) y `plan-checker` (`universal_plan`). Etiqueta y notas verificadas. La rama `main` y las etiquetas anteriores se conservan.
- [finterlab-0.9.8.hmod](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8/finterlab-0.9.8.hmod) de 4.508.588 bytes, SHA-256 `d246999f8b61bf431fcaade8c942f4840bb3056422deceb0a8d3a2963f31a8fb` cotejado con Actions y GitHub Releases. [FinterLab-Test.schem](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`. Las dos descargas y los tutoriales públicos coinciden byte a byte con los originales.
- Se verificaron el SHA-512 del módulo, ambos manifiestos y README. Frente al `.hmod` de beta.5.1 coinciden los 27 fuentes Rust, los recursos y `uses.json`. El `Cargo.lock` del paquete difiere del del repositorio en ambas versiones. La comparación paquete con paquete y repositorio con repositorio confirma que solo cambia la versión de `mod-finterlab` en ambos archivos de dependencias.
- El usuario confirmó que `v0.9.8-beta.5.1` funciona correctamente en Minecraft y autorizó publicar **0.9.8 estable**. Confirmación global, sin desglose por caso. Las pruebas manuales corresponden a la beta validada. Placement Restriction queda descartado. No se inicia 0.9.9.
- Rama `beta/0.9.8-smart-building` sincronizada en `190d231`. Solo cambiaron dos documentos desde `c3dae4d`, la beta validada. Para la estable se actualizan versión, ambos README, notas, documentación de usuario y hoja de ruta. Se conservan las fuentes, recursos, dependencias, SDK `c666da0`, API 0.2, configuración, permisos, workflow y plano universal.
- Codespaces: `cargo check --locked --tests`, 34 pruebas dirigidas de Smart Building y colocación creativa y `universal_plan` correctas. El filtro de Actions mantiene las 14 pruebas de la última beta, incluidas en las 34. Sin nuevas simulaciones grandes ni benchmarks.
- [Notas de 0.9.8](docs/0.9.8.md) · [Tutorial en español](docs/tutorial-es.md) · [English tutorial](docs/tutorial-en.md).

## Structure Placement Fix · 29 de diciembre de 2026

- [Prerelease y etiqueta `v0.9.8-beta.5.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.5.1) en `c3dae4d5c192a42726fac22f42801655db85e1db`. [Actions 52553232061](https://github.com/Ignncc/FinterLab/actions/runs/52553232061) correcta en ese SHA: `build` (14 pruebas, WASM de 18.102.694 bytes, SDK `c666da0` y `ci/check.py`) y `plan-checker` (`universal_plan`).
- [Paquete oficial](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.5.1/finterlab-0.9.8-beta.5.1.hmod) de 4.508.947 bytes, SHA-256 `76a981dc5e74658bc9216e397ccee532b012c80f22288eab38201e22d889a469` cotejado con Actions. [Plano](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.5.1/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`. Verificados los 27 fuentes Rust, README, manifiesto, SHA-512 del módulo, etiqueta y notas. Ambas descargas públicas coinciden byte a byte con los originales.
- Base `2b5547b` sincronizada con `beta/0.9.8-smart-building`, código de beta.5. El usuario comunica fallos de colocación en creativo, mensajes repetidos, `minecraft:chiseled_bookshelf`, bloques morados y `Partial preview`. Sin el vídeo ni el plano original disponibles, queda pendiente reproducir la escena y confirmar el origen de la repetición.
- Se reprodujeron dos fallos en la base: la estantería faltaba en `default_kind` y en el registro de modelos. `clipboard::resolve` propagaba el error de una entrada a toda la operación. El aviso de envío se emitía al iniciar cada transferencia fragmentada. Teclado y F8 comparten `request`. [Resolución por estado, rechazos verificados, límites y modelos](docs/rendering.md#colocación-en-creativo-en-beta51).
- `cargo check --locked --tests`, 14 pruebas dirigidas y `universal_plan` correctas en Codespaces. El plano de 16 bloques queda intacto. Una exclusión de paleta, un rechazo simulado y un bloque idéntico dejan 13 cambios; una edición posterior reduce Undo y Redo a 12. También se corrigió el denominador de la revisión del historial. [Prueba en Minecraft](docs/0.9.8-beta.5.1.md): el usuario confirmó el funcionamiento de esta versión sin desglose y autorizó la estable 0.9.8.

## Stability & Optimization · 29 de diciembre de 2026

- [Prerelease y etiqueta `v0.9.8-beta.5`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.5) en `3f0b872e42c6166397d47f5d73eebf2c37738b42`. [Actions 52546677330](https://github.com/Ignncc/FinterLab/actions/runs/52546677330) correcta para ese SHA: `build` (16 pruebas dirigidas, WASM de 18.096.077 bytes, SDK `c666da0` y `ci/check.py`) y `plan-checker` (`universal_plan`).
- [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.5/finterlab-0.9.8-beta.5.hmod) de 4.502.182 bytes, SHA-256 `3ae619bb96239333003b7d804b532f02c46b8259e02dbcb5caaee3be72910c6a` cotejado con Actions. [Plano universal](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.5/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`. Verificados etiqueta, notas, 27 fuentes Rust, README, manifiesto y SHA-512 del módulo. Las dos descargas públicas coinciden byte a byte con los originales.
- Base sincronizada `87857d7` en `beta/0.9.8-smart-building`, código de `v0.9.8-beta.4.1`. El usuario confirma Smart Placement, Smart Inventory, Automatic Block Orientation, Smart Outline, Smart Materials y la corrección de contornos en Minecraft. Beta.5 es la última beta prevista. Se descarta la restricción independiente de colocación.
- Reproducido sobre la base: 25 lecturas en un recorrido de 16 celdas con ocho prioridades y selección; pérdida de la verificación al apagar Smart tras el intercambio; una unidad de más por losa doble en vez de simple o por unión de cofre incorrecta. Las pruebas dirigidas comprueban ahora 16 lecturas, verificación sin uso y corrección sin pedir material adicional. [Integración y límites del SDK](wiki.md#integración-en-098) · [Reutilización de lotes](docs/rendering.md).
- Codespaces: `cargo check --locked`, 16 pruebas dirigidas y `universal_plan` correctas. Único plano existente de 16 bloques, sin simulaciones grandes ni mediciones. [Cinco comprobaciones en Minecraft](docs/0.9.8-beta.5.md) pendientes. Detenerse tras la prerelease: ni estable ni desarrollo de 0.9.9 sin autorización.

## Outline Rendering Fix · 29 de diciembre de 2026

- [Prerelease `v0.9.8-beta.4.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.4.1) en `dcf3df8e73af8806d3c7f78921f47999d51cc441`. [Actions 52428571678](https://github.com/Ignncc/FinterLab/actions/runs/52428571678) correcta para ese SHA: `build` (4 pruebas dirigidas, WASM de 18.093.863 bytes, SDK `c666da0`, `ci/check.py`) y `plan-checker` (`universal_plan`). [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.4.1/finterlab-0.9.8-beta.4.1.hmod) de 4.498.551 bytes, SHA-256 `2c5b1a3c33477d21504a8755b73ecd7d823ea65c53e7f7b497272366e5c95742` cotejado con Actions. SHA-512 del WASM, notas y etiqueta verificados. Ambas descargas públicas coinciden byte a byte con el artefacto oficial y el plano universal de 514 bytes.
- Base sincronizada `32a58e5`, código de `v0.9.8-beta.4` (`873a30e`). El usuario confirma 5/5 pruebas de Smart Materials y comunica contornos incompletos con `Partial preview` a 0/3.537. No se dispone de esa estructura ni de la captura en el entorno de pruebas.
- [Diagnóstico y solución](docs/rendering.md#smart-outline-en-beta41): el tope compartido de 4.096 líneas detenía el recorrido aunque quedasen instancias de modelos. Se reproducía en beta.4 con tres celdas del plano universal y 20 líneas: dos aceptadas, una recortada. Ahora caben las tres. Tramos continuos por sección y entre secciones, reserva de controles, caras libres para el excedente y reparto estable por zonas. Sin cambios en Smart Materials ni en las reglas de construcción.
- Codespaces: cuatro pruebas específicas y `universal_plan` correctas. Una única comprobación adicional autorizada con `dist/FinterLab-cubo-24.schem` ya existente, excluida de CI: 13.824 celdas, 1.875 tramos completos distintos en los tres ejes en lugar de 45.000 aristas unitarias, sin recorte. Sin benchmarks. [Cuatro preguntas en Minecraft](docs/0.9.8-beta.4.1.md) pendientes. Esperar autorización antes de beta.5 o estable.

## Smart Materials Update · 29 de diciembre de 2026

- El usuario confirma la validación manual de beta.3.2 sin desglose y autoriza beta.4 sobre `74864d6`. [Prerelease y etiqueta `v0.9.8-beta.4`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.4) en `873a30ed3250bf87655227cb424f8c3e90e4972f` de `beta/0.9.8-smart-building`.
- [Actions 52421226116](https://github.com/Ignncc/FinterLab/actions/runs/52421226116) correcta para ese SHA: `build` (5 pruebas específicas, WASM de 18.053.272 bytes, SDK `c666da0`, `ci/check.py`) y `plan-checker` (`universal_plan`). [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.4/finterlab-0.9.8-beta.4.hmod) de 4.479.642 bytes, SHA-256 `855c314afeef91bbd0fccf568bcc999b39f45a28a45eb7ce2ca72c71a69bbbb6` cotejado con Actions. [Plano universal](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.4/FinterLab-Test.schem) de 514 bytes sin cambios. Notas verificadas. Ambas descargas públicas coinciden byte a byte con los originales.
- [Smart Materials](wiki.md#smart-materials): la guía mantiene contadores por objeto y una capa a demanda; la lista compara existencias de barra y mochila con la necesidad restante. Se aplaza la consulta durante Smart Inventory. Los iconos nativos y sus alternativas se reutilizan; nombres y límites provienen del cliente. El SDK WASM excluye el portapapeles, por lo que F8 exporta un TSV filtrado.
- Codespaces: `cargo check --locked --tests`, cinco pruebas `smart_materials_` y `universal_plan` correctas. Único archivo: el plano existente de 16 bloques. El usuario confirma las [cinco pruebas de Smart Materials](docs/0.9.8-beta.4.md).

## Special Blocks Fix · 29 de diciembre de 2026

- [Prerelease `v0.9.8-beta.3.2`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.3.2) en `5f683f1989de5e7d9606c3587a42b821262ea78d`. [Actions 52417941996](https://github.com/Ignncc/FinterLab/actions/runs/52417941996) correcta para ese commit: `build` (4 pruebas específicas, WASM, SDK `c666da0`, `ci/check.py`) y `plan-checker` (`universal_plan`). [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.3.2/finterlab-0.9.8-beta.3.2.hmod) de 4.443.803 bytes, SHA-256 `c6d3dbdf023264b97f980c39f2416171814ca201c5da0b293800a95a8866c306` cotejado con Actions. WASM de 17.957.708 bytes, SHA-512 y modelo incluidos verificados. Etiqueta y notas comprobadas. Ambas descargas públicas coinciden byte a byte con el artefacto y el plano original.
- El usuario confirma Smart Outline en beta.3.1 e informa de problemas con el cofre y el atril. Actualización autorizada desde `248f185`. El cofre estaba excluido expresamente y el atril caía en la regla manual por `facing`. En permisiva eso dejaba el clic al juego sin selección de material. No había modelos independientes registrados para ambos y F8 carecía de geometría para la entidad del cofre.
- El atril usa el modelo del paquete; el cofre, una representación cerrada con las mismas caras en F8 y holograma. Solo se propone `facing`. Comprobar ambos laterales del cofre individual antes de intercambiar, al confirmar y en la Part del servidor. Ante posible unión inicial se conserva la elección permisiva/estricta; ante cambios posteriores, cancelar. Las lecturas laterales cuentan en el presupuesto de la guía.
- Codespaces: cuatro pruebas específicas y `universal_plan` correctas, únicamente con el plano existente de 16 bloques. [Prueba manual pendiente](docs/0.9.8-beta.3.2.md): aspecto y orientación en el juego, conexiones, intercambio y consumo reales. Esperar autorización antes de beta.4.

## Smart Outline Improvements · 28 de diciembre de 2026

- [Prerelease y etiqueta `v0.9.8-beta.3.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.3.1) en `2019b56bd56f49ebffd7ea70ce8b271405cdfdf3`. [Actions 52411345020](https://github.com/Ignncc/FinterLab/actions/runs/52411345020) correcta para ese commit: 2 pruebas dirigidas y `universal_plan`, SDK `c666da0` y `ci/check.py`. WASM de 17.936.431 bytes y [paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.3.1/finterlab-0.9.8-beta.3.1.hmod) de 4.428.875 bytes, SHA-256 `a7567ea1a2d6168731f07c0426bbd8b32204ff655ae51dbd21c7ccbc3b92a207` cotejado con Actions. Notas y etiqueta comprobadas. Ambas descargas públicas coinciden byte a byte con el artefacto y el plano de beta.3.
- Actualización menor autorizada desde `c4d3d87`. Combinado inicial en supervivencia y Holograma en creativo. Registro de Horizon y restauración comparten valores iniciales; las claves y los índices guardados de beta.3 se conservan.
- Codespaces: dos pruebas dirigidas correctas. El plano universal existente pasa de 16 pendientes a 0, se simula romper la piedra (1 modelo y 12 aristas) y se corrige de nuevo (0). Se comprueban los lotes preparados en CPU. [Validación de texturas en Minecraft pendiente](docs/0.9.8-beta.3.1.md). Sin benchmarks. Detenerse antes de beta.4.

## Smart Outline Update · 28 de diciembre de 2026

- [Prerelease `v0.9.8-beta.3`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.3) y etiqueta en `a4a5742faec1dedf29eebd89ab0b69e065f5e7b5`. [Actions 52406680154](https://github.com/Ignncc/FinterLab/actions/runs/52406680154) correcta para ese SHA: `build`, `plan-checker`, SDK `c666da0` y `ci/check.py`. Pasaron 14 pruebas específicas de biblioteca y una del plano tanto en Codespaces como en Actions. Sin simulaciones grandes ni mediciones de rendimiento.
- [Paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.3/finterlab-0.9.8-beta.3.hmod) de 4.427.304 bytes, WASM de 17.936.403 bytes. SHA-256 `9e12bb6c17a778fff830e8c159343be6fcd9be3984950d771c37cd5e884cac34` cotejado con Actions. [Plano universal](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.3/FinterLab-Test.schem) de 514 bytes, SHA-256 `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d`. Se verificaron los 24 fuentes Rust, README, API, manifiesto y módulo, las notas, la etiqueta y ambas descargas públicas byte a byte.
- Desarrollo autorizado sobre `5a6afdb` de `beta/0.9.8-smart-building`. No se han recibido resultados en Minecraft de beta.2.1. El enlace local del SDK apuntaba a `0342a42`; se ha vuelto a enlazar al árbol ya disponible de `c666da0` antes de compilar.
- `3b8586b` fija el plano universal Sponge v3 de 16 bloques y reduce Actions a las pruebas del cambio, `universal_plan` y controles obligatorios del paquete. Metodología en [AGENTS.md](AGENTS.md).
- [Diseño y contratos](wiki.md#smart-outline): plantillas de aristas con colisión del estado esperado, visibilidad por bits, lote compartido y sesgo de profundidad. Se reutilizan el verificador, su presupuesto y la ruta de cambio de capa. [Cinco preguntas y límites](docs/0.9.8-beta.3.md). Pendiente la prueba en juego. No iniciar beta.4 ni publicar una estable sin autorización.

## Automatic Block Orientation · 28 de diciembre de 2026

- Base `1047b40`. Informe manual de beta.2: la restricción por cara o mirada impide usos deseados. No se recibieron cifras del cuestionario. Se pausa Smart Outline.
- Integración `c42deed`. [Prerelease y etiqueta `v0.9.8-beta.2.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.2.1) en `245cbe09d611e0e3a1d57f0caff32af51e5e1dbd`. [Descarga directa del paquete](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.2.1/finterlab-0.9.8-beta.2.1.hmod).
- [Actions 52367555304](https://github.com/Ignncc/FinterLab/actions/runs/52367555304): `build` y `plan-checker` correctos para ese SHA. Pasaron 211 pruebas de biblioteca, 58 de escena y 89 del verificador (con solapamiento), SDK y `ci/check.py`. WASM de 17.886.999 bytes, `.hmod` de 4.399.737 bytes. SHA-256 `dfeb98ed1645a5abb09ee47627319be6d96bb6a2b14e151a123d91757434ae1b` cotejado con el registro. Verificados 23 archivos Rust, manifiestos, módulo, README, etiqueta, notas y las cinco descargas públicas byte a byte.
- La [investigación del SDK](wiki.md#orientación-automática-de-beta21) permite proponer propiedades del propio bloque durante el uso del jugador con `BlockPart`. Petición confirmada, cara original, comprobación de la vista previa y política permisiva inicial o estricta. No hay escritura directa en supervivencia.
- Codespaces: `cargo check --locked`, 211 pruebas de biblioteca, 89 del verificador y `tools/verify_plans.py` correctos. Los cuatro planos públicos (16, 23, 13.824 y 300.000 bloques) superaron ocho poses y la reimportación Sponge sin diferencias al descomprimir. SHA-256 iguales a los de beta.2.
- Falta validar el circuito cliente-servidor en Minecraft, con especial atención a consumo, rechazos, reconexión y compatibilidad con otras Parts. La solicitud de orientación requiere una confirmación adicional y `entity_place` activa una vista previa del motor para las colocaciones de jugador. [Diez pruebas](docs/0.9.8-beta.2.1.md) antes de avanzar.

## Block Orientation Update · 28 de diciembre de 2026

- Rama `beta/0.9.8-smart-building`. Base `97125d1`, resultados de beta.1.1
  en `9653e36`, integración `fc998cd`, [prerelease pública](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.2)
  y etiqueta `v0.9.8-beta.2` en `d8a33cd3016c21fe68595a643cbf29d0190fda3a`.
  [Descarga directa](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.2/finterlab-0.9.8-beta.2.hmod).
  Se conserva `v0.9.8-beta.1.1` en `0a9b93f`.
- [Actions 52349595231](https://github.com/Ignncc/FinterLab/actions/runs/52349595231):
  `build`, `plan-checker`, SDK y `ci/check.py` correctos. 205 pruebas de
  biblioteca, 58 de escena y 89 del verificador sin fallos (hay casos
  compartidos). WASM de 17.862.488 bytes. Paquete de 4.380.659 bytes,
  SHA-256 `26420fb8167f6cbdcd0d05675c422fc6b370df301e91b05c1626622c6afc8d84`.
  Comprobados 22 archivos Rust, README, permisos, API y hash del módulo.
  Las notas coinciden con el cuestionario y las cinco descargas públicas
  coinciden byte a byte con el artefacto de Actions y los cuatro planos.
- Codespaces: `cargo check --locked`, 205 pruebas de biblioteca con los
  planos reales y [45 pruebas específicas](wiki.md#reposición-y-verificación-de-beta11).
  Simulación de 23, 13.824 y 300.000 bloques: 24, 191 y 191 lecturas de guía
  más una reservada por pulsación. El nuevo ejercicio `FinterLab-orientacion.schem`
  pasó ocho poses y reimportación (16 bloques, 13 × 2 × 7). Banco de CPU
  nativa de Actions en creativo: 300.000 bloques, 293 tandas, mediana
  108,822 µs, p95 118,677 µs y cero reconstrucciones con caché preparada.
  Falta medir FPS, RAM y VRAM dentro del juego.
- [Contratos y límites de orientación](wiki.md#orientación-de-beta2):
  `orientation.rs` evalúa la cara alcanzada, el centro que envía Horizon
  y la dirección local. Se cancela el uso si la orientación deja de ser
  compatible durante una reposición. No se puede garantizar que el servidor
  vea la misma mirada. El progreso depende de la relectura. Atajos, protocolo
  de inventario, motor de renderizado, gizmo y anillos sin cambios.
- **Detener aquí.** Esperar los [16 apartados de beta.2](docs/0.9.8-beta.2.md)
  antes de empezar beta.3. Las pruebas de faltantes, consumo exacto, rechazos
  y reconexión siguen pendientes en Minecraft (puntos 12 a 15).
  [Reanudar](#reanudar) · [Publicar](#publicar-una-beta) · [Roadmap](ROADMAP.md).

## Smart Placement Fix & Inventory · 28 de diciembre de 2026

- Rama `beta/0.9.8-smart-building`. Base `5286793`, integración `4566120`,
  [prerelease pública](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.1.1)
  en `0a9b93f985b91cf8b24b774aa1118428fe7f7755`. [Descarga directa](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.1.1/finterlab-0.9.8-beta.1.1.hmod).
  Se conserva `v0.9.8-beta.1` en `2bcf018`.
- [Actions 52216559434](https://github.com/Ignncc/FinterLab/actions/runs/52216559434):
  `build` y `plan-checker` correctos, SDK y `ci/check.py` aprobados. Pasaron
  193 pruebas de biblioteca, 58 de escena y 89 del verificador (con casos
  compartidos). WASM 17.845.518 bytes, `.hmod` 4.365.320 bytes. SHA-256
  `6a8152d4de714a6009eddfb561fd9fdb5b9362a4ac8543014b506a936086610b`.
  Verificados los 21 fuentes Rust, llamadas de intercambio y lecturas del
  menú, README, permisos y notas. Los cuatro adjuntos descargados sin
  autenticación coinciden byte a byte con Actions y los planos probados.
- Codespaces: `cargo check --locked` y 45 pruebas específicas correctas
  ([comando y fuentes del SDK](wiki.md#colocación-asistida)). Simulación
  con los `.schem` de 23, 13.824 y 300.000 bloques: 24, 191 y 191 lecturas
  más una reservada. Ocho destinos simultáneos en volumen sintético de
  300.000 sin superar 192 consultas. Banco CPU de creativo de Actions:
  293 tandas, mediana 108,423 µs, p95 121,854 µs y cero reconstrucciones
  con caché preparada. No se midieron FPS ni memoria del juego.
- J evita la asignación predeterminada K de los shaders de Horizon Extras.
  Las preferencias guardadas se respetan. El botón directo en F8 y el de
  Ajustes Smart comparten estado con el atajo. Se simuló la activación con
  conflicto; no se ha reproducido el caso en un cliente real.
- La reposición se limita a un clic SWAP entre mochila y barra. Ranura
  inicial 9; 0 conserva el modo manual. Servidor de solo lectura para esta
  función, con dos verificaciones por intercambio. Si el resultado queda
  incierto, se bloquea la asistencia hasta volver al mundo. El intercambio
  puede haberse aplicado aunque se cancele la colocación.
- **Informe manual del usuario para beta.1.1:** 20 pruebas, 15 correctas,
  0 fallidas, 4 sin probar, 1 omitida. Éxito: 15/15 (100 % de las realizadas).
  Se conserva el recuento comunicado, sin repartirlo entre los 14 apartados
  del [cuestionario](docs/0.9.8-beta.1.1.md). El aviso sobre J fue un error
  del tester: con holograma colocado funcionan J y F8. También se verificaron
  selección desde la mochila, intercambio con las 36 ranuras ocupadas,
  conservación de la pila desplazada, protección de herramientas, reposición,
  colocaciones consecutivas y modo Manual. Sin tirones ni parpadeos observados;
  no se midieron FPS. Pendientes: faltantes, consumo exacto, rechazos y
  conservación del inventario y preferencias al reconectar. El usuario
  autorizó continuar con beta.2. La prueba omitida no está identificada.
  [Reanudar](#reanudar) · [Publicar](#publicar-una-beta) · [Roadmap](ROADMAP.md).

## Smart Placement · 0.9.8-beta.1 · 28 de diciembre de 2026

- **[Prerelease pública](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.1)**
  · [Descarga directa](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8-beta.1/finterlab-0.9.8-beta.1.hmod).
  Etiqueta `v0.9.8-beta.1` en `2bcf0183429e544d9ab688b09948a8c1505eaef3`.
  [Actions 52210988143](https://github.com/Ignncc/FinterLab/actions/runs/52210988143):
  `build` y `plan-checker` correctos. Pasaron 185 pruebas de biblioteca, 58
  de escena y 89 del verificador (con casos compartidos), el SDK y `ci/check.py`.
  Banco CPU nativo de creativo con 300.000 bloques: 293 tandas, mediana de
  129,295 µs, p95 de 143,005 µs y cero secciones reconstruidas con caché preparada.
- WASM de 17.824.056 bytes. `.hmod` de 4.350.003 bytes, SHA-256
  `69bf60a8ff175d29b3a21902bd3ccc74b9790f2a688a2078ac632c27a15a351d`.
  Comprobados el registro de Actions, 20 fuentes Rust, README, llamadas
  de la asistencia y permisos. Descargados sin autenticación los cuatro
  adjuntos: mod idéntico al de Actions y planos idénticos a los probados.
  Notas verificadas contra `docs/0.9.8-beta.1.md`.
- Rama `beta/0.9.8-smart-building` de `Ignncc/FinterLab`, abierta desde `ccd9868`
  limpio y sincronizado. `beta/0.9.7-rendering` permanece intacta. No existe
  estable 0.9.7. Las pruebas de 0.9.7-beta.2 siguen pendientes; solo
  0.9.7-beta.1 tiene 15 respuestas positivas y 55–60 FPS comunicados.
- Prueba de concepto `274c6f1`, integración `deb3c9a`, candidata `2bcf018`.
  SDK y permisos sin cambios. [Decisiones y fuentes oficiales](wiki.md#colocación-asistida).
  Selección de barra en supervivencia local con K o F8. Uso oficial sobre
  apoyo real; sin intercambio de pilas ni control de cámara. Relectura
  prioritaria de la celda sincronizada. Sin acuse por acción ni motivo de
  rechazo; tras 40 ciclos se deja de priorizar y continúa el barrido normal.
- Codespaces: `cargo check --locked` correcto, 37 pruebas específicas sin
  fallos (`smart:: shortcuts:: panel:: guide:: survival:: tests::survival_`).
  Con `FINTERLAB_PLANS="$PWD/dist"` se leyeron los tres `.schem` de referencia,
  cotejados con los hashes de Releases. Simulación de una actualización en la
  última celda ocupada: 24, 191 y 191 lecturas de guía respectivamente, más
  una reservada para la pulsación, una sola celda cambiada. Sin ejecución
  del cliente de Minecraft. No se modificaron el renderer, el gizmo ni el
  canal de edición en creativo.
- **Informe manual recibido para beta.1:** 10 correctas, 1 fallo (activación
  por K y F8), 7 sin realizar y 2 omitidas. Se conserva el recuento comunicado
  sin asignarlo a los 12 puntos del cuestionario publicado. Se comprobaron
  orientación incorrecta, progreso, capas, movimiento, rotación, persistencia,
  importación, gizmo y anillos. Según el usuario, la grabación mostró un
  conflicto con K, activación posterior, mensajes de espera y verificación,
  avisos frecuentes de traslado a la barra y 48–67 FPS en capturas de un
  plano de 3.537 bloques. Validación parcial de Smart Placement.
  [Roadmap](ROADMAP.md) · [Preparación](#reanudar) · [Publicación](#publicar-una-beta).

## Base anterior · 0.9.7-beta.2

Repositorio `Ignncc/FinterLab`, rama `beta/0.9.7-rendering`. Base de beta.2:
`e693552` (0.9.7-beta.1, Actions 52172320250, correcta). SDK fijado:
Horizon Nightly `c666da0ce8ba97d5542e9d321d40f9df10455e29`, API 0.2.

## Punto de partida · 28 de diciembre de 2026

- [Instrucciones y mapa de módulos](AGENTS.md) · [Preparar el entorno y verificar](#reanudar)
  · [Compilar y publicar](#publicar-una-beta) · [Trabajo futuro](ROADMAP.md).
- `main` sigue en 0.9.2 y contiene una indicación para encontrar esta rama.
  `v0.9.7-beta.2` identifica el paquete distribuido; `781d157` registró
  su verificación. Los cambios de continuidad posteriores son documentales.
  La etiqueta y la publicación se conservan. No hay una versión estable autorizada.
- **Siguiente tarea:** registrar respuestas al [cuestionario de beta.2](docs/0.9.7-beta.2.md).
  Por incidencia anotar punto, archivo, fase, posición, perspectiva, FOV, ajustes,
  resultado esperado, resultado real y `/flab status`. Para rendimiento comparar
  ambas betas en el mismo equipo, mundo y configuración. Si hay un fallo, reproducirlo
  y añadir una prueba de regresión antes de cambiar el subsistema afectado.
- **Riesgos conocidos:** las instancias compartidas pueden reducir la vista y
  la confirmación visual puede retrasarse respecto al servidor. La restauración
  protege cambios ajenos y puede quedar incompleta. Esperar al mensaje final
  antes de cerrar el mundo. Probar en una copia y respaldar `resume/`.
  La guía guardada no contiene el historial de creativo.
- **Validación de continuidad en Codespaces:** se probó la recuperación del
  SDK con un enlace roto y la protección de un SDK existente. Volvieron a
  pasar las 179 pruebas de biblioteca, las 89 del verificador y
  `tools/verify_plans.py` (incluido el rechazo de cuatro entradas dañadas).
  El banco reprodujo las 293 tandas sin reconstrucciones. Se cotejaron
  las notas y los cuatro adjuntos de Releases. No se generó otro `.hmod`.

## 0.9.7-beta.2 · Gizmo & Placement Update

- **[Prerelease pública verificada](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.2)**.
  La etiqueta `v0.9.7-beta.2` apunta al commit compilado `00e6013`.
  [Descarga directa del mod](https://github.com/Ignncc/FinterLab/releases/download/v0.9.7-beta.2/finterlab-0.9.7-beta.2.hmod).
  Verificados los hashes y descargados los cuatro adjuntos sin autenticación:
  el mod coincide byte a byte con Actions y los tres planos con los ensayados.
  Notas idénticas a `docs/0.9.7-beta.2.md`. Solo se publicó la beta.
- **Pendiente:** las 15 pruebas de beta.2 en Minecraft. Revisar en especial
  la selección con F5, profundidad y parpadeo durante la sincronización,
  cancelación en un mundo de prueba, FPS y RAM/VRAM con 300.000 bloques.
  Mantener el mundo abierto hasta recibir el resultado de cada operación.
- La implementación partió de `eca0b09`, con el renderizado de `e693552`,
  la Nightly y la API indicadas arriba.
- **Resultado comunicado por el usuario para beta.1:** 15 pruebas manuales
  superadas sin fallos detectados en Minecraft. Plano de 300.000 bloques:
  antes 9–12 FPS, con beta.1 55–60 FPS. Es una medición del usuario en su
  equipo, no una medición de beta.2 ni del banco sintético.
- Escala visual implementada en `scene.rs`, `gizmo.rs`, `render.rs`, `lib.rs`:
  diámetro frontal de los aros 36 % de la altura de pantalla, grosor en
  píxeles según `WorldLine` del SDK. Detección con rayo normalizado; el
  arrastre sigue en bloques. 45 pruebas existentes de escena, gizmo y
  renderer correctas y una nueva prueba a 2–512 bloques, FOV 35/70/105°,
  ambos sentidos y precisión de traslación y giro. Sin prueba en Minecraft.
- `98499d2` guarda el gizmo. `placement.rs` ya distingue exclusiones de
  preflight y escrituras con relectura correcta. Se agregó cancelación por
  el rollback existente antes de crear entidades y una transformación
  inversa en `scene.rs`. 23 pruebas del motor de colocación correctas:
  incluyen cancelación, cambios ajenos y escritura sin efecto.
- `e36f826` guarda la transacción. Integración en `bridge.rs`, `progress.rs`,
  `lib.rs`, `render.rs` y `sections.rs`: canal tipado v9, informes por tanda,
  máscara de un bit por celda, HUD y `/flab cancel`. El color temporal
  se separa de las pruebas de visibilidad del modo sólido. `guide.rs` y
  `shelf.rs` impiden reemplazar la operación activa. Pasan 173 pruebas de
  biblioteca en Codespaces tras la integración inicial.
- `8b597c5` guarda el canal y el holograma. F8 → Render 3D permite ajustar
  el tamaño de los controles entre 60 y 140 % en ambos modos. Pasan 45
  pruebas de panel, render y atajos, incluida la puntería descentrada con
  tres posiciones de cámara simuladas. Falta la comprobación de F5 real.
- `eb9f29a` guarda el ajuste. En Codespaces pasan **179 pruebas de biblioteca**
  y **89 del verificador** (hay solapamiento). Mundo simulado y mensajes
  tipados de Horizon para 23, 13.824 y 300.000 bloques. Comprobados errores,
  pausas, cancelación y liberación, caras recién expuestas y 48 orientaciones.
  Se reintenta un único mensaje cuando Horizon indica cola llena.
- El primer banco reveló trabajo extra durante la preparación. Se separó la
  clasificación de vista libre, guía y colocación al entrar en cada sección.
  Cinco ejecuciones por versión en Codespaces, 300.000 bloques sólidos:
  mediana de visita con cámara móvil 106,82 → 105,35 µs; preparación
  completa 6,603 → 6,801 ms. Misma geometría. En 293 tandas de 1.024 o
  menos, 0,195 ms de mediana por parche y visita, cero secciones rehechas
  tras calentar la caché. CPU nativa sintética, sin medición en Minecraft.
- `6b37002` guarda las pruebas y el banco de colocación. Actualizados los
  manifiestos, Cargo.lock, ambos README y CHANGELOG para 0.9.7-beta.2.
- Compilación oficial de `00e60130d04a2b1435490f64fd3bce4bde7d3a28`:
  [Actions 52180341524](https://github.com/Ignncc/FinterLab/actions/runs/52180341524)
  correcta en `build` y `plan-checker`. 58 pruebas de escena, 179 de biblioteca
  y 89 del verificador correctas, `cargo horizon-mod check` y `ci/check.py` OK.
  WASM de 17.810.771 bytes; `.hmod` de 4.337.912 bytes. Auditoría independiente:
  coinciden los 19 archivos Rust, el README, idiomas, SDK, permisos y hashes.
  SHA-256 del `.hmod`: `5e69fa994c043cd36d5e41c13addc91f428f77bdf63bd3e0bc2ed5d2e32ea295`.
  En Actions, 293 tandas de geometría de colocación: 127,66 µs de mediana,
  143,94 µs p95, 37.504 bytes de máscara y cero secciones reconstruidas.
  El verificador de beta.2 recorrió los tres `.schem` de prueba en
  ocho poses, incluido historial y Survival, y conservó el contenido Sponge
  descomprimido al reexportar. [Método y mediciones](docs/rendering.md).
  [Notas y 15 comprobaciones manuales](docs/0.9.7-beta.2.md).

## 0.9.7-beta.1 · beta publicada y probada

- [Prerelease `v0.9.7-beta.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.1)
  sobre **`e693552`**. [Descarga directa](https://github.com/Ignncc/FinterLab/releases/download/v0.9.7-beta.1/finterlab-0.9.7-beta.1.hmod)
  verificada sin autenticación, idéntica byte a byte al archivo de Actions.
  GitHub confirma `isPrerelease=true`, `isDraft=false`, los cuatro adjuntos
  y la etiqueta en el commit compilado. No hay entrega estable autorizada.
- [Cuestionario de beta.1](docs/0.9.7-beta.1.md). No se comunicaron cifras
  de RAM, VRAM ni tiempos separados de CPU y GPU.
- **Decisiones:** conservar 16³, con recorte por caja y caché de CPU. El
  presupuesto compartido de Horizon puede dejar vistas parciales. Siguen
  las aproximaciones cuando falta un modelo. Se descartaron la fusión de
  caras con UV incompatibles y la oclusión por software sin una fuente
  fiable de visibilidad. Ver [arquitectura y mediciones](docs/rendering.md).

<details>
<summary>Historial técnico de beta.1 · 27 de diciembre de 2026</summary>

### Recuperación

- Último commit recuperado `1e51e13`: `lib.rs`, `panel.rs`, `shelf.rs`,
  traducciones y ajustes persistentes de sólido/holograma, caras, cámara e intensidad.
- `ce1e9e3`: `render.rs`, `guide.rs`, `survival.rs`, `lib.rs`: lotes de
  modelos, poses, parches de vecinos, indicadores de guía y reutilización.
- `8676948`: `sections.rs`, `scene.rs`: máscaras locales, secciones,
  matriz de cámara, construcción progresiva y pruebas. El botón Todas las
  capas, Home configurable y `/flab layer all` ya existían en la base.
- Sin seguimiento previo en este documento ni ejecución de Actions para
  0.9.7. Se recuperaron también cambios pendientes en `sections.rs` (compactar
  interiores), `.github/workflows/wasm.yml` y `tools/render_bench.rs` (CPU).
  Manifiestos aún en 0.9.6-beta.4 al recuperar. Sin resultados previos
  verificables para esta rama. El enlace ignorado del SDK apuntaba a un
  directorio temporal ausente al recuperar el entorno.

### Revisión técnica y primera validación

- Restaurado el SDK en Codespaces desde `codeload.github.com/horizon-rust/horizon/tar.gz/c666da0ce8ba97d5542e9d321d40f9df10455e29`
  (se usó una ruta temporal en aquella sesión). Rust 1.101.0:
  164 pruebas recuperadas correctas. El banco original pasó y se amplió con planos
  dispersos, un cubo mayor y prueba de edición sobre interior comprimido.
- `camera_read.rs` usa matrices por columnas, proyección Z invertida y efectos de cámara.
  `host/draw.rs`, `world_geometry.rs` y `native_custom_geometry.rs`: 16.384 instancias
  visibles compartidas; se paga el envío WASM aun si Horizon luego recorta. Alpha
  menor que 255 fuerza translucidez. Una máscara distinta de cero elige CPU.
  `block_state_model` exige un ID numérico global, distinto del ordinal de
  `BlockState` obtenido por nombre. Mantener los modelos registrados del pack.
- `Mark::Excess` cubre cantidades sobrantes. Conservar la exclusión de celdas cero:
  aire, saltos y huecos entre regiones comparten representación.

### Caché y lotes

- `8bbd394`: banco en Actions, seis pruebas de secciones correctas en Codespaces.
  Se mantiene 16³ como compromiso: en 100×30×100 macizo el lado 8 fue
  más rápido al mover la cámara; en la versión dispersa el 16 consumió
  menos memoria y tiempo que el 8. En 128³ el 32 retuvo más memoria.
- Implementado: reutilizar lotes completos si cámara, capa, ajustes, capacidad
  y geometría coinciden; resolver una sola vez las rutas compartidas, evitar
  asignaciones en interiores y mostrar el error del HUD en modo sólido.
  Los cambios de opacidad por revisión de celdas en guía transparente
  exigen recalcular el color al preparar sus instancias.
- Se corrigió la conversión de `Identifier::parse` (`Result`) y la expectativa
  del test con la cámara dentro de una capa (se conservan ambas tapas).
  167 casos pasaron en la primera ejecución y el restante pasó tras el ajuste.

### Recorte antes de construir

- `a987c97` guarda los lotes y el indicador de error. Se añadieron construcción
  diferida y prioridad por cercanía en `sections.rs`. Los bloques sin clasificar
  se contabilizan como fuera de cámara únicamente cuando ya están preparadas
  todas las secciones visibles, a partir del total validado en el plano.
- 31 pruebas de secciones y renderer correctas en Codespaces. Banco ampliado:
  calienta la caché completa sin recorte y activa la proyección al medir el
  movimiento. Se añadieron ocho ciclos de importación, caché, borrado
  y liberación del estado al descargar el mundo.

### Compilación y verificación de beta.1

- `07a02b2`: cacheado diferido y prueba de ocho ciclos correcta. Actualizados
  ambos README, CHANGELOG, `Cargo.toml`, `Cargo.lock` y `horizon-mod.toml`.
  `show_setting_when_choice` condiciona también la opacidad en Opciones → Mods.
- **170 pruebas de biblioteca correctas en Codespaces** con el SDK fijado.
  El banco CPU terminó correctamente. `git diff --check` limpio.
- Commit de la candidata: `e693552b97ba0b09ebc1c26be19ac40dd0b6293c`,
  publicado en la rama. [Actions 52172320250](https://github.com/Ignncc/FinterLab/actions/runs/52172320250).
- `docs/rendering.md` documenta decisiones, contrato del SDK y mediciones.
  `docs/0.9.7-beta.1.md` reúne las notas y el cuestionario. Comparación en
  Codespaces: el muestreo original de `0173ea9` produjo 3.176 copias y
  3.456 caras de cubo en 24³. El sólido frontal dio 576 copias y 576 caras.
  Son estimaciones de geometría previas al motor, sin prueba de FPS.
- Los ejemplos de `dist/` (23, 13.824 y 300.000 bloques) pasaron el
  verificador de planos con ocho poses, historial simulado, Survival y
  reexportación Sponge sin cambios al descomprimir. Son archivos de datos
  opcionales, ajenos a la compilación del mod.
- Actions **correcta**: `build` (WASM de 17.783.743 bytes, 56 pruebas de
  escena y 170 de biblioteca, comprobación del SDK y `ci/check.py`) y
  `plan-checker` (87 pruebas, 300.000 bloques, entradas dañadas, medidas
  CPU y verificador WASI). Los conjuntos se solapan. Comparados los 18
  fuentes Rust, documentación, idiomas y hashes del `.hmod` descargado
  con el commit compilado. 4.313.747 bytes, SHA-256
  `008f2a826e10faa7e2c528eb6d3ff72c9547ab5fe57a7e504e51ad29bcc448a1`.

</details>

## Reanudar

Desde la raíz del repositorio en Codespaces, con Git, GitHub CLI autenticada,
Rust con edición 2024 y Python 3.12 o posterior. Comprobar la rama antes
de continuar. Si hay cambios locales o divergencias, revisarlos antes de
actualizar. Evitar `reset --hard`, sobrescribir datos o forzar el push.

```sh
git status -sb
git fetch origin --tags
git branch -vv
git log -5 --oneline --decorate
git rev-list --left-right --count 'HEAD...@{upstream}'
git diff --stat v0.9.8..HEAD
gh run view 52557124944
gh release view v0.9.8
```

En la rama activa, `0 0` indica que ambos extremos coinciden. Para recuperar
el mod y el `.schem` universal en un directorio nuevo:

```sh
dest=$(mktemp -d)
gh release download v0.9.8 --repo Ignncc/FinterLab --dir "$dest"
sha256sum "$dest"/*
```

### Restaurar el SDK de pruebas

Git ignora `finterlab/.horizon/`. El 28 de diciembre se encontró un enlace
`sdk/api` roto al desaparecer el directorio temporal de una sesión anterior.
Para las pruebas nativas basta el árbol de fuentes oficial en la revisión
de `finterlab/Cargo.toml`. Si `api/crates/horizon-mod-api/Cargo.toml` existe,
comprobar primero su revisión y reutilizarlo si corresponde. **Solo si falta**,
usar este bloque en Bash. Conserva el árbol dentro del Codespace, respalda
un enlace roto y se detiene si hay otro SDK o una extracción anterior.

```bash
(
  set -euo pipefail
  sdk=finterlab/.horizon/sdk
  rev=$(python3 -c 'import tomllib; print(tomllib.load(open("finterlab/Cargo.toml","rb"))["package"]["metadata"]["horizon"]["sdk"])')
  mkdir -p "$sdk"
  test ! -e "$sdk/api"
  test ! -e "$sdk/horizon-$rev"
  archive=$(mktemp)
  trap 'rm -f "$archive"' EXIT
  curl --retry 3 --max-time 180 -fsSL \
    "https://codeload.github.com/horizon-rust/horizon/tar.gz/$rev" -o "$archive"
  python3 - "$archive" "$rev" "$sdk" <<'PY'
import sys, tarfile
archive, rev, sdk = sys.argv[1:]
with tarfile.open(archive) as src:
    if src.next().name != "horizon-" + rev or src.pax_headers.get("comment", rev) != rev:
        raise SystemExit("Revisión inesperada del SDK")
    src.extractall(sdk, filter="data")
PY
  test -f "$sdk/horizon-$rev/crates/horizon-mod-api/Cargo.toml"
  if test -L "$sdk/api"; then
    mv -T "$sdk/api" "$sdk/api.old-link-$(date +%s)"
  fi
  ln -sT "horizon-$rev" "$sdk/api"
)
```

### Validación en Codespaces

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --locked --tests --manifest-path finterlab/Cargo.toml
cargo test --locked --manifest-path finterlab/Cargo.toml --lib -- structure_fix_ explicit_second_click_is_needed \
  placement_progress_excludes_skips unconfirmed_writes_never_retire \
  failed_undo_is_retryable undo_protects_new_inventory \
  preparing_or_failed_frames stale_and_malformed_updates \
  stability_ prefer_held_then_hotbar_before_refill \
  rejection_timeout_disconnect_or_changed_aim_never_release_a_use \
  one_swap_and_one_use_consume_one_unit_only_on_simulated_acceptance \
  orientation_reply_cannot_release_a_different_or_cancelled_press \
  multipart_and_unknown_states_only_offer_instructions smart_materials_ outline_fix_ \
  render::tests::universal_plan_combined_tracks_verified_blocks \
  automatic_state_uses_only_structural_properties special_blocks_universal_models_and_f8
cargo test --locked --manifest-path ci/plan/Cargo.toml universal_plan
git diff --check
git diff --cached --check
```

El verificador `ci/plan` importa el plano universal y comprueba el recuento
y las dos capas sin SDK. Para futuras betas adaptar el filtro de biblioteca.
Las pruebas en Minecraft requieren el `.hmod` oficial.

## Publicar una beta

1. Solo para una entrega nueva, seguir [AGENTS.md](AGENTS.md). Versionar
   manifiestos, lockfile y documentación. Comprobar las diferencias y subir
   la candidata a la rama de desarrollo. Guardar el SHA completo de ese commit.
2. [wasm.yml](.github/workflows/wasm.yml) se ejecuta en `main` y `beta/**`
   por cambios en `finterlab/**`, `ci/**`, el propio workflow,
   `tools/verify_plans.py` o `tools/render_bench.rs`. Cambiar solo documentos
   de la raíz o `docs/` no genera un paquete. Si hace falta una compilación
   manual, usar `gh workflow run wasm.yml --ref "$rama"` y comprobar el SHA.
3. `build` instala la herramienta fijada, incluye idiomas,
   ejecuta `cargo horizon-mod build --wasm`, pruebas específicas de biblioteca,
   `cargo horizon-mod check` y [ci/check.py](ci/check.py). `plan-checker`
   comprueba `ci/plan/FinterLab-Test.schem`. **Detener la publicación si falla cualquiera de los dos.**

Tras el push, desde el commit candidato y antes de añadir otros commits,
ejecutar los siguientes bloques en la misma sesión de Bash para conservar
las variables. Si cambia la sesión, recuperar los valores de la candidata
verificada en Actions antes de continuar.

```sh
rama=$(git branch --show-current)
sha=$(git rev-parse HEAD)
version=$(python3 -c 'import tomllib; print(tomllib.load(open("finterlab/Cargo.toml","rb"))["package"]["version"])')
gh run list --workflow wasm.yml --branch "$rama" --commit "$sha"
```

Asignar a `run` el ID observado. Verificar `headSha`, las dos conclusiones
`success` y el SHA-256 de la línea `SHA256 … finterlab-<versión>.hmod`
del registro. El ZIP exterior de Actions tiene otro hash.

```sh
gh run watch "$run" --exit-status
gh run view "$run" --json headSha,conclusion,jobs,url
gh run view "$run" --log | grep 'SHA256 '
out=$(mktemp -d)
gh run download "$run" --name "finterlab-$version-hmod" --dir "$out"
mod="finterlab-$version.hmod"
sha256sum "$out/$mod"
git ls-remote origin "refs/tags/v$version"
gh release list --limit 10
```

Continuar solo si el hash coincide, la versión es una beta nueva y no existe
la etiqueta ni la publicación. Preparar `docs/<versión>.md` siguiendo el
[ejemplo de beta.3](docs/0.9.8-beta.3.md). Adjuntar únicamente el plano
universal junto con el paquete. Nunca adjuntar
archivos privados. Publicar el `.hmod` intacto, sin recompilarlo.

```sh
gh release create "v$version" "$out/$mod" ci/plan/FinterLab-Test.schem --target "$sha" --prerelease \
  --latest=false --title "FinterLab $version" --notes-file "docs/$version.md"
gh release view "v$version" --json isDraft,isPrerelease,assets,url,targetCommitish
git ls-remote origin "refs/tags/v$version"
curl -fsSL "https://github.com/Ignncc/FinterLab/releases/download/v$version/$mod" -o "$out/public.hmod"
cmp "$out/$mod" "$out/public.hmod"
```

Verificar `isDraft=false`, `isPrerelease=true`, la etiqueta en `$sha` y
cada adjunto por descarga pública. Registrar aquí URL, ejecución, commit,
hash, pruebas, limitaciones y pendientes. Subir los cambios de documentación,
comprobar `git status -sb` y comparar el SHA remoto con `HEAD`. Conservar
las notas de versiones publicadas como registro de lo que se distribuyó.
