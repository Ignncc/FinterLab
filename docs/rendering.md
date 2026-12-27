# Renderizado de planos en 0.9.7

## Flujo por vista

1. `submit_custom_geometry` toma la posición de la vista y las matrices de la cámara extraída por Horizon. El recorte temprano usa las seis desigualdades de `projection × view`, con `0 ≤ z ≤ w`, coordenadas relativas en doble precisión y un margen de dos bloques para salientes. Si no coinciden las posiciones o las matrices no definen planos válidos, se omite ese recorte. Sin un rayo válido se suspenden los controles y la edición.
2. `render::prepare` resuelve una vez las rutas del pack para cada paleta y agrupa por `ModelRef`. Cada pieza tiene una tabla que traduce las 64 máscaras posibles a las caras locales tras aplicar pose y orientación. El sesgo de profundidad es una escala común respecto de la cámara: el origen se actualiza con el ojo y la parte lineal se prepara una vez. Así se mantienen los vértices compartidos.
3. `sections::Grid` guarda las superficies en coordenadas de origen. Las secciones regulares son de 16³, recortadas en los extremos. Las tiras muy finas agrupan celdas en el eje largo para limitar el coste de las cabeceras. Cada sección mixta usa un byte de clasificación por celda más un bit de presencia en la superficie. Las secciones vacías o totalmente enterradas pueden conservar solo los contadores.
4. La vista descarta las cajas exteriores al campo visual antes de preparar celdas. Si hace falta repartir trabajo o instancias, se ordenan por distancia al punto más próximo de la caja. La preparación cede al alcanzar 65.536 celdas, al terminar la sección en curso. En creativo la comprobación y la colocación esperan a que termine la parte visible. El total del archivo se valida al importar; el servidor comprueba por separado todos los destinos.
5. La máscara estática consulta los seis vecinos directamente en el plano, también al cruzar un límite de sección. Un vecino opaco completo cubre la cara; un vidrio completo solo cubre otro de la misma entrada. Las formas parciales se conservan y Horizon aplica la máscara únicamente a caras etiquetadas con `cull`. En sólido, para cubos opacos que ya llevan máscara, primero se comprueban direcciones comunes a la sección y después los casos que cruzan el ojo. Una pieza sin máscara sigue siendo candidata para instanciación por GPU.
6. `render::stage_frame` agrupa solo los modelos activos; reserva antes los bloques principales que sus detalles. Cuando coinciden cámara, origen, capa, opacidad y presupuestos, se pueden volver a enviar los lotes preparados. En la guía holográfica se actualiza el color incluso al pasar de «sin verificar» a «faltante». `/flab status` cuenta las entregas aceptadas por la API, que puede recortar copias adicionales.

## Invalidación y recursos

| Cambio | Trabajo |
| --- | --- |
| Mover la cámara, F5, FOV, trasladar el plano, cambiar sólido/holograma o recorte por cámara | Actualizar selección y lotes cuando corresponda. Preparar solo secciones nuevas en campo. |
| Giro o espejo | Reorientar paleta y caras; conservar la rejilla si se mantienen clasificación, tamaño y ajuste de caras. |
| Fijar guía | Usar el plano orientado cuyos índices corresponden a las observaciones de Survival. |
| Completar, retirar o cambiar conflicto | Parchear la celda y vecinos de ambas rejillas si ya estaban preparados. El color se lee de la observación actual. |
| Cambiar de capa | Conservar la rejilla completa y solo una sección horizontal del plano a la vez. Se excluyen vecinos verticales de la máscara de esa capa. |
| Cambiar eliminación de caras | Soltar ambas rejillas y conservar las referencias de modelos. |
| Recargar recursos | Invalidar la vista preparada y los identificadores de la generación anterior. |
| Quitar plano / salir del mundo | Liberar rejillas, lotes y buffers auxiliares. `/flab clear` conserva la copia para pegar; salir del mundo la libera. |

## Contrato de Horizon

Fuentes de la revisión fijada:

- [Cámara activa y efectos](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client/src/game/native_hooks/camera_read.rs#L21-L55) y [envío por vista](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client/src/world_geometry.rs#L166-L221).
- [Instancias y presupuesto](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/host/draw.rs#L918-L947) y [rutas de dibujo](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client/src/game/modding/native_custom_geometry.rs#L350-L397). Alfa inferior a 255 fuerza translucidez. Una máscara no nula saca la copia de la ruta rápida. Horizon resuelve profundidad, texturas, corte de alfa y orden de transparencias según el material.
- [Modelos y grupos retenidos](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/host/services.rs#L650-L751). Los grupos también consumen presupuesto por vista, requieren capacidad reservada y no evitan actualizar máscaras, origen y color. La beta guarda plantillas y lotes CPU; no crea buffers GPU persistentes propios.
- [Identidad del estado](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/block/block_state.rs#L4-L21) y [opacidad](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/block/block_states.rs#L515-L519). El ordinal local de un `BlockState` no sirve como `BlockStateId` global para `block_state_model`. Se conservan los modelos registrados, las partes conectadas y la representación alternativa si falta un recurso.

El *greedy meshing* requeriría reconstruir UV, repetición en el atlas, tintes y materiales de los modelos horneados. Las instancias opacas del SDK no dan ese control. El hook tampoco devuelve consultas de oclusión por sección. No se realizan lecturas de profundidad en CPU, trazados de rayos por cara ni rechazos basados en la visibilidad del fotograma anterior.

## Reproducir medidas

Ejecutar `rustc --edition=2024 --cfg test -O tools/render_bench.rs -o /tmp/opencode/render_bench` en Codespaces y luego `/tmp/opencode/render_bench`, o consultar el paso **Measure CPU section preparation and camera movement** en Actions. Se usan siete reconstrucciones por escenario y 64 desplazamientos por reconstrucción. `cold_us` incluye las visitas necesarias para preparar todas las secciones sin frustum; `pan_ns` y `p95_ns` usan la rejilla caliente y la proyección activa. `cache_B` suma la capacidad de los vectores de la rejilla en la arquitectura del ejecutable. Excluye asignador, plano, paleta, lotes de instancias y memoria del motor. El benchmark sintetiza cubos; los resultados del cliente requieren probar el `.hmod` en el juego.

### Elección del tamaño

Visita mediana en microsegundos y capacidad de caché en bytes, [Actions 52172320250](https://github.com/Ignncc/FinterLab/actions/runs/52172320250/job/161330078339):

| Escenario | Lado 8 | Lado 16 | Lado 32 |
| --- | ---: | ---: | ---: |
| 100 × 30 × 100 macizo | 32,29 / 287.840 | 77,40 / 349.984 | 128,37 / 339.424 |
| Mismo volumen, una piedra cada 97 celdas | 43,50 / 397.664 | 23,10 / 349.984 | 20,03 / 339.424 |
| 128³ macizo | 149,94 / 1.270.272 | 117,02 / 1.425.408 | 127,05 / 2.072.064 |

Se conserva el lado 16: en el volumen disperso reduce el coste de las cabeceras frente a 8, y en 128³ consiguió el menor tiempo de visita con una caché menor que la de 32. Un tamaño adaptativo exigiría más casos de edificios reales y pruebas dentro del cliente.
