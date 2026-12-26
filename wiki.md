# FinterLab · Guía de desarrollo para survival

**26 de diciembre de 2026** · FinterLab 0.8.1 · Horizon `c666da0` · Rust → WASM → `.hmod`

En un mundo local de supervivencia, el jugador construye a mano. Abre la biblioteca con **F8** y elige **Ver en mundo**. Usa **V** para mover el plano, **R** para girarlo y **Enter** para fijar la guía. Después, usa **Enter** o **Re Pág** para subir una capa y **Av Pág** para bajar. **F8 → Plano actual → Materiales** compara el trabajo pendiente con el inventario al abrir el menú.

En creativo, **Enter coloca bloques reales**. El servidor solo permite editar al dueño si está solo y en creativo. FinterEdit es otro proyecto.

Para retomar una tarea, lee hasta la tabla y abre los archivos de la fila correspondiente. Si el código cambió, revisa el historial de esos archivos desde `39ea077`. El [README](README.md) cubre instalación y uso.

## Dónde hacer cada cambio

| Tarea | Punto de entrada | Qué comprobar |
| --- | --- | --- |
| Progreso y errores | [survival.rs](finterlab/src/survival.rs) · `compare`, `Guide::scan`, `hint` | Solo se cuentan bloques del plano dentro de altura. Una zona sin cargar queda por verificar. |
| Mundo e inventario | [guide.rs](finterlab/src/guide.rs) · `start_guide`, `tick_guide`, `inventory` | Todas las capas al fijar la guía. Si se elige una capa, esa capa tiene prioridad. El límite es de 192 lecturas por ciclo, hasta 96 en la primera pasada de la capa. |
| Materiales y menú | [survival.rs](finterlab/src/survival.rs) · `requirement`, `materials` → [shelf.rs](finterlab/src/shelf.rs) · `snapshot` → [panel.rs](finterlab/src/panel.rs) | El total incluye todas las capas y los bloques sin verificar. Un inventario desconocido se muestra con un guion. |
| Holograma y giro | [scene.rs](finterlab/src/scene.rs) · `Pose`, [clipboard.rs](finterlab/src/clipboard.rs) · `oriented`, [render.rs](finterlab/src/render.rs) · `prepare`, `stage` | Dibujar y comparar la misma orientación. Los aciertos desaparecen y los errores aparecen en rojo. |
| Importación | [format.rs](finterlab/src/format.rs) · `decode`, `lite_region`, `litematic`, `check_tiles` → [blueprint.rs](finterlab/src/blueprint.rs) | Distinguir errores de lectura de un bloque ausente del registro de Horizon en `clipboard::resolve`. |
| Teclas y permisos | [shortcuts.rs](finterlab/src/shortcuts.rs), [lib.rs](finterlab/src/lib.rs) · `request`, [bridge.rs](finterlab/src/bridge.rs) · `validate` | Cerrar el chat con Enter debe dejar el mundo intacto. Colocación, deshacer y rehacer quedan en creativo. |

## Qué aprovechar de Litematica

[maruohon/litematica](https://github.com/maruohon/litematica) tiene varias ramas. La referencia de arquitectura es `ornithe/1.12.2` en `27efd02`, cuyo [lector declara v4][v4]. La referencia del árbol es `pre-rewrite/fabric/1.21.1-masa` en `dc426db`, que [declara v7 y subversión 1][v7]. Estas versiones corresponden al formato del plano. `MinecraftDataVersion` identifica los datos del juego.

Las siguientes mejoras son propuestas para Horizon. Las referencias Java sirven para consultar el comportamiento.

### 1. Retomar la construcción al volver al mundo

Recomiendo empezar aquí porque hoy se pierde la posición al salir. Litematica separa [los datos por mundo y dimensión][mundo] de [la posición y las opciones de cada plano][posicion].

Guardar la ruta relativa del archivo, su versión o huella, el origen, el giro, el reflejo y la capa. Comprobar primero cómo identifica Horizon cada mundo. Al volver, restaurar solo la vista en la misma dimensión y recalcular el progreso leyendo el terreno. Si cambió el archivo, ofrecer volver a vincularlo. Una copia temporal necesita guardarse antes.

Para comprobarlo, gira el plano, coloca un bloque, sal y vuelve a entrar. La guía debería conservar el giro y la posición, reconocer el bloque y mantenerse oculta en otro mundo.

### 2. Explicar cada error y señalar el más cercano

El [verificador][estados] separa faltantes, sobrantes, bloque equivocado y estado equivocado. También [revisa por chunks][chunks] y [ordena posiciones por distancia][cercanos].

En FinterLab, `Wrong` agrupa material y orientación. Separarlos permitiría indicar «Tronco de roble · eje X esperado · eje Z encontrado». Priorizar el error cercano en la capa visible y seguir ignorando cambios naturales, como el crecimiento de plantas. Si se añade detección de sobrantes, conservar la cobertura de las regiones para evitar marcar terreno entre zonas separadas.

### 3. Afinar la lista de materiales

Litematica [separa totales, faltantes, errores y existencias][cantidades] y [convierte una maceta con planta en dos objetos][maceta]. FinterLab ya agrupa variantes y cuenta dos losas para una losa doble. `requirement` devuelve un único tipo de objeto por estado.

Ampliar esa función para admitir varios ingredientes y añadir un filtro de capa. Probar una maceta con flor, una puerta completa y una losa doble a medio construir. Distinguir lo que falta recoger de lo que basta con reorientar.

## Si falla un plano

1. Revisar `Version`, `SubVersion`, `MinecraftDataVersion` y [las regiones del formato v7][regiones]. Comprobar tamaños negativos, paleta e índices que cruzan palabras de 64 bits. FinterLab combina las regiones en una sola cuadrícula.
2. Ante «Datos especiales de bloque incompatibles», comparar el bloque de la paleta con el identificador de `TileEntities` en `default_kind`. Tanto `bee_nest` como `beehive` usan `minecraft:beehive`. Se omiten los vínculos a flores del mundo original y los ocupantes internos. Las abejas libres se leen aparte.
3. Si hay eventos de bloques o fluidos pendientes, volver a capturar una vez estabilizada la zona. Mantener las comprobaciones de posición, identidad y tamaño.

## Verificación rápida

Desde la raíz, con Rust disponible, el [comprobador](ci/plan/main.rs) permite reproducir fallos sin iniciar Horizon. El segundo argumento tras `--` indica la versión de datos de **salida**. Usar un archivo de salida distinto del original.

```sh
cargo test --manifest-path ci/plan/Cargo.toml
cargo run --quiet --manifest-path ci/plan/Cargo.toml -- litematic 5023 < arbol.litematic > prueba.schem
```

En 0.8.1 el holograma conserva el color del material esperado y usa esquinas rojas para los conflictos. Incluye modelos adicionales de alfombras, losas dobles, escaleras y trampillas, y reduce el panel de materiales a páginas con iconos nativos del inventario. La API de la Nightly fijada no expone una conversión general de los estados portátiles a los índices numéricos requeridos por `block_state_model`; algunas geometrías de estados complejos aún se aproximan.

En 0.8.0 se probó el árbol de 47 × 36 × 34 con `Version=7`, `SubVersion=1` y `MinecraftDataVersion=5023`. Se recuperaron 7.745 bloques, 10 nidos y 24 abejas libres. La simulación llegó a 7.745/7.745. Las dos casas dieron 985 y 444 bloques y la granja de hierro, 29.276. El comprobador ensaya ocho orientaciones con reflejos y simula el progreso. La interfaz, el inventario real y el rendimiento requieren pruebas en Horizon.

[Compilación verificada de 0.8.0](https://github.com/Ignncc/FinterLab/actions/runs/51967785902) · [Flujo de compilación](.github/workflows/wasm.yml). Cambiar solo este documento no activa la compilación. Al actualizarlo, indicar la versión comprobada y pasar únicamente las mejoras verificadas al resumen inicial.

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
