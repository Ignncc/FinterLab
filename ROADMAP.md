# FinterLab hacia 1.0.0

Objetivo: construcción manual asistida en supervivencia. El servidor integrado conserva las operaciones de creativo y su historial. SDK de Horizon fijado en `c666da0`. Una prueba automatizada no valida la escena, la interacción ni la persistencia real del mundo.

**Versión estable: [0.9.8 — Smart Building Update](docs/0.9.8.md).** [Validación y publicación](DEVELOPMENT_STATUS.md) · [Tutorial ES](docs/tutorial-es.md) · [Tutorial EN](docs/tutorial-en.md).

## 0.9.9 · Interface & Experience

[Beta.1](docs/0.9.9-beta.1.md): navegación lateral, gestión de planos, lectura de progreso, materiales, atajos y HUD.

[Beta.2](docs/0.9.9-beta.2.md): giros compatibles, contornos de superficie, ayudas y conflictos de teclas. El usuario rechazó Classic Vanilla e informó de problemas de tamaño, posición de ayudas y visibilidad interior.

[Beta.2.1](docs/0.9.9-beta.2.1.md): interfaz técnica de tamaño constante, HUD horizontal, gestión de atajos y recorte de contornos para la cámara activa. [Matriz y comparación](docs/validacion-0.9.9-beta.2.1.md). El usuario confirmó que funciona correctamente y pidió recuadros más oscuros en las secciones de modo de juego.

[Beta.3 · Interface Polish](docs/0.9.9-beta.3.md): candidata centrada en agrupación visual; mantener atajos, navegación, HUD, materiales y geometría existente. [Actions correcta](https://github.com/Ignncc/FinterLab/actions/runs/52813416427); artefacto verificado. Validación del cliente y publicación en Releases pendientes.

**Beta.4 · Universal Block Rendering (planificada):** auditar el acceso del SDK a los modelos y estados reales, detectar cubos genéricos y geometría ausente (atriles, cofres, bloques conectados, puertas, trampillas, escaleras, losas, transparentes y entidades de bloque). Compartir la resolución entre holograma, Outline y vista previa cuando la API lo permita; preservar máscaras, conexiones y límites. No prometer un modelo universal hasta comprobar el SDK fijado.

**Beta.5:** compatibilidad, estabilidad y correcciones finales. **RC.1:** regresión completa y evaluación en Horizon. **0.9.9:** publicación estable solo tras autorización.

## 0.9.8 · Smart Building

La estable conserva las funciones, correcciones y ajustes de la serie. **Placement Restriction queda descartado**. La opción Estricta forma parte de la orientación asistida y solo se aplica a los intentos correspondientes.

| Versión | Alcance y validación |
| --- | --- |
| beta.1 · Smart Placement | Mira y apoyo reales, selección en barra, uso voluntario y relectura. Validación parcial: fallo de activación y fricción al trasladar materiales manualmente. |
| beta.1.1 · Smart Placement Fix & Inventory | Informe de 20 pruebas: 15 correctas, 0 fallidas, 4 sin probar, 1 omitida. J y F8 funcionan. Pendientes en Minecraft: faltantes, consumo exacto, rechazos y reconexión. |
| beta.2 · Block Orientation | [Reglas de cara y mirada](docs/0.9.8-beta.2.md). El usuario observó bloqueos incómodos al orientar. |
| beta.2.1 · Automatic Block Orientation | [Propuesta del servidor durante el uso real](docs/0.9.8-beta.2.1.md) y política permisiva o estricta. Función validada por el usuario. |
| beta.3 · Smart Outline | [Implementado](docs/0.9.8-beta.3.md): contornos por estado, tres modos, O y ajustes en F8. Parches locales, progreso y avance de capa opcional. |
| beta.3.1 · Smart Outline Improvements | [Combinado inicial en supervivencia](docs/0.9.8-beta.3.1.md). El usuario confirma Smart Outline y comunica problemas con cofre y atril. |
| beta.3.2 · Special Blocks Fix | [Vista previa y orientación del atril y cofre individual](docs/0.9.8-beta.3.2.md). Validada manualmente por el usuario. |
| beta.4 · Smart Materials | [Materiales por objeto](docs/0.9.8-beta.4.md), progreso, pilas, inventario, iconos, filtros, orden y TSV. El usuario confirma 5/5 pruebas. |
| beta.4.1 · Outline Rendering Fix | [Agrupación de aristas y reparto por zonas](docs/0.9.8-beta.4.1.md). El usuario confirmó en Minecraft que se resolvió el recorte observado. |
| beta.5 · Stability & Optimization | [Integración y pruebas dirigidas](docs/0.9.8-beta.5.md) de la asistencia, la guía, los materiales y la caché del holograma. |
| beta.5.1 · Structure Placement Fix | [Colocación en creativo](docs/0.9.8-beta.5.1.md), rechazos por estado, estantería cincelada, resumen e historial. Funcionamiento confirmado por el usuario en Minecraft, sin desglose individual. |
| 0.9.8 · Smart Building Update | Consolidación de beta.5.1 con la misma implementación, documentación bilingüe y paquete estable para `c666da0`. |

El usuario confirma Smart Placement, Smart Inventory, Automatic Block Orientation, Smart Outline, Smart Materials y la corrección de beta.4.1. Los informes parciales anteriores conservan sus resultados originales.

**Propuestas sin iniciar:** estudiar la orientación de puertas, camas, cofres dobles o trampa, losas dobles, pistones extendidos y estados dependientes de vecinos o señales sin sustituir las comprobaciones de Horizon. Reservar la auditoría, las pruebas exhaustivas y la optimización profunda para 0.9.9 y la candidata de 1.0.0.

## Etapas anteriores y horizonte de 1.0

| Etapa | Implementado | Pendiente para cerrar la etapa |
| --- | --- | --- |
| 0.9.3 · Compatibilidad | Importación parcial y avisos, Sponge v1–3, subconjunto Alpha, versiones por región, cofres con nombre, inventarios simples de vagonetas y captura de cuadros y marcos en creativo local. Desde 0.9.6-beta.3 se comprueban las tablas de bloques de Litematica antes de calcular el volumen conjunto. | Probar archivos reales del usuario, captura, colocación y cambios de inventario en Horizon. Ampliar traducción de identificadores antiguos. |
| 0.9.4 · Renderizado | Máscaras locales, conexiones existentes de vallas, muros y paneles, puertas, vidrio, indicadores de orientación, control de líneas y reutilización sin giro. | Validar recursos de puertas, escaleras, trampillas, transparencia, profundidad y anillos. Medir FPS, CPU, GPU y memoria con planos grandes. Los indicadores no reproducen las entidades completas. |
| 0.9.5 · Supervivencia | Comparación incremental, material y orientación encontrados, progreso por capa, inventario, cantidades parciales y excesivas, búsqueda y filtro de faltantes. Navegación manual entre errores y avisos persistentes. | Antes de proponer avisos de terreno sobrante en huecos, distinguir aire explícito, omisiones y espacios entre regiones. Verificar recuperación tras cierres. |
| 0.9.6 · Interfaz | Miniatura 3D, orden, búsqueda, avisos de atajos, controles F8, HUD y guía bilingüe. Beta.4 añade Inicio configurable, ayuda, avisos de creativo y diagnósticos en inglés. | Comprobar teclas y recursos de idioma con Horizon, accesibilidad y texto truncado con fuentes reales a escala pequeña. |
| 0.9.7-beta.1 · Renderizado | Secciones de 16³, recorte de caras y cámara, caché, lotes por modelo y ajustes visuales persistentes. 15 pruebas manuales superadas por el usuario. | Mantener como referencia de rendimiento y comportamiento. Faltan mediciones comparables de RAM y VRAM. |
| 0.9.7-beta.2 · Gizmo y colocación | Tamaño proyectado y selección proporcional, holograma progresivo, progreso del servidor y cancelación con restauración. Publicada y verificada en Actions. | Probar en Minecraft las tres cámaras, FOV, sincronización, cancelación, historial y rendimiento con 300.000 bloques. Comprobar que la guía y los ajustes se conservan. |
| 1.0.0 · Estable | Comprobación de paquete y suites de regresión en CI. | Auditoría de código, dependencias, historial, estabilidad, recuperación y rendimiento. Documentación definitiva y autorización expresa antes de publicar. |

## Decisiones y límites

- [Renderizado](docs/rendering.md): comparar el coste de preparación y el de mover la cámara por separado. La máscara temporal de colocación se aplica por tanda y se actualizan los vecinos. Antes de cambiar el tamaño de sección o los recortes, medir también planos dispersos y capas.
- El importador conserva estados y datos tipados. No reenvía NBT opaco, eventos, enlaces del mundo, pasajeros ni componentes ejecutables. La lectura deja intacto el archivo de entrada. La exportación es parcial si hubo avisos.
- La representación densa todavía necesita memoria proporcional al volumen envolvente. Los presupuestos de NBT, celdas, transferencia y dibujo están documentados en el [README](README.md). Queda evaluar almacenamiento por secciones para planos muy dispersos y reducir el trabajo síncrono de lectura.
- Las guías previas siguen siendo legibles. El progreso se vuelve a calcular con los bloques cargados. La copia desde el mundo excluye bloques contenedores y vagonetas con inventario.

## Comprobaciones en Horizon

El [ejercicio de la estable](docs/tutorial-es.md) usa `FinterLab-Test.schem` de 16 bloques, con 12 en la capa inferior y 4 en la superior.

### Regresiones adicionales de versiones anteriores (reservadas para auditoría)

El usuario completó las diez pruebas de 0.9.6-beta.3 sin errores. Al tocar controles o recuperación, comprobar también Inicio, el botón Todas las capas y el comando, la reasignación y los conflictos, la reanudación en vista completa y los textos en ambos idiomas.

1. Abrir una copia de un mundo local. Comparar un `.litematic` de varias regiones, un `.schem` y un `.schematic` Alpha con los originales. Revisar avisos, medidas y orientación en F8 y `/flab status`.
2. En creativo, copiar una pared con cuadros y marcos. Girar, reflejar, colocar, deshacer y rehacer. Comprobar que los originales siguen intactos.
3. Colocar cofres con nombre y vagonetas cargadas desde archivo. Verificar ranuras, nombres y ausencia de duplicados tras deshacer y rehacer. Cambiar una pila y comprobar que deshacer protege el cambio.
4. Revisar vidrio, puertas, esquinas, controles y opacidad. En supervivencia, colocar un tronco mal orientado y una cantidad parcial de velas. Revisar avisos, búsqueda, filtro y reanudación tras reconectar.
5. Recorrer dos errores de la misma capa con F8. Corregir el seleccionado y comprobar el retorno a la prioridad por cercanía. Reabrir el mundo y comparar los avisos de `/flab status` con los de la importación.
6. Ordenar y filtrar archivos de varios tamaños, comprobar el archivo seleccionado y probar un atajo duplicado. Abrir F8 en español e inglés, incluidas la vista de materiales y la confirmación de creativo.
7. Reasignar Mover, volver al mundo, cambiar el idioma y revisar la tecla en el HUD. Con el ejercicio de 23 bloques, contrastar las coordenadas del HUD con `/flab status` a varias escalas y verificar el paso de 21/23 a 23/23.
