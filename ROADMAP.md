# FinterLab hacia 1.0.0

Objetivo: construcción manual asistida en supervivencia. El servidor integrado conserva las operaciones de creativo y su historial. SDK de Horizon fijado en `c666da0`. Una prueba automatizada no valida la escena, la interacción ni la persistencia real del mundo.

| Etapa | Implementado | Pendiente para cerrar la etapa |
| --- | --- | --- |
| 0.9.3 · Compatibilidad | Importación parcial y avisos, Sponge v1–3, subconjunto Alpha, versiones por región, cofres con nombre, inventarios simples de vagonetas y captura de cuadros y marcos en creativo local. Desde 0.9.6-beta.3 se comprueban las tablas de bloques de Litematica antes de calcular el volumen conjunto. | Probar archivos reales del usuario, captura, colocación y cambios de inventario en Horizon. Ampliar traducción de identificadores antiguos. |
| 0.9.4 · Renderizado | Máscaras locales, conexiones existentes de vallas, muros y paneles, puertas, vidrio, indicadores de orientación, control de líneas y reutilización sin giro. | Validar recursos de puertas, escaleras, trampillas, transparencia, profundidad y anillos. Medir FPS, CPU, GPU y memoria con planos grandes. Los indicadores no reproducen las entidades completas. |
| 0.9.5 · Supervivencia | Comparación incremental, material y orientación encontrados, progreso por capa, inventario, cantidades parciales, búsqueda y filtro de faltantes. Navegación manual entre errores y avisos persistentes. | Detección de sobrantes con cobertura explícita: distinguir aire intencional, elementos omitidos y huecos entre regiones antes de marcar terreno. Verificar recuperación tras cierres. |
| 0.9.6 · Interfaz | Miniatura 3D, orden, búsqueda, avisos de atajos, controles F8, HUD y guía bilingüe. Beta.4 añade Inicio configurable, ayuda, avisos de creativo y diagnósticos en inglés. | Comprobar teclas y recursos de idioma con Horizon, accesibilidad y texto truncado con fuentes reales a escala pequeña. |
| 1.0.0 · Estable | Comprobación de paquete y suites de regresión en CI. | Auditoría de código, dependencias, historial, estabilidad, recuperación y rendimiento. Documentación definitiva y autorización expresa antes de publicar. |

## Decisiones y límites

- Se adelantaron cambios de renderizado y materiales que ya estaban iniciados en el Codespace. Se agruparon las mejoras de guía verificables sin el juego con la segunda beta.
- El importador conserva estados y datos tipados. No reenvía NBT opaco, eventos, enlaces del mundo, pasajeros ni componentes ejecutables. La lectura deja intacto el archivo de entrada. La exportación es parcial si hubo avisos.
- La representación densa todavía necesita memoria proporcional al volumen envolvente. Los presupuestos de NBT, celdas, transferencia y dibujo están documentados en el [README](README.md). Queda evaluar almacenamiento por secciones para planos muy dispersos y reducir el trabajo síncrono de lectura.
- Las guías previas siguen siendo legibles. El progreso se vuelve a calcular con los bloques cargados. La copia desde el mundo excluye bloques contenedores y vagonetas con inventario.

## Comprobaciones en Horizon

El usuario completó las diez pruebas de 0.9.6-beta.3 sin errores. En beta.4 queda comprobar el cambio de capa con Inicio, el botón y el comando, la reasignación y los conflictos, la reanudación en vista completa y los textos en ambos idiomas.

1. Abrir una copia de un mundo local. Comparar un `.litematic` de varias regiones, un `.schem` y un `.schematic` Alpha con los originales. Revisar avisos, medidas y orientación en F8 y `/flab status`.
2. En creativo, copiar una pared con cuadros y marcos. Girar, reflejar, colocar, deshacer y rehacer. Comprobar que los originales siguen intactos.
3. Colocar cofres con nombre y vagonetas cargadas desde archivo. Verificar ranuras, nombres y ausencia de duplicados tras deshacer y rehacer. Cambiar una pila y comprobar que deshacer protege el cambio.
4. Revisar vidrio, puertas, esquinas, controles y opacidad. En supervivencia, colocar un tronco mal orientado y una cantidad parcial de velas. Revisar avisos, búsqueda, filtro y reanudación tras reconectar.
5. Recorrer dos errores de la misma capa con F8. Corregir el seleccionado y comprobar el retorno a la prioridad por cercanía. Reabrir el mundo y comparar los avisos de `/flab status` con los de la importación.
6. Ordenar y filtrar archivos de varios tamaños, comprobar el archivo seleccionado y probar un atajo duplicado. Abrir F8 en español e inglés, incluidas la vista de materiales y la confirmación de creativo.
7. Reasignar Mover, volver al mundo, cambiar el idioma y revisar la tecla en el HUD. Con el ejercicio de 23 bloques, contrastar las coordenadas del HUD con `/flab status` a varias escalas y verificar el paso de 21/23 a 23/23.
