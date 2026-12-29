# FinterLab 0.9.8 · Construye tu primer plano

[English](tutorial-en.md) · [Descargar FinterLab](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8/finterlab-0.9.8.hmod) · [Plano de práctica](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8/FinterLab-Test.schem) · [Referencia de comandos](../README.md#controles)

El ejercicio usa un plano de **16 bloques en dos capas**. Puedes seguir la ruta de supervivencia para aprender a colocar cada pieza o la de creativo para colocar la estructura completa.

> **Antes de pulsar Enter, comprueba el modo de juego.** En supervivencia fija la guía. En creativo escribe en el mundo sin pedir otra confirmación.

## 1. Instala el mod y abre el plano

1. Cierra **Horizon Nightly `c666da0`**. En la carpeta de la instancia abre `horizon-mods/` y deja una sola copia de FinterLab: `finterlab-0.9.8.hmod`, sin descomprimir. Conserva `horizon-mod-data/finterlab/` y tus ajustes.
2. Si lo instalas a mano, añade o actualiza `mod.finterlab:true` en `horizon-mods.txt`, junto a `options.txt`. Conserva las líneas de los demás mods. Inicia Horizon y abre una copia de un mundo local, a solas.
3. Pulsa **F8 → Biblioteca → Abrir carpeta**. Copia `FinterLab-Test.schem` en esa carpeta de datos. Vuelve al juego, pulsa **Actualizar**, selecciona el archivo y elige **Ver en mundo**. Si ya hay un holograma, F8 abre **Plano actual**; cambia a **Biblioteca**.
4. Busca terreno llano y despejado. Pulsa **V** y arrastra una flecha con el botón central del ratón. Con **R**, haz clic central en el aro verde para girar 90° alrededor de Y. Suelta el botón antes de continuar. Deja la capa inferior justo encima del suelo.

## 2. Supervivencia: coloca el primer bloque

1. Pulsa **Enter** o elige **F8 → Plano actual → Fijar guía**. Espera a que la guía lea el terreno. En una zona vacía y cargada verás **0/16**. Pulsa **Re Pág** para aislar la capa inferior de 12 bloques.
2. Abre **F8 → Plano actual → Materiales**. Busca la piedra y consigue el bloque indicado. Para el primer intento, ponlo en la barra. Cierra F8. La piedra está en la esquina junto a la valla de roble.
3. Pulsa **J** para activar **Smart Placement**. Empieza desactivado y recuerda tu elección. A través del hueco de la piedra, apunta a la cara superior del suelo. El apoyo debe ser real, visible y estar a tu alcance.
4. Pulsa **Usar** una vez y mantén la mira fija. Smart selecciona una pila apta y envía un uso normal. El contorno desaparece cuando la guía comprueba el bloque en el mundo. Suelta y vuelve a pulsar para colocar la siguiente pieza. Si rompes la piedra, la guía vuelve a marcarla al detectar el cambio.

### Configura la asistencia

En **F8 → Plano actual → Ajustes Smart**:

| Ajuste | Cómo usarlo |
| --- | --- |
| Colocación asistida | El mismo interruptor que **J**. Desactívalo para construir a mano sin perder la guía. |
| Ranura de reposición | **Smart Inventory** prefiere la mano y luego la barra. Si el material está solo en la mochila, intercambia la pila completa con la ranura elegida (1–9, inicialmente 9). **Manual** limita la búsqueda a la barra. Deja la ranura libre o con bloques simples. |
| Orientación automática | Activada inicialmente. Prueba con un tronco del plano: apunta al apoyo y deja que el servidor proponga el eje. También admite, según la familia, frente, dirección y mitad. |
| Sin orientación | **Permisiva** deja pasar el clic original con el objeto que tienes en la mano. **Estricta** bloquea el intento asistido si no se admite esa orientación. Selecciona tú el material para los casos manuales. |
| Ayuda visual | Muestra indicaciones de orientación. Puedes desactivarlas sin cambiar la orientación automática. |

La reposición protege herramientas y pilas modificadas. Cambiar de objetivo, abrir un menú o desactivar Smart puede cancelar el uso. Un intercambio ya realizado se conserva. Si el resultado queda incierto, revisa ambas ranuras y vuelve a entrar al mundo antes de continuar.

### Lee los contornos y completa las capas

- **O** alterna Holograma, Outline y Combinado. Por defecto, supervivencia usa **Combinado** y creativo usa **Holograma**. En **F8 → Render 3D → Smart Outline** ajusta colores, grosor, opacidad, visibilidad a través de bloques, resaltado, **Solo errores** y **Avance automático**. El avance requiere una capa individual completada.
- **Azul:** pendiente o sin verificar. **Amarillo:** orientación incorrecta. **Rojo:** material, cantidad o unión incorrectos. Para localizar un error usa **F8 → Plano actual → Error >** y consulta `/flab status`. Si no ves los pendientes, revisa **Solo errores**.
- **Enter** o **Re Pág** sube; **Av Pág** baja. La capa superior tiene 4 bloques. **Inicio** recupera todas las capas. Comprueba **16/16** al terminar. **V** o **R** libera la guía y elimina ese punto de reanudación; vuelve a fijarla después de moverla.
- Al salir con la guía fijada, se guarda por mundo y dimensión. Al volver se comprueba el terreno de nuevo. Usa `/flab resume` en supervivencia para recuperar la última guía guardada.

### Smart Materials: qué llevar

**Plano** muestra el conjunto; **Y** muestra la capa elegida. **Puesto** indica lo correcto. **Pend.** incluye piezas que debes corregir. **Llevas** cuenta barra y mochila, sin equipo, mano secundaria ni cofres. **Falta** descuenta el inventario y los materiales reutilizables. Un tronco mal orientado puede estar pendiente sin que necesites otro. Un guion indica información no disponible.

Filtra por **Faltantes** para reunir recursos o por **Pendientes** para revisar el trabajo. Alterna **Unid. / Stacks** y ordena por faltante, nombre o total. **TSV** sustituye `horizon-mod-data/finterlab/FinterLab-materials.tsv` con todas las páginas filtradas, en unidades. El SDK WASM no permite copiar al portapapeles.

## 3. Creativo: coloca la estructura y deshaz el cambio

1. Como propietario en creativo y sin otros jugadores, abre el plano en otra zona vacía y cargada. Apártate de la construcción y espera a que termine **Preparando secciones**.
2. Abre **F8 → Plano actual**. **Superponer** empieza activo y puede sustituir terreno normal. Desactívalo si quieres detener la operación ante un obstáculo. Los huecos del plano dejan el terreno intacto. Pulsa **Comprobar** o usa `/flab check`.
3. Elige **Colocar... → Confirmar**. Como alternativa, **Enter** coloca directamente. Espacio solo sirve si lo asignaste. Mantén el mundo abierto hasta recibir el resumen. En el ejemplo despejado se esperan **16 colocados, 0 omitidos y 0 rechazados**.
4. **Ctrl+Z** deshace la operación completa; **Ctrl+Y** la rehace. Son ocho pasos de historial por sesión. Solo se registran cambios confirmados. Los bloques modificados después se respetan y un cambio de contenido puede detener la reversión.

`/flab cancel` solicita cancelar el envío o restaurar lo colocado mientras sea posible. Si ya se crearon entidades, espera el resultado y usa **Ctrl+Z**. Un cierre forzado puede dejar cambios parciales. Si falta la confirmación, revisa el chat y la zona antes de repetir.

## 4. Límites y diagnóstico

| Situación | Qué hacer |
| --- | --- |
| `Partial preview` (vista parcial o reducida) | Horizon comparte 16.384 instancias por vista entre mods y limita las líneas. Puede faltar dibujo. Acércate, cambia la cámara o aísla una capa en supervivencia. El recuento global y la colocación usan el plano importado completo. Revisa por separado los avisos de importación. |
| El clic no coloca lo esperado | El holograma carece de colisión. Usa un apoyo sólido sin inventario y una celda vacía. Fuera del objetivo asistido, el clic puede usar el objeto en mano. El SDK confirma el envío; el progreso necesita releer el mundo. |
| Piezas especiales | Coloca a mano puertas, camas, cofres dobles o trampa, losas dobles y pistones extendidos. El cofre normal individual necesita laterales libres de posibles uniones. En creativo, la estantería cincelada se coloca vacía y orientada. Comprueba conexiones y circuitos en el juego. |
| Omisiones o rechazos | En creativo se omiten los bloques idénticos, protegidos o fuera de altura. Un estado incompatible o una escritura denegada con el destino intacto se cuentan como rechazo. Una lectura fallida o un cambio incierto pueden detener la edición. |
| Archivos y recursos | Se leen `.litematic`, `.schem` Sponge v1–3 y parte de `.schematic` Alpha. Se exporta Sponge v3. Conserva el original: se omiten datos complejos y eventos. Algunos modelos son aproximados. |

Los atajos indicados son los iniciales. Reasígnalos en **Opciones → Controles → FinterLab**. Si hay un conflicto, abre **F8** o escribe `/flab`.
