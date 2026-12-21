# FinterLab 0.2.0 · Placement Test

Experimento independiente para Horizon Nightly `c666da0`. Esta versión permite **colocar bloques reales** en un mundo local en creativo. Usa una copia de tu mundo. No requiere FinterEdit y mantiene su propio historial.

## La primera prueba

1. Cierra Horizon. Sustituye el archivo anterior de FinterLab por `finterlab-0.2.0.hmod`. Si lo bajas de Actions extrae solo el ZIP exterior. Deja el archivo `.hmod` intacto.
2. Entra solo en creativo, mira al horizonte y escribe `/flab all`. El arco aparece a unos ocho bloques. Fíjate en la esquina de oro, el diamante del centro y los troncos a los extremos de la viga.
3. Usa `/flab rotate 90`. La caja cambia de 5 × 4 × 3 a 3 × 4 × 5 o al revés. El centro permanece fijo. Los extremos de los troncos deben apuntar a lo largo de la viga. Tras cuatro cuartos de vuelta, el oro vuelve al mismo bloque.
4. Usa `/flab flip x` y observa cómo se refleja el oro. Repite para recuperar la posición. Puedes mover el dibujo apuntando a la flecha amarilla, manteniendo la rueda pulsada y moviendo la mira. Suelta para fijar.
5. Coloca tierra en el lugar que debería ocupar una columna. Con `/flab check` verás las coordenadas del primer obstáculo y un contorno rojo. Prueba `/flab place` con la tierra presente. Deben permanecer tanto la tierra como el resto del terreno, sin un arco a medias.
6. Quita el obstáculo o ajusta la posición. `/flab check` indica cuántos bloques faltan. Usa `/flab place` para construirlos. El fantasma desaparece cuando llega la confirmación si sigues en la misma vista. Comprueba el oro y los troncos. El hueco del arco debe seguir libre.
7. Usa `/flab undo` y después `/flab redo`. Cambia una pieza a mano y repite `/flab undo`. La pieza que cambiaste debe quedar en su sitio.

## Comandos

| Comando | Qué hace |
| --- | --- |
| `/flab all` | Arco translúcido de 15 bloques, caras, bordes y ejes de movimiento. |
| `/flab ghost` · `/flab solid` | Solo el arco, translúcido u opaco. Ambos son vistas previas. |
| `/flab box` · `/flab faces` · `/flab gizmo` | Bordes, caras o flechas XYZ. Vuelve a `all` para colocar. |
| `/flab rotate` | Gira 90° en sentido horario visto desde arriba. Acepta también `90`, `180` y `270`. Los giros se suman. |
| `/flab flip x` · `/flab flip z` | Refleja sobre el centro, intercambiando los extremos del eje elegido del mundo. |
| `/flab move up` | Desplaza un bloque. También acepta `down`, `east`, `west`, `north` y `south`. |
| `/flab here` | Reinicia posición y orientación frente a la cámara. |
| `/flab check` | Comprueba el espacio sin escribir. Es opcional. Se comprueba otra vez al colocar. |
| `/flab place` | Coloca las piezas faltantes del arco visible. Solo ocupa aire. |
| `/flab undo` · `/flab redo` | Deshace o repite una colocación de FinterLab. |
| `/flab status` | Informa del ángulo, origen, modelos y errores de la vista actual. |
| `/flab clear` | Quita el dibujo. Conserva lo construido y su historial. |

## Límites de la prueba

- Solo se coloca el arco de muestra. Los modelos provienen de los recursos activos del juego. La marca de oro permite distinguir los giros de 180° en una estructura casi simétrica.
- La comprobación y la edición requieren el propietario en creativo, sin otros jugadores, en la dimensión actual y a menos de 64 bloques de cada pieza. Se comprueban el borde, la altura, los bloques cargados y la caja del jugador. Usa una zona sin criaturas ni mecanismos.
- El servidor integrado recibe la posición y orientación y reconstruye la lista fija de 15 piezas. Los huecos quedan intactos. Los bloques idénticos cuentan como coincidencias y quedan fuera del historial. Solo se registran operaciones que escriban algo.
- Se guardan hasta ocho colocaciones durante la sesión. Regresa a la dimensión de la última para deshacerla. Una nueva colocación elimina los pasos pendientes de rehacer. Al salir del mundo se descarta el historial, pero los bloques reales permanecen. Si modificas piezas a mano, se omiten las que ya no coincidan al deshacer o rehacer.
- Si falla una escritura, FinterLab intenta restaurar los bloques y avisa si no logra recuperarlos todos. Si el modelo fantasma sigue ahí tras la confirmación, usa `/flab clear` para revisar la construcción. Si algo falla, sirve una captura del chat con `/flab status` y el registro de Horizon.
