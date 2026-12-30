# Validación de FinterLab 0.9.9-beta.2.1

[Prerelease](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.2.1) · [Commit `4f49a0e`](https://github.com/Ignncc/FinterLab/commit/4f49a0eef46adf617697b5e65f2d958704e8ceaa) · [Actions 52665896883](https://github.com/Ignncc/FinterLab/actions/runs/52665896883) · [Notas e inventario de teclas](0.9.9-beta.2.1.md) · [Renderizado](rendering.md)

La base es `v0.9.9-beta.2` (`0dad4fe`). La primera diferencia de la rama era documentación. El cambio de geometría empieza en `2e58403` y la corrección del filtro de errores en `cb2f33f`. Los fuentes Rust de `621a643` y de la candidata coinciden.

## Qué se midió

En Codespaces pasaron `cargo check --locked --tests`, **268 pruebas de biblioteca**, **61 aisladas** y **94 del verificador**. Hay casos compartidos entre baterías. La biblioteca local incluye `large_outline_cube_24`, que usa un archivo externo y se omite en Actions. El verificador incluye `universal_plan`. `tools/verify_plans.py` comprobó regiones distantes, límites, entradas dañadas y dos casos de 300.000 bloques. Las pruebas de interfaz emplean un contexto de dibujo simulado y las de edición un mundo en memoria.

En Actions, `build` superó 267 pruebas de biblioteca, la compilación WASM, `cargo horizon-mod check` y `ci/check.py`. `plan-checker` superó las 94 pruebas. Se contrastaron los 30 archivos Rust y el README del paquete con el commit, el SHA-512 interno del WASM (18.180.942 bytes) y el SHA-256 del `.hmod` con el registro de Actions.

| Adjunto | Bytes | SHA-256 |
| --- | ---: | --- |
| `finterlab-0.9.9-beta.2.1.hmod` | 4.585.082 | `52bfb7b645b7489f09afde1a220aa1a0fbe1a3a18039e8b607a6ec98fd47bfc6` |
| `FinterLab-Test.schem` | 514 | `4307461637e01b9d417f2717bf2bee66262545164fb12be623fc5593cc41095d` |

Se descargaron ambos adjuntos desde sus enlaces públicos y se comprobó que coincidían byte a byte con el paquete de Actions y el plano del repositorio. La etiqueta apunta a `4f49a0e` y `v0.9.8` sigue siendo Latest.

| Archivo histórico | Volumen | Bloques confirmados en simulación | Poses horizontales | Sponge v3 descomprimido |
| --- | --- | ---: | ---: | --- |
| `FinterLab-prueba-23.schem` | 5 × 3 × 2 | 23/23 | 8 | Idéntico |
| `FinterLab-cubo-24.schem` | 24 × 24 × 24 | 13.824/13.824 | 8 | Idéntico |
| `FinterLab-300k.schem` | 100 × 30 × 100 | 300.000/300.000 | 8 | Idéntico |

`check-plan` utiliza índices de paleta en el mundo simulado. La prueba de ocho poses cubre los cuatro giros Y con y sin espejo. Las inclinaciones y las propiedades se prueban por separado en `clipboard`, `orientation`, `scene` y `gizmo`.

## Smart Outline en los tres planos

Para repetir la comparación con los archivos históricos en `dist/` y el SDK enlazado: `python3 tools/outline_bench.py v0.9.9-beta.2 621a643`. La herramienta extrae las revisiones por separado, compila un ejecutable nativo optimizado por revisión y reutiliza cada ejecutable cinco veces. Las dos primeras mediciones exploratorias se hicieron con el código de geometría de `2e58403`. Se interrumpió su repetición porque dos procesos alternaban compilaciones en la misma caché.

La cámara exterior parte del centro de X e Y, a 16 bloques del extremo Z. En el recorrido de 64 posiciones avanza 0,02 bloques en X por muestra y entra en el volumen en la muestra 33. La columna interior usa la última posición. El parche cambia la primera celda no vacía a `Done`. El giro mide una preparación nueva sin guía. Las plantillas son cúbicas, incluso para el archivo mixto. No se simula el recorte por campo visual. Se permiten 8.192 segmentos para observar la geometría sin agotar los cupos en estos casos.

| Bloques | Secciones | Tramos exteriores antes de recortar | Líneas exteriores | Extremos | Líneas interiores | Capacidad parcial B |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 23 | 1 | 53 → 21 | 53 → 20 | 106 → 40 | 53 → 8 | 22.752 → 19.168 |
| 13.824 | 8 | 288 → 50 | 288 → 50 | 576 → 100 | 300 → 0 | 302.720 → 252.544 |
| 300.000 | 98 | 920 → 132 | 920 → 132 | 1.840 → 264 | 932 → 0 | 938.816 → 656.192 |

Los pares indican beta.2 → beta.2.1. En las seis vistas exteriores basta un lote de líneas con el presupuesto simulado. La cifra estima envíos a la API; el controlador gráfico decide las llamadas de GPU. En cada plano se invalidó una sección de tramos y se reconstruyeron cero secciones de la rejilla al desplazar la cámara y aplicar el parche. La capacidad incluye rejilla y vectores de tramos y líneas. Excluye vectores de intervalos, tablas, asignador, modelos, plano y memoria del motor. La reducción de líneas no implica por sí sola una mejora de tiempos.

Medianas de cinco ejecuciones de cada revisión en la comparación final, en µs de CPU nativa. Cámara incluye el paso del exterior al interior y es el promedio por posición dentro de cada ejecución.

| Bloques | Preparación | Giro Y | Cámara | Parche de una celda |
| ---: | ---: | ---: | ---: | ---: |
| 23 | 37 → 36 | 34 → 28 | 1,391 → 1,992 | 24 → 24 |
| 13.824 | 1.730 → 1.657 | 1.640 → 1.559 | 8,677 → 6,622 | 429 → 350 |
| 300.000 | 23.876 → 18.142 | 24.272 → 17.631 | 43,116 → 43,644 | 703 → 376 |

La cámara costó 0,601 µs más por posición en el plano pequeño y 0,528 µs más en el grande. La actualización local del grande se redujo en 327 µs. Estas diferencias varían con la carga del entorno y la distribución de obstáculos. Los macizos tienen pocas caras visibles; una estructura con huecos puede requerir más intervalos de recorte. No se midieron FPS.

## Banco de modelos

Comparación complementaria de la rejilla con `tools/render_bench.rs`, sin recursos del juego. Ejecutables nativos `rustc --edition=2024 --cfg test -O`, cinco pasadas por versión alternando el orden. Medianas de las medianas internas para secciones de 16³. Los modelos son cubos sintéticos de las dimensiones indicadas. Coinciden la geometría y los bytes de caché. El entorno de Codespaces se compartió con compilaciones; hubo variaciones importantes en preparación. El mayor tiempo observado en el volumen de 300.000 es un riesgo que conviene volver a medir en condiciones aisladas.

| Modelo | Preparar µs, beta.2 → beta.2.1 | Cámara µs, beta.2 → beta.2.1 | Instancias | Caras | Vértices de caras | Rejilla B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 24³ sólido | 622 → 647 | 25,598 → 26,259 | 576 | 576 | 2.304 | 16.512 |
| 24³ transparente | 617 → 631 | 31,048 → 31,950 | 3.176 | 3.456 | 13.824 | 16.512 |
| 100 × 30 × 100 sólido | 41.854 → 56.446 | 183,473 → 186,318 | 3.000 | 3.000 | 12.000 | 349.984 |

Al retirar 300.000 celdas en tandas de hasta 1.024 después de preparar la vista, ambas revisiones procesaron **293 tandas**, usaron **37.504 B** para la máscara y reconstruyeron **0 secciones**. La mediana de parche más visita pasó de 304,899 a 317,102 µs. El percentil 95 varió de 6.333,068 a 4.355,116 µs. El banco excluye el servidor, la transmisión, WASM y GPU.

## Matriz de 54 comprobaciones

Las referencias son filtros de los nombres de pruebas o módulos. Una prueba puede comprobar varias condiciones. Las filas describen el alcance automatizado. La aceptación de aspecto, legibilidad, precisión física del ratón, rendimiento gráfico y comportamiento del cliente real sigue pendiente en [las cinco pruebas manuales](0.9.9-beta.2.1.md#cinco-pruebas-pendientes-en-minecraft).

| Nº | Comprobación | Evidencia |
| ---: | --- | --- |
| 1 | Builds inicial y orden de las ocho pestañas | `sidebar_and_hud_round_trip` |
| 2 | Marco y barra constantes al navegar | `every_scale_keeps_navigation_fixed` |
| 3 | 81 escalas, 292×204, 480×270 y 960×540, izquierda/derecha y completa/compacta | `every_scale_keeps_navigation_fixed` |
| 4 | Zonas de clic sin solapamiento accidental; se permite arrastrar el HUD dentro de su área | `every_scale_keeps_navigation_fixed`, `library_editor_and_confirmation` |
| 5 | Idiomas español e inglés | `navigation_scale_and_tooltips_in_both_languages` |
| 6 | Orden guardado, recuperación de valores inválidos e inicio personalizado | `sidebar_and_hud_round_trip` |
| 7 | Migración de ajustes y escalas independientes | `classic_settings_migrate`, `hud_drag_clamps` |
| 8 | Arrastre, teclado, límites, Enter y Esc | `numbers_drag_type`, `ranges_commit_at_release` |
| 9 | RGB y hexadecimal sin alterar los demás canales | `numbers_drag_type` |
| 10 | Ayudas a 350 ms y reinicio al salir | `dwell_resets_on_exit` |
| 11 | Distancia al cursor en esquinas y salto de línea UTF-8 | `stays_near_pointer`, `wraps_long_localized_names` |
| 12 | Búsqueda, formato, edición Unicode y páginas de Builds | `search_filters_paging` |
| 13 | Orden, recientes, carpetas y conservación de selección | `ordering_is_stable`, `classic_builds_recent` |
| 14 | Miniatura con ocho ángulos, sin transformar el plano | `preview_camera_fits` |
| 15 | Guardado en rutas válidas y confirmación al reemplazar o retirar | `names_allow_spaces`, `classic_removing_or_replacing` |
| 16 | Separación supervivencia/creativo | `survival_shows_read_only`, `edits_are_singleplayer_creative_only` |
| 17 | Confirmación, cancelación y bloqueo si la vista está oculta o incompleta | `explicit_second_click`, `preparing_or_failed_frames` |
| 18 | Activación, ranura y persistencia de Smart | `f8_toggles`, `orientation_preferences_survive` |
| 19 | Inventario, faltantes y recuento incremental | `smart_materials_inventory`, `stability_material_progress` |
| 20 | Nombres A–Z y filtros | `classic_filters_and_sort` |
| 21 | Pilas de 64, 16, 1 y límite desconocido | `smart_materials_stack_limits` |
| 22 | Iconos solo en filas visibles y alcance de capa | `material_icons_use`, `material_scope_has` |
| 23 | Exportación TSV filtrada, ES/EN, todas las páginas | `tsv_includes_all_filtered_pages` |
| 24 | Coordenadas y giros relativos X/Y/Z | `numbers_drag_type`, `ghost_and_plan_match` |
| 25 | Gizmo, anillos, pérdida de foco y pasos de 90° | `gizmo::tests` |
| 26 | Capas y regreso a todas sin perder progreso | `home_shows_every_layer` |
| 27 | Holograma, Outline y ocultación independientes | `independent_display_switches` |
| 28 | Acabado sólido/transparente y opacidad relativa | `graphics_tab_has_live_targets` |
| 29 | Grosor, alfa, profundidad y resaltado | `only_observations_change_edges`, `outline_fix_spill` |
| 30 | HUD inicial centrado, dos filas y ocultación de teclas | `two_hud_rows` |
| 31 | Arrastre libre y restauración del HUD | `hud_drag_clamps` |
| 32 | Opacidad y siete grupos de datos persistentes | `sidebar_and_hud_round_trip` |
| 33 | Indicaciones localizadas, coordenadas completas y atajos según contexto | `narrow_hud`, `guide_keys_use` |
| 34 | Registro completo, grupos, búsqueda y acciones sin asignar | `inventory_clear_search` |
| 35 | Captura con modificadores y Esc | `classic_capture_conflicts` |
| 36 | Quitar y restaurar una o todas; relectura del anfitrión simulado | `inventory_clear_search` |
| 37 | Conflictos internos, externos y teclado numérico | `rings_conflict`, `warnings_respect_modifiers` |
| 38 | Chat, teclas mantenidas y acciones únicas | `submitting_chat`, `default_shortcuts_only_fire` |
| 39 | Desplegable modal, desplazamiento y clic con ayuda visible | `order_menu_and_scrolled_key_tooltips` |
| 40 | Visibilidad desde fuera y desde una habitación hueca | `room_keeps_inner_walls` |
| 41 | Interior macizo sin caja local; cambios entre secciones | `surface_tracks_boundaries` |
| 42 | Oclusión parcial, separación de tramos y reapertura | `separate_planes_split_occluded_runs` |
| 43 | Errores aislados y combinación con modelos | `independent_display_switches`, `outline_combined_errors` |
| 44 | Aristas compartidas, uniones de escaleras y huecos | `exact_shared_edges`, `stair_union`, `rotated_surface` |
| 45 | Proyección de cámara, tres vistas simuladas y recorte | `perspective_switch`, `active_camera_centre` |
| 46 | Secciones 16³, vecinos y 48 transformaciones | `all_48_transforms`, `guide_changes_patch` |
| 47 | Presupuestos y reutilización de cachés | `large_outline_cube_24`, `large_plan_progresses`, `outline_fix_spill` |
| 48 | Sponge, Litematica, multirregión y archivos inválidos | `format::tests`, `verify_plans.py` |
| 49 | Trampillas, orientación y rechazo de planos imposibles | `spruce_trapdoor`, `rings_pin`, `tilted_parts_preserve` |
| 50 | Un intercambio y un uso; revalidación ante desconexión | `one_swap_and_one_use`, `redirected_or_cancelled_refills` |
| 51 | Colocación asistida permisiva, estricta y confirmaciones | `unsupported_or_merging`, `only_two_fresh_confirmations` |
| 52 | Colocación por tandas y cancelación segura | `creative_steps_through`, `unconfirmed_writes` |
| 53 | Deshacer, rehacer, historial y cambios ajenos | `creative_tilt_preflight`, `later_changes_are_skipped`, `history_is_bounded` |
| 54 | Reanudación por mundo y dimensión con nueva observación | `resume_data::tests`, `saved_scene_recreates_pose` |

**Las tres pruebas auxiliares de las filas 23, 30 y 39 pasaron en Codespaces**, aparte de las 268 de la biblioteca. La prueba TSV comprobó nombres, orden, columnas, dos idiomas y la inclusión de resultados fuera de la página. El dibujo simulado comprobó el centrado y la separación entre filas del HUD, así como el desplegable, el desplazamiento, la aparición de la ayuda a 350 ms y la captura del clic a las 81 escalas.

Para repetirlas, extrae `finterlab` y `ci/plan` de `4f49a0e` en una carpeta temporal, enlaza el SDK fijado en `finterlab/.horizon`, añade [interface_tests.rs](../tools/interface_tests.rs) al final de la copia de `finterlab/src/lib.rs` y ejecuta `cargo test --locked --lib interface_checks` desde la copia de `finterlab`. Estas comprobaciones auxiliares usan un destino TSV en memoria. El archivo distribuido se construye con los fuentes sin modificar.

```bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive 4f49a0e finterlab ci/plan | tar -x -C "$tmp"
ln -s "$PWD/finterlab/.horizon" "$tmp/finterlab/.horizon"
cat tools/interface_tests.rs >> "$tmp/finterlab/src/lib.rs"
cargo test --locked --manifest-path "$tmp/finterlab/Cargo.toml" --lib interface_checks
```
