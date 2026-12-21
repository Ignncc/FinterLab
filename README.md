# FinterLab 0.1.0 · Rendering Test

Experimento de renderizado para Horizon Nightly del 20 de diciembre de 2026, compilación `c666da0`. Se ejecuta solo en el cliente. Puedes usarlo por separado de FinterEdit. Las figuras viven en la vista y se eliminan al salir del mundo o cambiar de dimensión.

## Cómo empezar

1. Cierra Horizon y coloca `finterlab-0.1.0.hmod` en la carpeta de mods. Si lo descargaste de GitHub Actions, extrae primero el ZIP de Actions. Conserva intacto el archivo `.hmod`.
2. En un lugar despejado, mira hacia el horizonte en primera persona y escribe `/flab all`. A unos ocho bloques aparecerá la prueba. La ubicación queda fija al caminar.
3. Camina un poco hacia un lado para distinguir los tres ejes. Apunta con la mira hasta que una flecha se ilumine en amarillo. Mantén pulsado el botón central (la rueda) y mueve la mira a lo largo del eje. Suelta para dejar la figura en la nueva posición. Únicamente se mueve el dibujo.
4. Escribe `/flab clear` cuando termines. Si la figura quedó detrás de una pared o fuera de vista, mira a un espacio abierto y usa `/flab here`.

## Comparaciones en el mismo lugar

| Comando | Resultado esperado |
| --- | --- |
| `/flab ghost` | Arco de 15 bloques con los modelos de ladrillos de piedra, tablas de roble y bloque de diamante del juego, con un 50 % de opacidad por cara. |
| `/flab solid` | El mismo arco opaco. Puedes atravesarlo. |
| `/flab box` | Doce bordes violetas continuos, con las esquinas resaltadas. |
| `/flab faces` | Seis caras violetas translúcidas, sin líneas ni texturas. |
| `/flab gizmo` | Caja con flechas X roja, Y verde y Z azul, sin el arco. |
| `/flab all` | Arco fantasma, caras, bordes y flechas. |
| `/flab here` | Mueve la prueba frente a la cámara. Si estaba apagada, activa el conjunto. |
| `/flab status` | Muestra en el chat la última entrega al motor, modelos rechazados y posición. |
| `/flab clear` | Retira la prueba, el indicador y la interacción con el mouse. |
| `/flab` | Lista los comandos locales. |

La caja mide 5 × 4 × 3 o 3 × 4 × 5, según hacia dónde mires al crearla. El arrastre avanza por bloques enteros hasta 32 bloques en cada gesto. Si miras de frente a un eje, da unos pasos al costado. Los ejes casi paralelos a la mirada no se pueden arrastrar con precisión.

## Cómo interpretar el resultado

En `all` se envían 15 modelos en tres grupos, 39 líneas y 21 caras, además de tres etiquetas. El contador incluye las marcas de esquina y las puntas de las flechas. Que el motor acepte las instrucciones no garantiza que los píxeles aparezcan en pantalla. La prueba usa profundidad normal, así que un muro puede ocultarla.

Si se ve la caja pero falta el arco, compara `ghost` y `solid` desde la misma posición. Si falla uno, ejecuta `/flab status` antes de cambiar de modo. Una captura del mensaje y de la escena basta para distinguir un error de modelo de un problema de transparencia.

El proyecto usa el SDK de Horizon, con modelos resueltos desde los recursos activos y las llamadas públicas de dibujo WASM. No incluye texturas del juego, acceso nativo al renderizador ni comandos del servidor.
