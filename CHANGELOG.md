# Cambios de FinterLab

Las versiones publicadas y sus archivos están en [GitHub Releases](https://github.com/Ignncc/FinterLab/releases).

## [0.9.9-beta.4.2 — Horizon Nightly del 1 de enero](docs/0.9.9-beta.4.2.md) · Candidata

- Compilador y SDK fijados a `0632bb9` para Minecraft 26.4.1.
- 64 modelos adicionales y 135 rotaciones con bloqueo UV para los 25 bloques nuevos de 26.4.

## [0.9.9-beta.4.1 — Vista previa e importación](docs/0.9.9-beta.4.1.md) · Candidata

- Escenas contiguas en Builds y Proyecto, ordenadas según la cámara. Las miniaturas grandes indican cuándo se agrupan celdas.
- Figuras de referencia en la miniatura para 67 estados de muros y plantas sin caras en los modelos de 26.3.
- Desglose de datos que no se copian al importar. Se reconocen soportes de pociones vacíos y tiempos residuales de hornos inactivos.

## [0.9.9-beta.4 — Hologramas](docs/0.9.9-beta.4.md) · Candidata

- Catálogo de modelos de 26.3, variantes y modelos compuestos por estado. Losas, escaleras y estantes usan el paquete activo.
- Siluetas de bloques especiales, reservas por colisión y marcadores de estados desconocidos en la vista previa. Sin cambios de Nightly ni permisos.

## [0.9.9-beta.3 — Interface Polish](docs/0.9.9-beta.3.md) · Candidata

- Recuadros más oscuros para General, Supervivencia y Creativo en Controles, con agrupación de las filas visibles al filtrar y desplazar.
- El mismo fondo distingue las acciones contextuales de Construcción, Proyecto, Guía y capas y el selector del modo Smart Outline. Se preservan las posiciones y las zonas de clic.
- Sin cambios de HUD, materiales, render 3D, permisos, dependencias ni Nightly. La compatibilidad de bloques se reserva para beta.4.

## [0.9.9-beta.2.1 — Interface Overhaul & Outline Fixes](docs/0.9.9-beta.2.1.md) · 30 de diciembre de 2026

- F8 abre Builds. Ventana oscura de tamaño constante, barra configurable, campos numéricos con arrastre y teclado, RGB/hexadecimal y ayudas junto al puntero.
- HUD horizontal con atajos efectivos, posición, escalas, fondo y datos independientes. Controles se genera desde el registro y permite buscar, borrar o restaurar una asignación.
- Materiales comienza en A–Z si no hay una preferencia guardada. Guía y capas permite editar las coordenadas, girar por ejes y alternar los modelos y las líneas por separado.
- Outline comparte las máscaras de caras, conserva normales, elimina aristas posteriores y recorta tramos ocultos por celdas completas. Se retira la caja artificial de la cámara interior.

## [0.9.9-beta.2 — Vanilla UI & Rendering Fixes](docs/0.9.9-beta.2.md) · 30 de diciembre de 2026

- Classic Vanilla: botones de Horizon, ranuras e iconos del paquete activo, ocho apartados y deslizadores. Las ayudas ES/EN se ajustan a la ventana y evitan el control señalado.
- Los anillos y los comandos comparten la transformación de estados. Se admiten inclinaciones representables, incluida la inversión de `spruce_trapdoor`. Un estado imposible bloquea la colocación y la guía con diagnóstico.
- Smart Outline elimina aristas interiores entre cubos pendientes iguales y actualiza las secciones afectadas. La opción de atravesar conserva la rejilla interior.
- Controles distingue duplicados internos, teclas de depuración y conflictos externos. Se conservan las asignaciones del usuario, la API 0.2 y el único permiso `registries`.

## [0.9.9-beta.1 — Interface & Experience](docs/0.9.9-beta.1.md) · 29 de diciembre de 2026

- F8 adopta Classic Dark, ocho apartados, ayuda contextual ES/EN, escalado y confirmación al retirar o sustituir una guía.
- Proyecto distingue aciertos, faltantes, errores y celdas sin revisar. Builds incorpora recientes, orden por bloques y miniaturas a demanda.
- Guía y capas reúne transformación, renderizado y Smart Outline. Sólido es el valor inicial si no hay una elección guardada. Nuevo filtro de contornos pendientes.
- Construcción separa Smart Building de las operaciones creativas. Materiales muestra las unidades que faltan y su desglose exacto en stacks y sueltos, con cinco filtros y cinco órdenes.
- HUD configurable y arrastrable en la vista previa, controles por combinación, restauración y preferencias de idioma y avisos. Se mantiene Horizon `c666da0`, API 0.2.

## [0.9.8 — Smart Building Update](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8) · Estable · 29 de diciembre de 2026

Esta versión consolida la serie 0.9.8 hasta `v0.9.8-beta.5.1`, confirmada por el usuario en Minecraft. Conserva el código, los recursos, la configuración y los permisos de esa base. Compatibilidad: Horizon Nightly `c666da0`, API 0.2, WASM.

- **Smart Placement:** una acción por pulsación, con apoyo real, alcance y comprobación posterior del mundo.
- **Smart Inventory:** selección de material en barra y reposición opcional desde la mochila con intercambio verificado.
- **Automatic Block Orientation:** eje, dirección o mitad en familias compatibles, con ayuda visual y elección permisiva o estricta para casos manuales.
- **Smart Outline:** vistas Holograma, Outline y Combinado, colores por estado, resaltado y avance de capa opcional.
- **Smart Materials:** progreso y existencias por plano o capa, pilas, búsqueda, filtros y exportación TSV.
- **Outline Rendering Fix:** agrupación de aristas entre secciones y reparto de recursos de dibujo con los controles.
- **Stability & Optimization:** verificación de intercambios cancelados, recuento de materiales reutilizables y reutilización de lecturas y lotes.
- **Structure Placement Fix:** exclusión individual de estados incompatibles, estantería cincelada vacía y orientada, respuestas con reintentos limitados, resumen e historial de cambios confirmados.

[Descarga y límites](docs/0.9.8.md) · [Tutorial en español](docs/tutorial-es.md) · [English tutorial](docs/tutorial-en.md)

## 0.9.8-beta.5.1 — Structure Placement Fix

- Creativo revisa cada estado de la paleta por separado. Una entrada incompatible o un rechazo de Horizon con destino intacto permite continuar. El resumen distingue colocados, omitidos y rechazados.
- La estantería cincelada conserva su orientación y se coloca vacía. El holograma solicita su modelo de inventario al paquete activo. Hay alternativas para modelos y colores ausentes.
- Se descartan solicitudes duplicadas y fragmentos atrasados. Se limita el reintento de respuestas por cola llena. El progreso de la colocación se muestra en el HUD.
- El historial conserva las escrituras verificadas de todas las tandas en un paso y respeta las modificaciones posteriores. [Límites y prueba manual](docs/0.9.8-beta.5.1.md).

## 0.9.8-beta.5 — Stability & Optimization

- Al desactivar Smart se cancela el uso, se conserva la verificación de un intercambio enviado y se ignoran repeticiones de la misma pulsación. Una comprobación previa obsoleta puede ceder el turno a la nueva.
- Se omiten pilas modificadas y se vuelve a revisar la barra antes del intercambio. F8 deja en blanco los datos de inventario del TSV si el resultado es incierto.
- Materiales distingue las uniones incorrectas de cofres y el exceso de losas. El progreso de celdas se actualiza aunque no cambien los ingredientes.
- Una lectura por celda en el recorrido de la guía. Reutilización de lotes del holograma con actualización de opacidad al cambiar la verificación. Se conserva Smart Outline de beta.4.1. [Límites y prueba manual](docs/0.9.8-beta.5.md).

## 0.9.8-beta.4.1 — Outline Rendering Fix

- Smart Outline reúne aristas contiguas por estilo, comparte los bordes entre secciones y conserva la geometría de secciones sin cambios.
- Si se agotan las líneas, utiliza caras libres orientadas a cámara. Reserva primero los controles y reparte el detalle restante por zonas. [Resultados, límites y guía de pruebas](docs/0.9.8-beta.4.1.md).

## 0.9.8-beta.4 — Smart Materials Update

- Materiales en F8: total, colocado, pendiente, disponible y faltante por objeto, progreso, límites de pila del registro, nombres localizados e iconos del paquete.
- Actualización incremental desde el verificador y lectura de las 36 ranuras al consultar la lista. La reposición conserva el último recuento hasta que termine el intercambio.
- Filtros, orden, búsqueda y alcance persistentes; exportación TSV. [Casos especiales y cinco preguntas](docs/0.9.8-beta.4.md).

## 0.9.8-beta.3.2 — Special Blocks Fix

- F8 y holograma: cofre cerrado con textura del paquete y modelo de bloque del atril.
- Smart Placement propone el frente de atriles y cofres normales individuales. Revisa los laterales antes de intercambiar y al colocar. Las conexiones se dejan al juego en permisiva. [Límites y prueba en Minecraft](docs/0.9.8-beta.3.2.md).

## 0.9.8-beta.3.1 — Smart Outline Improvements

- Combinado es la vista inicial en supervivencia. Creativo conserva Holograma. Las preferencias guardadas tienen prioridad en ambos modos.
- [Comprobación con el plano universal](docs/0.9.8-beta.3.1.md): modelos y líneas de la guía se retiran juntos al verificar un bloque y se recuperan al detectar que falta.

## 0.9.8-beta.3 — Smart Outline Update

- Contornos por estado verificado, plantillas de aristas por paleta y actualización de las secciones afectadas. Outline inicial en supervivencia y Holograma en creativo; Combinado muestra ambos.
- **O** reasignable y ajustes bilingües persistentes en **F8 → Render 3D → Smart Outline**. Progreso de la capa y avance automático opcional.
- [Plano universal de 16 bloques](ci/plan/FinterLab-Test.schem) para las siguientes betas. [Límites y cinco preguntas](docs/0.9.8-beta.3.md).

## 0.9.8-beta.2.1 — Automatic Block Orientation

- El servidor integrado propone eje, dirección y mitad en el uso real del jugador mediante `BlockPart::state_for_placement`. La orientación de la mirada deja de bloquear las familias admitidas.
- Confirmación previa, revisión de la mira y del material antes del único uso, y comprobación de la propuesta antes de colocar. Se mantiene la relectura para el progreso.
- F8 guarda la política permisiva (inicial) o estricta para casos manuales. [Compatibilidad, límites y diez pruebas](docs/0.9.8-beta.2.1.md).

## 0.9.8-beta.2 — Block Orientation Update

- Se compara la cara real y la mirada del jugador con la paleta orientada de la guía. Antes de intercambiar y de usar se comprueban eje, dirección y mitad según la familia. Los casos sin regla segura quedan para colocación manual.
- Dos ajustes persistentes en F8 → Plano actual → Ajustes Smart: orientación automática y ayuda visual. Indicaciones en español e inglés. Se conservan J, F8, el intercambio verificado y el presupuesto de 192 lecturas.
- La guía reconoce también discrepancias de `orientation` y `vertical_direction`. Las conexiones de vecinos siguen a cargo del juego.
- [Tabla de compatibilidad, plano de 16 bloques y pruebas manuales](docs/0.9.8-beta.2.md). Faltantes, consumo, rechazos y reconexión siguen pendientes en Minecraft.

## 0.9.8-beta.1.1 — Smart Placement Fix & Inventory Update

- J sustituye a K por defecto para evitar el control de shaders de Horizon Extras. Se conservan reasignaciones. Interruptor directo en F8 → Plano actual y ajuste independiente de la tecla.
- Reposición de la barra desde la mochila mediante un único intercambio oficial entre ranuras. Se verifica el estado en cliente y servidor antes del uso. Destino 1–9 (9 por defecto), opción Manual y protección de herramientas y pilas especiales.
- Seguimiento de hasta ocho celdas distintas sin la espera global de beta.1. Se mantienen 192 lecturas por ciclo, una acción por pulsación y un solo intercambio en curso. Los avisos muestran coordenadas y se retiran al cambiar de objetivo.
- [Límites y pruebas manuales](docs/0.9.8-beta.1.1.md). La orientación automática continúa pendiente.

## 0.9.8-beta.1 — Smart Placement Update

- Colocación asistida opcional en supervivencia local. Con la guía fijada, **K** o **F8 → Plano actual → Construcción**. Preferencia persistente, atajo configurable y textos en español e inglés.
- Se utiliza la cara alcanzada por la mira para buscar la celda adyacente en la capa visible. Selección automática entre nueve ranuras y avisos de mochila o falta de material. Una interacción por pulsación, sin intercambios de inventario.
- Verificación prioritaria del destino dentro del límite de 192 lecturas. El envío no suma progreso. El HUD distingue espera, falta de confirmación y discrepancias. La colocación depende del apoyo real y de las reglas del juego.
- [Límites y cuestionario](docs/0.9.8-beta.1.md). Base: 0.9.7-beta.2, aún pendiente de validación manual.

## 0.9.7-beta.2 — Gizmo & Placement Update

- Flechas, anillos, etiquetas y detección del cursor ajustados a la cámara activa y al FOV. Tamaño configurable desde F8 entre 60 y 140 %.
- Holograma temporal de colocación en creativo. Se retiran por tandas las celdas excluidas y las que confirma el servidor. La caché actualiza las superficies expuestas y conserva el recorte de la vista sólida.
- Indicador por fase con porcentaje, recuentos y avisos de error. `/flab status` muestra el progreso y `/flab cancel` solicita una restauración por tandas antes de crear entidades.
- [Resultados automatizados, limitaciones y cuestionario de beta.2](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.2).

## 0.9.7-beta.1 — Rendering & Performance Update

- Validación posterior del usuario en Minecraft: 15 pruebas superadas sin errores detectados. Con un plano de 300.000 bloques midió 9–12 FPS en la versión anterior y 55–60 FPS en beta.1.

- Vista sólida inicial y alternativa holográfica. Ajustes persistentes en F8 en español e inglés; controles independientes de caras internas, recorte por cámara e intensidad del holograma.
- Caché de superficies por secciones de 16³, creación progresiva según la cámara, máscaras locales y preservación de formas parciales. Se reutilizan las superficies al trasladar o girar el plano si la clasificación de materiales se conserva.
- Lotes por modelo, reutilización de buffers y de entregas idénticas. El diagnóstico muestra instancias, lotes, lados enmascarados y secciones.
- Guía de supervivencia: cambios locales en la celda y sus vecinos, caché separada para la capa activa y contorno dorado para el error actual en sólido. Se conservan Inicio, el botón Todas las capas y los controles de edición en creativo.
- [Verificaciones, límites de la Nightly c666da0 y pruebas manuales](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.1).

## 0.9.6-beta.4 · Todas las capas

- Inicio configurable para volver a la guía completa en supervivencia. El botón existente de F8 y el HUD reflejan la tecla. Los conflictos registrados desactivan el atajo y muestran un aviso.
- Traducción al inglés de la ayuda, biblioteca, captura, recuperación, importación, edición en creativo, Controles y ajuste de intensidad.
- Validación de paletas sin entradas utilizables y avisos distintos para una región excesiva y un conjunto demasiado disperso. Se comprueba el tamaño del archivo de recuperación antes y después de leer.
- Regresiones de progreso, reanudación, conflictos, regiones y celdas omitidas. La investigación sobre el aire explícito se recoge en `wiki.md`. La guía sigue sin marcar terreno sobrante.

## 0.9.6-beta.3 · Regiones de Litematica

- Comprobación de la estructura de la paleta y de la longitud de `BlockStates` antes de reservar memoria para la vista conjunta. Las regiones incompletas descartadas dejan de desplazar las válidas o aumentar el volumen calculado.
- Pruebas con coordenadas extremas, tamaños negativos, regiones incompletas y regiones válidas separadas por 40 millones de bloques. Se mantienen los límites de volumen. Al reimportar, revisa el origen si se omitieron regiones.
- El usuario confirmó que las diez pruebas manuales de beta.3 en Horizon pasaron sin errores.

## 0.9.6-beta.2 · Guía bilingüe

- HUD, pistas de construcción, estado, navegación de errores y avisos de importación en español e inglés. La elección del idioma se actualiza al recuperar los controles del mundo, abrir F8 o ejecutar un comando.
- El HUD refleja el atajo de movimiento, nombra los errores y conserva las coordenadas completas al acortar las pistas si caben. Se reducen las mediciones de texto en líneas largas.
- Ejercicio reproducible de 23 bloques y pruebas de cambio de idioma, teclas reasignadas y recorte de texto Unicode. Pendiente de verificación visual en Horizon.

## 0.9.6-beta.1 · Interfaz

- Orden por nombre, tamaño o formato. Índice de resultados reutilizable entre fotogramas y selección conservada al reordenar.
- Avisos para atajos de FinterLab duplicados y F8 reservado. Controles y confirmación de F8 en español e inglés según el idioma aplicado de Horizon. Traducción parcial.

## 0.9.5-beta.1 · Supervivencia

- Navegación en F8 y `/flab error next|prev|auto`, selección dorada y comprobación prioritaria del error elegido dentro del presupuesto de lectura.
- Persistencia de avisos de importación, visibles con `/flab status` en la guía fijada. Se conserva la lectura de guías antiguas.
- Cálculo del tamaño antes de serializar. Límites para registros, capturas y transferencias incompletas. Pruebas de historial con vagonetas modificadas y de respuestas de captura atrasadas.
- Verificación automática en Actions con Alpha, 300.000 bloques y entradas dañadas.

## 0.9.4-beta.1 · Hologramas y guía

- Modelos de puertas según orientación, mitad, apertura y bisagra. Indicadores orientados de marcos y cuadros. Ocultación de caras compartidas por vidrio idéntico en la vista libre.
- Reutilización de la cuadrícula original sin giro ni reflejo, y presupuesto de líneas compartido con otros mods.
- Material u orientación encontrados en el aviso de error. Descuento incremental de cantidades parciales y filtro de faltantes con búsqueda en materiales.

## 0.9.3-beta.1 · Compatibilidad

- Apertura parcial de Sponge v1–3, Litematica y MCEdit Alpha. Lectura de UTF-8 modificado de Java. Adaptación de estados con la versión de datos de cada región.
- Avisos por elementos omitidos. Validación del tamaño de la cuadrícula, GZIP, índices de paleta y transferencias. El servidor mantiene sus comprobaciones de edición.
- Nombres literales de cofres, pilas simples de vagonetas y captura de cuadros y marcos en creativo local. El historial compara las ranuras antes de retirar una vagoneta.
- Caras ocultas según la transformación final y prioridad de conflictos por cercanía. Ajustes de iconos y recuento de cabezas de pared.
- El empaquetado de Actions toma la versión del manifiesto comprobado.

## 0.9.2 · Entidades

- Tocadiscos vacío, cuadros, marcos con objetos simples y vagonetas de cofre o tolva vacías desde archivo. [Validaciones históricas](wiki.md).

## 0.9.1 · Decoración

- Fogatas, vasijas y tratamiento de metadatos de bloques no portátiles.

## 0.9.0 · Reanudación

- Persistencia de guías por mundo y dimensión, conexiones en el holograma y control de opacidad.
