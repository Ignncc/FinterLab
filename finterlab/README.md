# FinterLab 0.3.0 · Visual & Gizmo Update

Experimento independiente para Horizon Nightly `c666da0`. Incluye tres anillos de rotación y un ajuste visual para reducir el parpadeo cuando coinciden bloques reales y fantasma. Solo se usa el arco de prueba de 15 bloques.

Con Horizon cerrado, sustituye el archivo anterior de FinterLab por `finterlab-0.3.0.hmod`. Si lo descargas desde [GitHub Actions](https://github.com/Ignncc/FinterLab/actions), extrae el ZIP exterior. Deja intacto el `.hmod`. Para colocar bloques, entra en una copia de un mundo de un jugador en creativo.

## Girar con el mouse

1. Mira al horizonte y escribe `/flab rings`. Si ya tienes el arco en pantalla, conservará su posición y orientación. El aro rojo gira en X, el verde en Y y el azul en Z.
2. Apunta a un tramo del aro hasta que se ponga amarillo. Un clic con el botón central de la rueda gira 90°. También puedes mantenerlo pulsado y mover la mira siguiendo el aro en cualquiera de los dos sentidos. El indicador muestra el giro en pasos de 90°. Suelta el botón para conservarlo en la vista previa.
3. Si los aros se cruzan, aísla uno con `/flab rings y`, `/flab rings x` o `/flab rings z`. Para arrastrar con precisión, mira el aro de frente. Para volver a mover el arco con las flechas, usa `/flab all` o `/flab rings off`.
4. Usa `/flab check` para comprobar el espacio. **Solo `/flab place` coloca el arco nuevo.** Puedes quitarlo con `/flab undo` y recuperarlo con `/flab redo`.

Los anillos giran sobre los ejes del mundo. El texto de orientación resume la posición final con un giro en Y y, si hace falta, una inclinación. Cuando se intercambian dimensiones pares e impares, el centro geométrico puede cambiar medio bloque para mantener cada pieza sobre la cuadrícula. Cuatro giros en el mismo eje recuperan el origen exacto.

## Pruebas de esta versión

| Prueba | Qué mirar |
| --- | --- |
| Superficies coincidentes | Haz coincidir un bloque de tierra con un pie del arco. Compara `/flab ghost`, `/flab faces`, `/flab box` y `/flab all`. Camina a su alrededor y aléjate. Busca parpadeos, rayas o rendijas entre piezas. |
| Profundidad | Mira el arco desde detrás de una pared sólida y asómate por el borde. La pared debería ocultar la parte de la vista previa que queda detrás. |
| Giros y reflejos | Prueba cuatro clics en un aro, un arrastre en sentido contrario y `/flab flip x`. El oro marca una esquina y los dos troncos deben apuntar a lo largo de la viga, también cuando queda vertical. |
| Colocación | Deja un bloque bajo una pieza fantasma. El primer obstáculo debe quedar marcado en rojo al comprobar y la colocación debe detenerse. Despeja la zona y comprueba que el arco coincide con la vista al colocarlo. |
| Historial | Deshaz y rehace una colocación inclinada. Si cambias una pieza a mano, debe conservarse al deshacer las demás. |

La separación de profundidad se aplica al dibujo de cada capa respecto a la cámara. Las coordenadas reales del arco, los huecos y la detección de obstáculos se calculan siempre con bloques enteros. Si ves parpadeo, indica el modo y la distancia aproximada junto a una captura de `/flab status`.

## Comandos

| Comando | Función |
| --- | --- |
| `/flab all` | Arco translúcido, caras, bordes y flechas XYZ. Mantén pulsado el botón central sobre una flecha para mover. |
| `/flab rings` | Arco, contorno y tres anillos. Acepta `x`, `y`, `z` y `off`. |
| `/flab ghost` · `/flab solid` | Arco translúcido u opaco. Puedes atravesar ambas vistas. |
| `/flab box` · `/flab faces` · `/flab gizmo` | Solo bordes, caras o flechas con bordes. |
| `/flab rotate 90` · `/flab rotate x 90` | Gira en Y por defecto o en el eje X, Y o Z que indiques. Admite 90°, 180° y 270°. |
| `/flab flip x` · `/flab flip z` | Refleja la vista en X o Z. |
| `/flab move up` | Desplaza un bloque. También admite `down`, `east`, `west`, `north` y `south`. |
| `/flab here` | Reinicia la posición y orientación frente a la cámara. |
| `/flab check` | Comprueba el espacio sin escribir. Es opcional y se repite al colocar. |
| `/flab place` | Coloca las piezas faltantes del arco visible. Solo ocupa aire. |
| `/flab undo` · `/flab redo` | Deshace o repite una colocación de FinterLab. |
| `/flab clear` · `/flab status` | Quita la vista o consulta el origen, los modelos y los errores de dibujo. |

## Límites del experimento

La edición y la comprobación requieren al dueño del mundo en creativo, sin otros jugadores y a un máximo de 64 bloques de cada pieza. Se comprueban el borde, la altura, los bloques cargados y la caja del jugador. Elige un área sin criaturas ni mecanismos.

El servidor integrado reconstruye el arco de 15 piezas. Los huecos y los bloques idénticos quedan intactos. Se guardan hasta ocho colocaciones durante la sesión. Una colocación nueva descarta los pasos pendientes de rehacer. Regresa a la dimensión de la última colocación para deshacerla. Al salir se pierde el historial y se conservan los bloques reales. Si falla una escritura se intenta restaurar la zona y se avisa si queda alguna pieza sin recuperar.

El mod funciona por separado de FinterEdit. Los modelos usan los recursos activos del juego. La validación automática cubre las transformaciones, las entradas del mouse y los cambios en un mundo simulado. Para evaluar el parpadeo en pantalla se necesita Horizon en ejecución.
