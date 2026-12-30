# Renderizado de planos en FinterLab

**0.9.9-beta.2.1 · Horizon Nightly `c666da0`.** Los apartados indican en qué beta se incorporó cada cambio. Para configurar la vista y entender `Partial preview`, consulta el [tutorial en español](tutorial-es.md) o el [tutorial en inglés](tutorial-en.md) de la estable 0.9.8.

## Visibilidad interior y exterior en 0.9.9-beta.2.1

El recorrido de beta.2 al entrar en el cubo de 24 mantenía las 288 líneas del exterior y añadía 12 alrededor del ojo. Se habían perdido las normales al unir aristas. El motor comprueba la profundidad de las líneas con `GreaterEqual` y no la escribe ([primitivas de Horizon](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client-render/src/gfx/world_primitives.rs#L198)). Un holograma transparente o ausente no garantiza que esa prueba descarte la pared lejana.

1. `sections::Geometry::face_mask` usa la misma posición, vecinos, marcas y límites de capa para modelos y contornos. Las líneas tratan también el vidrio completo como superficie cerrada. La vista de errores aísla sus propios oclusores. `Done` y `Outside` dejan de cubrir caras. `Shape::Other` conserva sus contornos y no oculta un cubo vecino completo.
2. Las plantillas de paleta identifican las normales de cada tramo en unidades de 1/256 de bloque. La caché de cada sección 16³ agrupa solo segmentos compatibles. Tras aplicar `Mapping::world_mask`, la posición de la cámara de la vista determina qué caras miran al ojo. La unión final elimina duplicados, conserva la división entre celdas y da prioridad al objetivo y a los errores. Una rotación de cámara puede cambiar el recorte de secciones; no obliga a rehacer toda la rejilla.
3. En `visibility.rs`, un tramo paralelo a un eje comparte una única proyección hacia la cámara sobre los otros dos ejes. Se recorre esa proyección, se proyectan de vuelta los intervalos de celdas ocupadas y se restan de la línea. Puede quedar más de un trozo visible. Una línea en la envolvente que sale directamente del volumen termina la comprobación de inmediato. La trayectoria se calcula en coordenadas del plano y se vuelve a la rejilla fuente para leer las celdas. Se reutiliza el vector de intervalos.
4. El presupuesto por vista de recorte es de 131.072 unidades compartidas entre pasos, celdas e intervalos. Si se agota, la vista se declara parcial. El motor comparte 4.096 líneas, 4.096 caras y 16.384 instancias; se reservan recursos para los controles. La opción explícita de atravesar bloques conserva la rejilla completa, con `WorldDepth::ThroughWalls`. El modo normal conserva `WorldDepth::Tested` y el desplazamiento de profundidad hacia la cámara.

La habitación hueca de la prueba conserva 60 líneas interiores y 16 en las vistas frontales externas. Una cámara rodeada de bloques pendientes en un macizo no ve la caja artificial ni la envolvente trasera. La prueba de dos paredes comprueba cómo un obstáculo corta la línea lejana y cómo se vuelve a unir cuando la guía retira el obstáculo. La comparación de CPU y las limitaciones están en [validación de beta.2.1](validacion-0.9.9-beta.2.1.md).

**Alcance.** La prueba geométrica no lee el búfer de profundidad de la GPU. Un hueco de textura, una geometría parcial o un bloque real transparente pueden diferir del volumen de colisión. Las líneas que tapan otras formas parciales requieren verificación visual. Cambiar el color o la cámara no cambia el progreso. Un parche invalida los tramos de la sección afectada y de los vecinos que comparten el límite; la rejilla se actualiza localmente.

## Giros y contornos en 0.9.9-beta.2

### Coordenadas y estados

En beta.1 se podía girar la posición de una trampilla de abeto con los anillos y obtener «Giro vertical incompatible» incluso con una inversión X de 180°. La lista de propiedades que admitía inclinaciones descartaba `facing` y `half` antes de resolver el estado. El [SDK](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/host/block_states.rs) ofrece rotación horizontal y espejo. Se conservan esas operaciones en Y. Para X y Z, `clipboard::tilt_properties` transforma direcciones con la misma base de ejes con signo que `Pose::remap`.

- La trampilla tiene un plano cerrado (`half`) y uno abierto (lado opuesto a `facing`). Si los intercambia el giro, se invierte `open` para conservar la bisagra, salvo si está alimentada. Si ninguno queda horizontal se rechaza. Una trampilla norte, inferior, cerrada, girada X 180° pasa a sur, superior, cerrada.
- Se transforman ejes, frentes de seis direcciones compatibles y escaleras rectas representables. Al invertir la vertical se permutan mitades de losas, puertas y escaleras, lateralidad y conexiones compatibles. Se rechazan entre otros una losa vertical, un muro bajo invertido, propiedades desconocidas y una inclinación con entidades. Las reglas de orientación asistida de un clic siguen siendo independientes.
- `resolve_preview` valida la paleta para la vista y la guía. Al inclinar se exige que el SDK devuelva el mismo bloque con la cadena canónica propuesta. `bridge::start` repite la resolución en el servidor antes de construir `Task`. Los errores de transformación interrumpen toda la solicitud. Se mantienen las exclusiones de contenido de creativo. F8 desactiva las acciones afectadas y el HUD indica el primer error.

### Superficies y coste

Beta.1 unía aristas colineales pero retenía la rejilla interior completa. `Geometry::outline_mask` consulta seis vecinos, incluidos los de otras secciones, y reúne las caras cubiertas entre cubos pendientes de la misma entrada. Se conserva una arista si al menos una cara adyacente queda libre. Una capa aislada conserva las caras superior e inferior. Se preservan formas parciales, cambios de material y conflictos. Dentro de un volumen totalmente cubierto se dibuja una caja local de referencia. «A través de bloques» mantiene la rejilla completa.

`Cache::patch` invalida los tramos de la sección editada y de las colindantes si la celda toca un límite. Se conserva el índice espacial al girar si coincide la geometría; se rehacen los tramos orientados. Se mantiene la profundidad `WorldDepth::Tested` normal. [Horizon](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client-render/src/gfx/world_primitives.rs) compara profundidad sin escribirla para esas primitivas. Las superficies transparentes pueden dejar visibles líneas posteriores. No se lee la profundidad de la GPU.

Medianas de cinco ejecuciones por revisión en Codespaces. Cada par corresponde a `v0.9.9-beta.1` → `7699149` (cambio de Outline). Tiempos en **µs**, capacidad parcial en **bytes**.

| Bloques | Secciones | Tramos | Líneas enviables | Preparación | Giro Y | Cámara | Cambio de celda | Capacidad |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 23 | 1 | 53 → 53 | 53 → 53 | 36 → 38 | 45 → 33 | 1,446 → 1,461 | 23 → 24 | 35.040 → 22.752 |
| 13.824 | 8 | 1.875 → 288 | 1.875 → 288 | 16.923 → 1.703 | 16.847 → 1.614 | 40,936 → 8,280 | 4.853 → 383 | 3.660.416 → 302.720 |
| 300.000 | 98 | 16.463 → 920 | 8.192 → 920 | 374.808 → 19.084 | 377.484 → 17.982 | 197,406 → 37,651 | 13.854 → 718 | 12.175.488 → 938.816 |

Para reproducir, conservar los tres archivos históricos `dist/FinterLab-{prueba-23,cubo-24,300k}.schem` y el SDK enlazado. Ejecutar `python3 tools/outline_bench.py v0.9.9-beta.1 7699149`. El script añade la prueba en copias temporales. Usa CPU nativa optimizada, plantillas cúbicas incluso para el plano mixto, cámara sin recorte y cupo simulado de 8.192. El giro mide una preparación nueva sin guía. Cada recorrido mueve la cámara 64 veces, incluida la entrada al volumen, con cero reconstrucciones de la rejilla. Cambiar la primera celda invalidó una sección en cada caso. La capacidad suma rejilla y vectores de tramos y líneas; excluye tablas, asignador, planos y motor. Los tiempos pequeños variaron en ambas direcciones. La carga compartida del entorno afecta a los tiempos. No se midieron FPS, memoria total, WASM ni GPU.

### Referencia de 0.9.7-beta.2

Esa versión carecía de Smart Outline. Para comparar la rejilla de modelos se ejecutó el mismo `tools/render_bench.rs` en ambas revisiones, tres veces alternadas, con secciones de 16³. Mediana de las tres medianas, de `v0.9.7-beta.2` a 0.9.9-beta.2:

| Sólido | Preparación (µs) | Cámara (µs) | Instancias en ambas | Rejilla en ambas |
| --- | ---: | ---: | ---: | ---: |
| 24³ | 314 → 313 | 15,359 → 15,419 | 576 | 16.512 B |
| 100 × 30 × 100 | 6.732 → 6.817 | 105,147 → 108,192 | 3.000 | 349.984 B |

En la simulación de colocación de 300.000 bloques las dos revisiones procesaron 293 tandas con la rejilla preparada, cero secciones reconstruidas y 37.504 B de máscara. Actualizar y visitar pasó de 194,222 a 196,036 µs por tanda (percentil 95 de 276,946 a 320,478 µs). No se aprecia una mejora de esta ruta. Los FPS históricos comunicados para 0.9.7-beta.1 corresponden a otra versión y a una partida real.

## Colocación en creativo en beta.5.1

El contador de `Partial preview` indica el tamaño del plano importado. La vista puede agotar las instancias o las líneas compartidas. La comprobación de la pose admite las celdas fuera de la muestra cuando todas están contabilizadas. Las secciones pendientes y los errores de dibujo siguen impidiendo el inicio. La transferencia se construye con `Blueprint`, independientemente de los lotes visibles.

El modelo `minecraft:block/chiseled_bookshelf_inventory` muestra el frente vacío en una instancia, con el giro de `facing`. Las ranuras ocupadas se marcan como aproximación. Si el modelo no se resuelve, se intenta `bookshelf`, después `oak_planks` y finalmente el modelo de reserva. Cuando falta el color de mapa, la reserva genérica es gris y la vegetación con modelo recibe un verde de referencia. Las texturas que falten dentro de un modelo ya resuelto dependen del paquete activo.

El servidor valida cada entrada y excluye las incompatibles antes del recorrido. El estado canónico de la estantería se resuelve vacío con `block_state_id`, se compara con `block_state_string` y se aplica el giro. `LevelRef::set_block` puede devolver `Ok(false)` o `LevelWriteError::InvalidState`: solo se continúa en una colocación nueva si se relee el estado anterior. El índice de intentos avanza independientemente del número de escrituras confirmadas. Se compacta el historial en el mismo vector, sin retener rechazos.

El canal v9 descarta números de solicitud anteriores o repetidos y comprueba la continuidad de cada fragmento. Solo se conserva una respuesta que Horizon no pudo encolar, hasta 100 reintentos por `Backpressure`. Si se pierde el canal de progreso se intenta cancelar mientras sea reversible. Tras el envío, 600 ciclos de cliente sin confirmación ni avance cierran la vista y conservan la copia. Una pausa explícita por permisos espera el regreso del propietario. No se reenvía la edición.

## Reutilización del holograma en beta.5

La guía transparente reconstruía los lotes en cada vista porque las transiciones `Unknown` ↔ `Missing` cambian la opacidad sin alterar la geometría. Ahora `Guide::walk` incrementa `View::tint_revision` en esas transiciones. La clave del lote transparente incluye esa revisión. La vista sólida mantiene su opacidad. Los cambios de visibilidad o conflicto siguen pasando por `Prepared::patch`. Solo se reutilizan lotes completos y se vuelven a enviar en cada vista.

La posición entra en la clave de cámara; cambiar el giro, el reflejo o las dimensiones vuelve a preparar la transformación. Al borrar la estructura, `State::clear` libera los lotes y los buffers temporales. No se modifica la agrupación ni el reparto de recursos de beta.4.1.

## Smart Outline en beta.4.1

La Nightly `c666da0` reserva [4.096 líneas y 4.096 caras](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client-render/src/gfx/world_primitives.rs#L13) por vista. [`usage()`](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client/src/world_geometry.rs#L135-L145) contabiliza otros mods y ambos modos de profundidad. Las 16.384 instancias de modelos tienen su propio cupo. El envío de líneas es atómico: dividirlo en llamadas no aumenta el espacio.

En beta.4 la clave de cada arista incluía la celda longitudinal. Se evitaban duplicados superpuestos, pero cada bloque añadía segmentos aunque continuasen una recta. `Cache::stage` detenía la visita al superar las líneas libres, recortaba el lote y lo reutilizaba mientras no cambiara la vista. En Combinado, `outlines_partial` activaba el aviso del HUD aunque cupieran los modelos. La distancia ordenaba secciones bajo presión; el campo visual descartaba cajas exteriores. No hay un límite de distancia propio para contornos.

Ahora `Grid` comparte la preparación visible por cercanía y el recorte por cámara. Cada sección guarda tramos en coordenadas del plano, en unidades de 1/256. Un barrido de intervalos une aristas contiguas de igual prioridad y separa huecos, cambios de color y resaltados. Se aplica por sección y después entre secciones. `Cache::patch` invalida las secciones afectadas; el cambio de capa o de filtro cambia la selección. Mover la cámara sin cambiar las secciones visibles permite reutilizar los tramos y reaplicar el sesgo de profundidad.

Se reservan líneas, caras y rótulos del gizmo antes de enviar contornos. Para el excedente se usan [`WorldQuad`](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/host/draw.rs#L841-L849) sin textura. El ancho perpendicular se proyecta según la profundidad de cada extremo, la matriz y el tamaño físico de ventana, siguiendo el [shader de líneas](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-client-render/src/gfx/world_primitives.wgsl#L54-L100). Con reescalado del mundo puede variar ligeramente. Sin una proyección válida solo se usan líneas. No se consumen instancias del holograma.

Se conserva el presupuesto de preparación de 65.536 celdas; las secciones pendientes se incorporan en vistas sucesivas. También se acotan los segmentos temporales por sección y los tramos retenidos según las celdas y secciones visibles. Si todavía falta espacio, se priorizan la mira y la selección y se distribuyen tramos por zonas de 16 bloques, favoreciendo conflictos y tramos largos. El orden no rota entre fotogramas. Puede quedar detalle fuera en planos fragmentados. El aviso sigue reflejando las limitaciones de la vista, independientemente del progreso de la guía.

## Flujo por vista

1. `submit_custom_geometry` toma la posición de la vista y las matrices de la cámara extraída por Horizon. El recorte temprano usa las seis desigualdades de `projection × view`, con `0 ≤ z ≤ w`, coordenadas relativas en doble precisión y un margen de dos bloques para salientes. Si no coinciden las posiciones o las matrices no definen planos válidos, se omite ese recorte. Sin un rayo válido se suspenden los controles y la edición.
2. `render::prepare` resuelve una vez las rutas del pack para cada paleta y agrupa por `ModelRef`. Cada pieza tiene una tabla que traduce las 64 máscaras posibles a las caras locales tras aplicar pose y orientación. El sesgo de profundidad es una escala común respecto de la cámara: el origen se actualiza con el ojo y la parte lineal se prepara una vez. Así se mantienen los vértices compartidos.
3. `sections::Grid` guarda las superficies en coordenadas de origen. Las secciones regulares son de 16³, recortadas en los extremos. Las tiras muy finas agrupan celdas en el eje largo para limitar el coste de las cabeceras. Cada sección mixta usa un byte de clasificación por celda más un bit de presencia en la superficie. Las secciones vacías o totalmente enterradas pueden conservar solo los contadores.
4. La vista descarta las cajas exteriores al campo visual antes de preparar celdas. Si hace falta repartir trabajo o instancias, se ordenan por distancia al punto más próximo de la caja. La preparación cede al alcanzar 65.536 celdas, al terminar la sección en curso. En creativo la comprobación y la colocación esperan a que termine la parte visible. El total del archivo se valida al importar; el servidor comprueba por separado todos los destinos.
5. La máscara estática consulta los seis vecinos directamente en el plano, también al cruzar un límite de sección. Un vecino opaco completo cubre la cara; un vidrio completo solo cubre otro de la misma entrada. Las formas parciales se conservan y Horizon aplica la máscara únicamente a caras etiquetadas con `cull`. En sólido, para cubos opacos que ya llevan máscara, primero se comprueban direcciones comunes a la sección y después los casos que cruzan el ojo. Una pieza sin máscara sigue siendo candidata para instanciación por GPU.
6. `render::stage_frame` agrupa solo los modelos activos; reserva antes los bloques principales que sus detalles. Cuando coinciden cámara, origen, capa, opacidad y presupuestos, se pueden volver a enviar los lotes preparados. En la guía holográfica se actualiza el color incluso al pasar de «sin verificar» a «faltante». `/flab status` cuenta las entregas aceptadas por la API, que puede recortar copias adicionales.

## Controles proyectados en beta.2

La profundidad `d` es la componente Z negada del pivote en el espacio de la cámara. El radio de los anillos en bloques es `0,36 × d × (tamaño / 100) / |projection[5]|`. En perspectiva, `|projection[5]|` es la cotangente de la mitad del campo de visión vertical (`FOV / 2`). Al 100 %, un aro frontal ocupa aproximadamente el 36 % de la altura de la vista. Los anillos inclinados conservan su perspectiva. La medida es continua, sin escalones por distancia. Con una proyección inválida o el pivote a 0,05 bloques o menos de profundidad se suelta el control.

La misma escala ajusta flechas, puntas, marcas, etiquetas y el rayo de selección en torno al pivote. `WorldLine` expresa el grosor en píxeles: 3 para el aro y 5 para resaltar. El arrastre guarda la distancia inicial sobre el eje en bloques y calcula el desplazamiento en esas unidades. El giro mantiene el pivote al iniciar el arrastre. Los controles usan `WorldDepth::ThroughWalls`; solo se captura el botón central sobre un control activo.

## Colocación progresiva en beta.2

1. Tras validar una vista editable se inmoviliza la pose. El cliente usa una copia de los ajustes con recorte de cámara, caras internas, pruebas de caras posteriores del modo sólido y alfa 128/255. Conserva el sesgo de profundidad hacia la cámara. El modo del jugador se mantiene en memoria y en la configuración de Horizon.
2. El servidor integrado comprueba propietario, modo creativo, jugadores, dimensión y destinos. En la revisión previa se excluyen los bloques idénticos, protegidos y fuera de altura. El número de escrituras necesarias se conoce al terminar esta fase. La barra cambia entonces de **Comprobando** a **Colocando**. Un bloque cuenta al confirmar su estado tras la escritura y comprobar sus datos. Una omisión de contenido o entidad se comunica en el resumen.
3. El canal tipado `finterlab:arch` v9 transmite fase, secuencia, contadores e índices de origen por tanda. Una escritura simple cuesta cuatro unidades de un presupuesto de 4.096 por paso; el contenido de los bloques cuesta más. Hasta 4.096 exclusiones caben en un mensaje al cliente. El cliente valida dimensión, operación, pose, orden, límites e índices antes de aplicar el lote. Si Horizon rechaza el envío por cola llena, el servidor conserva un único mensaje y lo reintenta en un ciclo posterior.
4. Se marca un bit por celda retirada. La rejilla de 16³ actualiza esa celda y sus vecinos aún presentes, incluso al cruzar secciones. Una sección diferida consulta la máscara al prepararse. Se invalida el lote de instancias visible al cambiar la geometría y se reutilizan sus vectores. Las vistas normales y Survival disponen de rutas de clasificación separadas para evitar consultas a la máscara temporal.
5. El éxito libera la vista y conserva la copia y el historial. `/flab cancel` descarta una transferencia parcial o revierte escrituras por tandas, siempre que no se hayan creado entidades. Durante la restauración se oculta el holograma. Una cancelación o un error descarta la rejilla modificada y permite reconstruir la vista editable. Si el estado actual difiere del último escrito se conserva el cambio ajeno y se notifica una restauración incompleta. La transacción reside en memoria: salir del mundo durante la operación puede dejar cambios parciales.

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
- [Grosor de líneas](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/client/world_draw.rs#L15-L34) y [envío, capacidad y errores del canal](https://github.com/horizon-rust/horizon/blob/c666da0/crates/horizon-mod-vocab/src/payload.rs#L120-L184). La aceptación local de un mensaje solo confirma que se encoló.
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

### Comparación en Codespaces · beta.1 y beta.2

Mismo compilador y opciones, cinco ejecuciones por versión alternadas en el mismo entorno, fuentes de `v0.9.7-beta.1` y `00e6013`. Medianas de las preparaciones y visitas de cada ejecución; vista sólida frontal:

| Escenario | Preparación beta.1 → beta.2 | Visita con movimiento beta.1 → beta.2 | Instancias en ambas |
| --- | ---: | ---: | ---: |
| 24³ | 0,299 → 0,311 ms | 15,75 → 15,30 µs | 576 |
| 100 × 30 × 100 | 6,603 → 6,801 ms | 106,82 → 105,35 µs | 3.000 |
| 128³ | 52,301 → 55,966 ms | 153,05 → 150,24 µs | 16.384 |

La preparación en frío de estos volúmenes tardó algo más. Con la rejilla ya preparada, las medianas de visita fueron similares. El banco de colocación aplica 293 tandas al plano de 300.000 bloques. `patch_visit_ns` incluye marcar la máscara, calcular posiciones locales, parchear y seleccionar geometría. La mediana fue 194,62 µs y la mediana de los p95 fue 290,08 µs. Se verificó el recuento pendiente en cada tanda y cero reconstrucciones completas de sección con esa cámara. La máscara ocupa 37.504 bytes, además del vector reutilizable de coordenadas y de la caché normal. Quedan fuera el canal, el servidor, el dibujo de modelos, WASM y los tiempos de GPU.
