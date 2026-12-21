# FinterLab 0.4.0 · Blueprints Update

Copia una construcción de tu mundo, ajústala como fantasma y guárdala para reutilizarla en otra partida. Este experimento es independiente de FinterEdit y está preparado para Horizon Nightly `c666da0`.

Con Horizon cerrado, reemplaza la versión anterior de FinterLab por `finterlab-0.4.0.hmod`. Si lo descargas desde [GitHub Actions](https://github.com/Ignncc/FinterLab/actions), extrae el ZIP exterior y deja intacto el archivo `.hmod`. Usa una copia de un mundo de un jugador en creativo.

## Tu primera copia

1. Construye una L de piedra y añade un tronco horizontal en un extremo. Apunta a un bloque de una esquina y escribe `/flab pos1`. El marco marca ese bloque.
2. Apunta a la esquina opuesta y usa `/flab pos2`. El marco incluye las dos esquinas. Comprueba las dimensiones en pantalla.
3. Usa `/flab copy`. Aparecerá una copia translúcida frente a ti con las flechas XYZ. Mantén el botón central sobre una flecha y desplaza la mira para moverla.
4. Escribe `/flab rings y`. Cuando el aro verde se ilumine, haz clic con el botón central para girar 90°. También puedes arrastrar siguiendo el aro. Usa `/flab all` para volver a las flechas.
5. Guarda el giro con `/flab save 1`. Usa `/flab check` para revisar el destino. Si hay un obstáculo, se marcará en rojo. Solo `/flab place` coloca la copia. Prueba `/flab undo` y `/flab redo`.
6. Abre otro mundo en creativo y usa `/flab load 1`. Comprueba la orientación de la L y del tronco. Los huecos del plano dejan intactos los bloques del destino.

## Planos y archivos

Hay nueve ranuras compartidas entre mundos de la misma instancia. Cambia el 1 de los comandos por cualquier número del 1 al 9. La carpeta es `horizon-mod-data/finterlab/` dentro de la carpeta de juego de la instancia.

| Comando | Qué hace |
| --- | --- |
| `/flab slots` | Muestra las ranuras ocupadas. |
| `/flab save 1` | Guarda la orientación visible en `slot-1.schem` en formato Sponge v3. Sin vista activa guarda la copia original. |
| `/flab overwrite 1` | Permite reemplazar el plano de esa ranura. |
| `/flab load 1` | Recupera el plano guardado como fantasma. |
| `/flab import schem 1` | Abre `1.schem` en formato Sponge v2 o v3. |
| `/flab import litematic 1` | Abre `1.litematic` de una sola región. |

Para importar, coloca una copia del archivo con ese nombre en la carpeta indicada. Puedes guardar el resultado en una ranura. La importación conserva los bloques y sus estados compatibles con el registro actual. Omite el origen absoluto, biomas, metadatos y puntos de anclaje del archivo. El contenido reaparece frente a ti. Para exportar, copia el archivo `slot-1.schem` fuera de esa carpeta.

## Controles

| Comando | Función |
| --- | --- |
| `/flab paste` | Recupera el fantasma original frente a ti, también después de colocar. |
| `/flab demo` | Muestra el arco de prueba. Vuelve a tu plano con `/flab paste`. |
| `/flab here` · `/flab clear` | Recentra con la orientación inicial o quita la vista y las esquinas. Conservas la copia en memoria hasta salir del mundo. |
| `/flab rings` | Anillos rojo X, verde Y y azul Z. Admite `x`, `y`, `z` y `off`. |
| `/flab rotate y 90` · `/flab flip x` | Giro de 90, 180 o 270 grados en X, Y o Z. Reflejo en X o Z. |
| `/flab move up` | Un bloque por paso. Admite `down`, `east`, `west`, `north` y `south`. |
| `/flab all` · `/flab ghost` · `/flab solid` | Vista completa, translúcida u opaca. |
| `/flab gizmo` · `/flab box` · `/flab faces` | Ejes, bordes o caras. Vuelve a la vista completa antes de colocar. |
| `/flab status` · `/flab help` | Diagnóstico de la vista y ayuda. |

## Límites del experimento

- Hasta 32 bloques por eje, 1.024 celdas contando el aire, 512 bloques ocupados y 48 estados distintos. Archivos de hasta 128 KiB y hasta 256 KiB descomprimidos.
- Solo se copian bloques. Los animales y otras entidades del mundo quedan fuera. Se rechazan bloques con datos adicionales como cofres y carteles, archivos con entidades o eventos pendientes y materiales que faltan en el registro local.
- Para escaleras y otros bloques direccionales usa Y. Las inclinaciones X y Z admiten cubos simples y troncos. Si una propiedad es incompatible, vuelve a `/flab paste`.
- El HUD indica cuántos bloques usan una representación aproximada, por ejemplo una escalera de esquina o un cubo de color para un modelo ausente. Al colocar se usa el estado registrado en Horizon.
- Se comprueba cada destino a menos de 64 bloques, dentro del mundo, en zona cargada y fuera del jugador. Un bloque diferente detiene la operación. Los que ya coinciden quedan fuera del historial. Solo edita el dueño en creativo sin otros jugadores. Hay ocho pasos de historial en la sesión. Las modificaciones manuales posteriores se respetan al deshacer.
