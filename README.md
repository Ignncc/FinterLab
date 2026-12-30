# FinterLab 0.9.9-beta.4.1 — Vista previa e importación

**Beta de prueba** para Minecraft Horizon Nightly `c666da0` · API 0.2 · WASM · Mundo local de un jugador.

[Releases y descargas verificadas](https://github.com/Ignncc/FinterLab/releases) · [Tutorial 0.9.8 en español](https://github.com/Ignncc/FinterLab/blob/v0.9.8/docs/tutorial-es.md) · [0.9.8 English tutorial](https://github.com/Ignncc/FinterLab/blob/v0.9.8/docs/tutorial-en.md) · [Pruebas de la beta](https://github.com/Ignncc/FinterLab/blob/beta/0.9.9-polish/docs/0.9.9-beta.4.1.md) · [Estable 0.9.8](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8)

FinterLab proyecta un plano sobre el terreno. En **supervivencia**, construyes con tus materiales y la guía comprueba cada bloque. En **creativo**, puedes colocar la estructura completa y deshacerla en un paso.

La beta.4.1 dibuja la miniatura de F8 por partes contiguas y separa los datos de inventario y decoración de los bloques ausentes. Pasa el cursor por **Ver detalles** para revisar el desglose. [Cambios, límites y pruebas](https://github.com/Ignncc/FinterLab/blob/beta/0.9.9-polish/docs/0.9.9-beta.4.1.md).

## Instalación y primer plano

1. Cierra Horizon. En `horizon-mods/` de la instancia, sustituye la versión anterior por `finterlab-0.9.9-beta.4.1.hmod` cuando esté disponible en Releases sin descomprimir. Conserva tus planos, ajustes y guías.
2. Para una instalación manual, comprueba que `horizon-mods.txt`, junto a `options.txt`, contenga una única línea `mod.finterlab:true` para este mod. Conserva las entradas de los demás mods.
3. Abre una copia de un mundo local. Pulsa **F8 → Builds → Importar...**, copia [FinterLab-Test.schem](https://github.com/Ignncc/FinterLab/releases/download/v0.9.9-beta.2.1/FinterLab-Test.schem) y pulsa **Actualizar**. Selecciona el archivo y pulsa **Cargar plano**.
4. Usa **V** para mover y **R** para girar con el botón central. Suelta el botón. **Enter fija la guía en supervivencia y coloca bloques reales directamente en creativo.**

En supervivencia, **J** activa Smart Placement y **O** cambia la vista. En creativo, **Superponer** empieza activo: usa **F8 → Construcción → Comprobar** antes de elegir **Colocar... → Confirmar**. [Controles de creativo](#controles-de-creativo) · [Construir en supervivencia](#construir-en-supervivencia) · [Archivos](#abrir-tus-archivos) · [Comandos](#controles).

## Menú técnico de FinterLab

F8 abre **Builds** inicialmente. La barra sigue el orden **Builds → Proyecto → Construcción → Materiales → Guía y capas → HUD → Controles → Ajustes**. En **Ajustes** puedes moverla al otro lado, dejar solo iconos, reordenar las pestañas y elegir cuál abrir. Recordar última tiene prioridad sobre esa elección. La ventana mantiene su posición al navegar. Usa la rueda dentro de las listas. En **Proyecto**, pulsa **Miniatura** para ampliar y girar la vista del plano activo.

En **Guía y capas**, arrastra un número horizontalmente o pulsa, escribe y confirma con Enter. Esc cancela. La fila superior XYZ fija coordenadas absolutas; la inferior aplica giros relativos en pasos de 90°. Cambiar la posición o el giro libera la guía: vuelve a fijarla al terminar. Se mantienen las comprobaciones de orientación antes de colocar.

El **HUD** empieza arriba, centrado. La primera fila muestra el estado del plano; la segunda, las teclas activas que caben según el contexto. Arrastra la vista de ejemplo y ajusta por separado las escalas del menú y del HUD (60–140 %), el fondo y los siete grupos de datos. El deslizador aplica el valor al soltar. Si el menú no cabe, se reduce para mantener los controles a la vista. Deja el puntero unos 350 ms sobre un control para ver su ayuda en español o inglés.

En **Controles**, los grupos General, Supervivencia y Creativo tienen recuadros oscuros propios; al buscar o desplazar la lista solo se enmarcan las acciones visibles. Construcción, Proyecto, Guía y capas y Smart Outline distinguen las acciones del modo de juego con el mismo estilo. Los recuadros no son controles y no cambian la escala ni los atajos.

En **Controles**, busca una acción o combinación y pulsa la tecla que aparece en su fila para reasignarla. Puedes usar Ctrl, Alt y Mayús. **×** elimina la asignación; **↺** restaura esa acción. **Restaurar todo** afecta a los atajos de FinterLab. Los cambios quedan en Horizon.

Si aparece un conflicto, revisa **Guía y capas** o **Controles**. El aviso identifica las acciones de FinterLab que comparten tecla o la asignación externa comunicada por Horizon. Una combinación en conflicto queda inactiva hasta que la cambies. Usa `/flab` para recuperar el menú si F8 está ocupado.

## Smart Materials

Con la guía fijada en supervivencia, abre **F8 → Materiales**. Cada fila muestra el icono del paquete activo, el nombre, la barra de construcción y las cantidades de la guía y el inventario:

| Total | Pend. | Llevas | Falta | Stacks + sueltos |
| --- | --- | --- | --- | --- |
| Requisito del plano o capa | Trabajo pendiente, incluidas correcciones | Barra y mochila (36 ranuras) | Por conseguir tras descontar piezas reutilizables e inventario | Desglose de Falta |

- Verde: suficiente. Amarillo: parcial. Rojo: sin existencias. Azul: completo. **Corregir** indica que hay trabajo pendiente con las piezas ya presentes. Gris y guiones indican datos no disponibles o bloques sin objeto conocido de supervivencia. Sin ajustes previos se ordena por nombre, A–Z.
- **Stacks + sueltos** usa el máximo de cada objeto. Para 150 por conseguir y capacidad 64, se lee `2 + 22`. Si se desconoce la capacidad se muestra un guion. Pasa el ratón sobre la fila para consultar la capacidad y las unidades colocadas. La preferencia antigua de pilas se conserva en disco; ahora ambas cantidades se ven juntas.
- Busca por nombre traducido o identificador. **Todos** alterna faltantes, pendientes, suficientes y completos. Ordena por faltante, nombre A–Z o Z–A, pendiente o total. **Plano / Y** cambia el alcance si hay capa activa. Se guardan estas opciones y la consulta en `horizon-mod-data/finterlab/materials-v1.json`. Pulsa **×** junto a la búsqueda para limpiarla.
- **TSV** guarda todas las páginas filtradas en `horizon-mod-data/finterlab/FinterLab-materials.tsv`, en unidades y con el límite de pila. Cada exportación sustituye la anterior. El SDK WASM no tiene acceso al portapapeles del sistema.

**Cofre y atril.** F8 y el holograma muestran el cofre cerrado con tapa y cierre. La geometría es estática y usa la textura normal del paquete cuando está disponible. El atril usa el modelo de bloque de Horizon. Los cofres dobles se representan por separado. La guía no reproduce libros, contenidos ni animaciones.

## Smart Outline

1. Abre el plano en **F8 → Builds → Cargar plano**. En supervivencia, fija la guía para comparar el holograma con los bloques reales.
2. Pulsa **O** para alternar **Combinado**, **Holograma** y **Outline**. Sin elección guardada, supervivencia empieza en Combinado y creativo en Holograma. Puedes reasignar O en Controles → FinterLab o cambiar la vista en **F8 → Guía y capas → Smart Outline**.
3. En Combinado ves las texturas del holograma y los contornos a la vez. Con la guía fijada, azul indica pendiente o sin verificar, amarillo orientación incorrecta y rojo material o cantidad incorrectos. Al verificar el bloque correcto desaparecen tanto el holograma como el contorno. Ambos vuelven al detectar que falta, salvo si activaste el filtro «Incorrectos». El HUD muestra progreso, pendientes y errores de la vista activa. **Inicio** vuelve a todas las capas. El avance opcional solo actúa al completar una capa seleccionada.
4. En Smart Outline pulsa una muestra para editar R, G y B (0–255) o `#RRGGBB`. Ajusta grosor, opacidad, visión a través de bloques, filtros, resaltado y avance. Restaurar valores recupera los dos modos iniciales. Sólido/Transparente en Renderizado controla el acabado de los modelos. **Guía y capas** permite activar el holograma y Outline por separado. Si apagas ambos, pulsa O para recuperar el holograma.

En la vista normal se dibuja la superficie orientada hacia la cámara y se recortan las líneas detrás de cubos completos. En una habitación se ven las paredes interiores; en mitad de un volumen macizo puede no quedar ninguna superficie visible. Las formas parciales no ocultan otros bloques como si fueran cubos llenos. **A través de bloques** permite inspeccionar expresamente la rejilla interior y puede consumir más líneas.

**Vista parcial o reducida / Partial preview.** Horizon comparte los recursos de dibujo entre mods. FinterLab une aristas continuas y aprovecha las caras disponibles, pero pueden faltar detalles en pantalla. Acércate o aísla una capa. El recuento global, la colocación y la exportación usan el plano importado completo. Consulta `/flab status` para distinguir las omisiones de importación de los límites de dibujo.

## Orientación automática

En supervivencia local a solas, fija la guía con **Enter** y activa Smart con **J** o **F8**. Apunta a través de la celda pendiente a la cara exterior de un apoyo real contiguo. Pulsa **Usar** una vez y mantén la mira sobre ese apoyo mientras se confirma la solicitud. Smart Inventory busca el material. El servidor integrado propone la orientación del plano durante la colocación normal, incluso si miras en otra dirección. El progreso se confirma al releer el mundo.

| Objetivo | Propiedades automáticas |
| --- | --- |
| Troncos y pilares admitidos | Eje X, Y o Z. |
| Hornos, ahumadores, telares y cortapiedras | Frente horizontal. |
| Atriles y cofres normales individuales | Frente horizontal. Usa un apoyo sin entidad de bloque. Si puede formarse un cofre doble o se desconoce un lateral, la conexión queda en manos del juego en permisiva. |
| Barriles, dispensadores, soltadores, observadores y pistones retraídos | Dirección, incluida la vertical. |
| Losas simples | Mitad inferior o superior. Usa un apoyo de otro material para evitar la combinación. |
| Escaleras y trampillas | Dirección y mitad. Las esquinas dependen de los vecinos y la apertura inicial de las trampillas depende de la señal real. |

En **F8 → Construcción**, **Orientación automática** y **Ayuda visual** empiezan activadas. Para puertas, cofres dobles o trampa, camas, losas dobles, pistones extendidos, apoyos de losa idéntica y orientaciones sin regla, elige **Permisiva** (inicial: pasa el clic original al juego con el objeto en mano) o **Estricta** (bloquea ese intento en la celda asistida). En permisiva selecciona tú el material de los casos manuales. Si desactivas la orientación, todos los direccionales pasan a mano y los bloques simples conservan Smart Inventory. Los tres ajustes se guardan por separado.

El holograma carece de colisión: sin apoyo dentro del alcance y visible desde la mira no hay colocación asistida. Cambiar de objetivo, capa o ranura durante la espera cancela el uso. El aviso «Orientando» indica que se espera al servidor.

## Smart Placement y Smart Inventory

1. Fija la guía en supervivencia local con **Enter**. Activa **Smart** con **J** o el botón de **F8 → Proyecto**. El ajuste empieza apagado y se guarda. F8 funciona aunque el atajo esté en conflicto. El HUD indica «Smart» al activar.
2. En **F8 → Construcción** elige una ranura de reposición del 1 al 9 (inicialmente **9**) o **Manual** (0, solo barra). Deja esa ranura vacía o con bloques simples. La reposición protege herramientas, objetos no apilables y pilas modificadas.
3. Apunta a una cara exterior de un apoyo real junto a una celda vacía de la capa visible. Pulsa **Usar** una vez por bloque. Se prefiere la mano actual y luego la barra. Si el material solo está en la mochila, mantén la mira fija durante la comprobación. Un intercambio traslada la pila completa a la barra y deja la desplazada en el hueco de origen. Al agotar una pila se vuelve a buscar en la siguiente pulsación. La ranura elegida queda activa.
4. El servidor integrado contrasta las dos ranuras y el cursor antes y después del intercambio. Cambiar de objetivo, abrir un menú o cambiar de capa puede cancelar el uso; el intercambio ya ejecutado se conserva. Si el resultado queda incierto, revisa el inventario y vuelve a entrar al mundo. No se repiten intercambios ni colocaciones automáticamente.
5. Se comprueban hasta ocho destinos distintos en paralelo. El progreso solo cambia al releer el mundo. Una posición pendiente no se vuelve a enviar durante su comprobación (hasta 40 ciclos). Los intercambios se hacen de uno en uno, en un mundo local a solas.

Solo se asisten bloques con correspondencia directa de objeto. Desactiva Smart para variantes de pared, líquidos o piezas de varias partes. En bordes, caras interiores, apoyos reemplazables o con entidad de bloque y fuera del objetivo asistido, **Usar** conserva su comportamiento normal y puede colocar el objeto en mano.

Apagar Smart cancela el uso pendiente y permite verificar un intercambio ya enviado. Si queda sin verificar, **Llevas** y **Falta** muestran guiones hasta volver a entrar al mundo. Una losa doble donde basta una simple o una unión de cofre incorrecta requieren corrección sin pedir otra unidad.

## Colocación y cancelación en creativo

- **V** muestra las flechas y **R** los anillos. Su tamaño en pantalla se ajusta a la cámara y al FOV. En **F8 → Guía y capas → Renderizado → Tamaño del gizmo** elige entre 60 y 140 %. El ajuste incluye la zona de selección y conserva el pivote, los pasos de un bloque y los giros de 90°.
- Al colocar un plano en creativo, el holograma muestra los bloques pendientes. **Comprobando** cuenta los destinos revisados. **Colocando** muestra porcentaje y escrituras verificadas sobre el total que requiere cambios. Los bloques idénticos, protegidos u omitidos por altura quedan excluidos. Los planos pequeños pueden terminar antes del primer fotograma.
- `/flab status` consulta el progreso. **`/flab cancel`** interrumpe el envío o solicita revertir lo colocado. Durante la restauración se oculta el holograma. Tras un error o cancelación vuelve la vista editable. Si ya se han creado entidades, espera el resultado y usa **Ctrl+Z** al terminar.
- Mantén la zona cargada, en creativo, a solas y con el mundo abierto hasta recibir el resultado del servidor. Un cierre forzado puede dejar cambios parciales. Si un bloque cambió durante la restauración, revisa el aviso y la zona indicada.

Un giro incompatible detiene la operación antes de escribir y muestra el estado afectado. Vuelve a girar o usa `/flab paste` para recuperar la copia. Las exclusiones de contenido son independientes: el resumen separa colocados, omitidos y rechazados. La estantería cincelada conserva la orientación y se coloca vacía. Una escritura incierta puede activar la restauración. Si falta la confirmación, revisa el chat y la zona antes de volver a colocar.

## Ajustes de renderizado

- **F8 → Guía y capas → Renderizado** guarda el acabado, la eliminación de caras internas y el recorte por cámara. Los dos recortes vienen activos. **Sólido** conserva el alfa de los materiales. **Sólido** es el acabado inicial. **Transparente** permite ajustar la opacidad relativa entre 25 y 150 %. Se respetan las preferencias guardadas.
- En la vista libre, `/flab solid` y `/flab ghost` fuerzan temporalmente el modo sin controles. `/flab all` recupera la preferencia guardada y las flechas. Con una guía fijada usa F8 para cambiar el aspecto sin soltarla.
- Las secciones visibles se preparan por tandas, primero las cercanas. Al girar la cámara o pulsar **F5**, el recorte sigue la cámara activa. La vista reutiliza las secciones ya preparadas y actualiza los vecinos de los bloques completados o retirados. **Inicio** recupera la vista completa sin perder el progreso.
- `/flab status` informa de las instancias y lotes enviados a Horizon, los lados enmascarados y las secciones descartadas o pendientes. Son cifras de la vista previa. El motor completa el recorte y decide las llamadas de dibujo de la GPU.
- En creativo espera a que termine **Preparando secciones** antes de comprobar o colocar. La vista sólida sigue siendo virtual. Solo los controles de edición en creativo modifican el mundo.

## Capas y compatibilidad de guías

- Con una guía fijada en supervivencia, pulsa **Inicio (Home)** para mostrar todas las capas. También puedes usar **F8 → Guía y capas → Todas las capas** o `/flab layer all`. Se conserva la posición, el progreso global, los errores y los materiales pendientes. La selección manual de error vuelve a automática. El atajo no coloca bloques.
- Para cambiar o quitar la tecla, abre **Opciones → Controles → FinterLab → Todas las capas**. El HUD y F8 muestran la asignación si cabe. Evita F8, Re Pág, Av Pág y las combinaciones que ya estén en uso. Si hay conflicto con otro atajo registrado para jugar, FinterLab avisa y desactiva el atajo de vista completa. El botón y el comando siguen disponibles.
- La ayuda, biblioteca, recuperación, errores de importación y mensajes de creativo tienen traducción al inglés. Se incluyen etiquetas de Controles y del ajuste de intensidad. Los nombres de archivo, identificadores y detalles técnicos del juego se conservan. Fuera del español y el inglés, Horizon puede usar inglés para sus etiquetas y mensajes del servidor integrado.
- Litematica distingue una región con datos incompletos de una que declara más de 64 MiB de celdas. En este último caso se rechaza el plano completo. Si las regiones válidas quedan demasiado separadas, se informa por separado. Conserva el original y divide el plano en archivos menores.
- Antes de leer una guía guardada se comprueban el tipo de archivo y su tamaño (máximo 64 MiB). Si la longitud cambia durante la lectura, se cancela la recuperación. Haz una copia de `resume/` antes de cambiar de versión.

## Regiones incompletas

- En un `.litematic` de varias regiones, se comprueban la paleta y la longitud de los datos de bloques antes de calcular el volumen conjunto. Una región sin paleta, con paleta vacía o con datos ausentes, cortos o excesivos se omite y se cuenta en el aviso. Un archivo NBT truncado, un plano sin contenido utilizable o regiones válidas demasiado separadas siguen dando error.
- Si una región descartada definía un extremo del plano, al volver a importar el original pueden cambiar las dimensiones y el origen de la vista previa. Revisa la posición y `/flab status` antes de fijar o colocar. El cambio no recalcula las guías ya guardadas.

## Idioma y HUD

- **F8 → HUD**: activa u oculta la información, cambia entre compacto y detallado, recorre las cuatro esquinas o arrastra la muestra. La posición es relativa al espacio disponible. Las escalas del menú y del HUD son independientes (60–140 %); la pantalla puede limitar el tamaño efectivo. Restaurar HUD recupera la esquina superior izquierda y 100 %.
- **F8 → Ajustes**: selecciona Horizon, español o inglés y elige si quieres avisos opcionales. Restaurar preferencias generales recupera idioma automático, avisos y menú al 100 %. Los errores siguen visibles.

- Por defecto, el HUD, las pistas de construcción, los avisos de importación y los comandos de guía, capas, errores y estado siguen el idioma aplicado de Horizon. El inglés se usa para `en`, `en_US` y otras variantes inglesas. El resto usa español. Los identificadores de bloques se conservan.
- Al volver al mundo, la barra recoge la tecla configurada para **Mover**. En la guía, el recuento de errores se muestra como texto y las coordenadas tienen prioridad al recortar una pista. Si ni siquiera caben las tres coordenadas, consulta `/flab status`.

## Biblioteca y atajos

- **F8 → Builds → A–Z** alterna entre nombre, mayor tamaño, menor tamaño, tipo, recientes y bloques. Recientes registra las últimas 32 rutas cargadas desde Builds. El recuento por bloques abre un archivo por ciclo mientras la página está visible y muestra primero los mayores al finalizar. Un archivo grande puede tardar. Las carpetas van primero. El tamaño corresponde al archivo en disco. La selección sigue al archivo cuando cambias el orden. El filtro y el orden se calculan al cambiar la lista o escribir, sin repetir la búsqueda por fotograma.
- Si dos acciones de FinterLab comparten un atajo, aparece un aviso en F8. Cambia la asignación en **Opciones → Controles → FinterLab**. La comprobación incluye el Enter numérico alternativo y la tecla del menú. **Todas las capas** también comprueba los atajos registrados de Horizon y otros mods.
- Con idioma automático se consulta el idioma aplicado en Horizon. Las pestañas, los controles de materiales y la confirmación de colocación aparecen en inglés si el juego está en inglés y en español en los demás idiomas.

## Recorrer errores

- Con una guía fijada, abre **F8 → Construcción** y pulsa **< Error** o **Error >**. El contorno dorado señala la posición elegida, incluso si el holograma usa una muestra. El terreno puede taparlo. `/flab status` muestra las coordenadas.
- Se recorren los errores detectados en la capa visible o en todo el plano, en orden X, Z, Y y con vuelta al inicio. Los huecos y las posiciones sin verificar quedan fuera. Corregir el error, descargar la zona, cambiar de capa o usar `/flab error auto` devuelve la prioridad a los bloques cercanos.
- Las guías conservan los avisos de importación al cambiar de capa y al reanudar. Para recuperar avisos que no se guardaron hay que volver a abrir el original. Haz una copia de `resume/` antes de volver a una versión anterior.
- El tamaño de la copia se calcula antes de reservar el búfer de transferencia o guardado. Si un envío se interrumpe con un fragmento inválido, vuelve a enviarlo desde el principio.

## Detalles visuales y cantidades

- El holograma libre utiliza modelos de puertas según mitad, bisagra, apertura y dirección. Oculta las caras internas entre vidrios idénticos. Con la guía fijada conserva las caras para que sigan visibles cuando desaparezca un vecino ya construido.
- El indicador de cuadros y marcos es un cuadrado con una línea hacia el frente. Indica orientación y centro, sin representar el tamaño real de cada cuadro ni el objeto. Si otros mods agotan las líneas, el dibujo prioriza los controles.
- En supervivencia el aviso de error muestra el material o la orientación encontrados junto a los esperados. La guía descuenta cantidades parciales de nieve, velas, pepinos de mar, pétalos y hojarasca. Si sobran unidades en esa posición pide reducir la cantidad.
- **F8 → Materiales**: busca por identificador, por ejemplo `oak log`. **Faltantes** muestra lo que falta conseguir. El filtro se conserva al alternar entre plano y capa.

## Compatibilidad de archivos

- **F8 → Builds** abre `.litematic`, Sponge `.schem` v1–3 y `.schematic` Alpha (filtro SCHEM). Alpha tiene una tabla parcial de identificadores y metadatos, incluidos troncos, lanas y escaleras. Los bloques sin equivalencia quedan como huecos y se excluyen del progreso. No se reconstruyen todas las conexiones antiguas.
- El importador intenta adaptar los estados antiguos mediante Horizon según `DataVersion` (también por región). Las propiedades no reconocidas pueden tomar el valor predeterminado del juego. Revisa el aviso y `/flab status` antes de colocar. Los índices ausentes, entidades inválidas, datos incompatibles y algunas regiones incompletas se omiten con contador. Un NBT truncado, dimensiones inseguras o un archivo sin contenido utilizable dan error.
- Se conservan nombres literales de cofres normales y trampa, incluidos nombres JSON simples y texto Unicode, junto a sus objetos o botín. Las vagonetas con cofre o tolva aceptan pilas simples de archivo. Si hay botín, ranuras contradictorias o componentes incompatibles se omite la vagoneta entera. Al deshacer se intenta retirar solo las vagonetas cuyo inventario sigue coincidiendo. Revisa las entidades omitidas antes de rehacer.
- En creativo local y sin otros jugadores, `/flab copy` pide al servidor los cuadros y marcos de la selección. Incluye su anclaje, variante u objeto simple y giro. Si faltan sus datos, el anclaje queda fuera o el servidor no responde, se cuentan como omitidos. Las vagonetas con inventario y los bloques con contenedor siguen fuera de la captura.
- Los avisos de importación describen la lectura del original. Exportar crea una copia Sponge v3 con solo los datos admitidos. Conserva siempre el original. No se ejecutan eventos ni se reenvía NBT arbitrario.
- La guía prioriza hasta 96 marcas de conflicto cercanas dentro de la muestra visible.

## Entidades y compatibilidad

- Admite tocadiscos vacíos y conserva datos portátiles de cuadros vanilla, marcos con objetos simples, y vagonetas vacías con cofre o tolva, incluidos nombres literales. Sus posiciones y anclajes giran y se reflejan con el plano.
- Se omiten inventarios complejos y componentes arbitrarios. La captura desde el mundo y la importación desde un archivo admiten distintos tipos de datos.

## Datos especiales

- Se admiten fogatas normales y de almas, vasijas decoradas (estado de bloque; patrones especiales no importados) y otros bloques decorativos con datos. Los tiempos de cocción vacíos y las cuatro caras de ladrillo de una vasija normal no se cuentan como pérdida.
- Los datos de bloques desconocidos se omiten y se contabilizan, pero el holograma puede mostrar el bloque si Horizon lo reconoce. Crear esos bloques en creativo sigue sujeto a la lista de tipos admitidos. No se ejecutan eventos pendientes ni NBT arbitrario.
- Si faltan bloques en el registro, el estado es inválido o hay posiciones de datos contradictorias, se sigue informando del error. No se sustituyen bloques por otros materiales.

## Construir en supervivencia

1. En **F8 → Builds** elige un .schem, .schematic o .litematic y pulsa **Cargar plano**. Para practicar sin archivo usa `/flab demo`.
2. Ajusta el plano con **V** para mover y **R** para girar. Usa el botón central sobre una flecha o un aro y suéltalo antes de continuar.
3. Pulsa **Enter** o **F8 → Proyecto → Fijar guía**. Empiezas con todas las capas visibles dentro de la altura del mundo. Construye a mano o activa la colocación asistida con **J**. La guía lee el mundo y el inventario para comprobar tu progreso.
4. Un bloque correcto desaparece de la guía. Si lo rompes, vuelve a aparecer. Busca las esquinas rojas en los conflictos. En sólido, el error de la barra superior se señala con un contorno dorado visible incluso a través del plano y del terreno. En holograma, los conflictos conservan una opacidad alta y el terreno puede taparlos. La barra prioriza los errores cercanos a la cámara en la vista activa. Si no hay errores señala un bloque pendiente. «Reorienta» indica cómo debe quedar la pieza y «Completa» indica una losa doble a medio colocar. El juego actualiza por tandas la capa visible y el resto del plano.
5. **Re Pág** o **Enter** empieza en la capa inferior y luego sube por capas. **Av Pág** desde la vista completa empieza en la superior y luego baja. **Inicio** vuelve a todas las capas. F8 permite las tres acciones. También puedes usar `/flab guide`, `/flab layer up`, `/flab layer down`, `/flab layer all` y `/flab status`.
6. Abre **F8 → Materiales**. Alterna entre **Y** y **Plano** sin mover el holograma. La rueda cambia de página. Un signo de interrogación indica que falta el icono. La lista se actualiza al entrar y mientras está abierta. La guía sigue leyendo el mundo por tandas.
7. **V** o **R** libera el plano para ajustarlo. Pulsa **Enter** para volver a verificar el lugar. **Ocultar** o `/flab clear` retira la guía. Si cambias de modo con la guía fijada, se oculta por seguridad. La guía fijada se guarda automáticamente por carpeta del mundo y dimensión. Al volver a supervivencia recupera su posición, giro, reflejo y capa, y vuelve a leer el terreno. /flab resume permite recuperar manualmente la guía. Ocultar o liberar el plano en supervivencia elimina ese punto de reanudación. Cambiar a creativo conserva la última guía guardada sin habilitar colocación automática.

El recuento de **Plano** incluye todas las capas. Ambos recuentos excluyen el aire y las posiciones fuera de altura. Las zonas sin cargar quedan por verificar y se incluyen en el cálculo de materiales hasta poder revisarlas. La lista es una estimación. Agrupa variantes, losas dobles, camas, puertas y algunos objetos como el polvo de redstone. Si ya hay una losa del mismo material en el lugar de una doble, solo pide una más. Una maceta con planta cuenta como maceta y planta por separado. Si la maceta ya está, solo falta la planta. La lista supone que puedes reutilizar una pieza mal orientada. Los bloques que se rompen sin devolver el objeto, los líquidos y algunos bloques especiales pueden requerir cantidades distintas. El guion indica que el inventario no está disponible.

Se comparan el bloque y las propiedades principales de colocación, entre ellas la orientación, el eje y la mitad. El progreso excluye entidades, contenido de contenedores, texto y estados cambiantes como el crecimiento y la potencia. La comprobación visual de circuitos y formas complejas sigue siendo manual. Si la vista está reducida, usa capas individuales.

Los nidos y las colmenas de Litematica se leen con el identificador compartido `minecraft:beehive`. Las posiciones de flores del mundo original y los ocupantes internos se omiten con aviso. Conserva el archivo original.

## Controles de creativo

Abre una copia o carga un archivo con **F8 → Builds → Cargar plano**. Si quieres practicar con el arco de prueba, usa `/flab demo`. Con el holograma a la vista y el ratón libre de arrastres, los atajos predeterminados son los siguientes.

| Tecla | Acción |
| --- | --- |
| **R** | Muestra los tres anillos. Un clic central sobre un aro resaltado gira 90°. También puedes arrastrarlo. |
| **V** | Muestra las flechas XYZ junto al holograma. Arrástralas con el botón central para mover la construcción. |
| **Enter** | Coloca la estructura directamente donde ves el holograma. También funciona el Enter numérico con el ajuste original. |
| **Ctrl+Z** | Deshace la última colocación de FinterLab, incluso si ya se cerró el holograma. |
| **Ctrl+Y** | Rehace lo que deshiciste. Los atajos usan el historial de `/flab undo` y `/flab redo`. |
| **F8** | Abre la biblioteca y los controles del plano actual. |

R y V conservan la posición, el giro y los reflejos. Suelta el ratón antes de cambiar de herramienta. Mantener pulsada una tecla no repite la acción. Escribir en el chat o en un menú deja los atajos del mundo en pausa. Pulsa la tecla en **F8 → Controles** y captura una nueva combinación con Ctrl, Alt o Mayús. Esc cancela. F8 también se puede cambiar; usa `/flab` si pierdes el acceso.

**Enter coloca sin una segunda confirmación** y hace las mismas comprobaciones que `/flab place`. Para revisar el destino antes de colocar, usa `/flab check`. Con Superponer desactivado una obstrucción marca el primer conflicto y conserva la vista. Para revertir la colocación usa `/flab undo`. La opción de colocar desde la biblioteca mantiene su confirmación.

## Combinar construcciones en creativo

Abre un plano y pulsa **Cargar plano**. Superponer está activo por defecto al mostrar un plano. En **F8 → Construcción** puedes desactivarlo o usar `/flab overlay off`. El indicador dorado muestra que está activo. Usa `/flab check` para anticipar los reemplazos y **Enter** para colocar. **Ctrl+Z** restaura el terreno y **Ctrl+Y** rehace la colocación.

Los bloques del plano sustituyen materiales normales. Sus huecos dejan el mundo intacto. Se respetan los cofres y los demás bloques que ya tienen datos en el destino, incluso si están vacíos. Los bloques idénticos se conservan. El cambio a desactivado dura hasta abrir otro plano o limpiar la vista. El ajuste predeterminado siempre es activo.

## Planos fuera de la altura de construcción

Si parte del holograma está por debajo o por encima de la altura de construcción de la dimensión, se omiten únicamente esos bloques y entidades. El resto se puede colocar y el mensaje informa de las omisiones. Deshacer y rehacer afectan únicamente a los bloques y entidades colocados. No se intenta leer ni escribir fuera de la altura. Los chunks sin cargar, los bordes horizontales y los conflictos con el jugador conservan sus comprobaciones.

## Archivos con múltiples regiones

Se leen las posiciones y tamaños (también negativos) de todas las regiones de Litematica como un plano conjunto. Se conservan los huecos, estados, posiciones de entidades y datos portátiles. En una superposición entre regiones gana el primer bloque no vacío por nombre de región y se contabilizan los conflictos. Se deduplican entidades con el mismo UUID de origen y coincidencias de entidades sin UUID entre regiones. Los UUID originales no se guardan en el plano. El cuadro delimitador combinado debe caber dentro del presupuesto de 64 MiB de datos de celdas. Las regiones demasiado separadas se rechazan con una explicación.

## Objetos y botín de Litematica y Sponge

- Abre el original en **F8 → Builds → Actualizar**. Se conservan las ranuras de los objetos simples de Minecraft y las tablas de botín de cofres `minecraft:chests/…` con su semilla. La tabla se resuelve cuando el juego abre el contenedor. Una semilla cero permite resultados aleatorios.
- La biblioteca indica si hubo omisiones al leer. Los objetos con componentes especiales, libros de atril, datos personalizados o tablas incompatibles se omiten. Al colocar se comprueban el registro local y las cantidades. El mensaje final cuenta pilas y tablas. Conserva el archivo original.
- Los comparadores conservan su señal inicial, los crafters sus ranuras desactivadas y los carteles su texto literal, color, brillo y encerado. Las granjas y circuitos pueden requerir reactivación o comprobación dentro del juego. Se conservan los datos básicos de las entidades, sin reconstruir sus vínculos de aldeanos, camas y profesiones.
- Al exportar un plano se guarda el contenido portátil en Sponge v3 con la orientación actual. La captura desde el mundo mediante `/flab copy` sigue restringida para contenedores. Si el contenido cambia tras colocar, se detiene el deshacer para protegerlo.
- Con entidades, gira alrededor de Y. Los cojines de archivo conservan color y posición. Las vagonetas simples se colocan sin velocidad ni pasajeros.

## Reanudar una construcción

- Fija la guía con Enter en un mundo local de supervivencia. El mod guarda una copia comprimida del plano (incluso si era una copia temporal sin nombre de archivo), la orientación, el origen y la capa visible. El guardado se hace en el siguiente ciclo del cliente. No modifica el mundo ni tus .schem originales.
- Al volver al mismo mundo y dimensión en supervivencia, la guía aparece en el mismo lugar. Los aciertos se recalculan a partir de los bloques reales; una zona que no se ha cargado queda por verificar.
- Si cambias de mundo o dimensión, se usa otra guía. Renombrar el título del mundo desde Minecraft conserva su carpeta y su guía. Renombrar o reutilizar la carpeta de guardado fuera de Minecraft puede afectar la asociación. Los servidores externos quedan excluidos.
- Ocultar o liberar la guía con V/R retira el guardado. Fíjala de nuevo cuando termines de ajustarla. Si necesitas recuperar la última guía guardada al cambiar de modo, usa /flab resume en supervivencia.
- Las guías están en la subcarpeta resume de horizon-mod-data/finterlab. Si falla el guardado, aparece un aviso y el plano permanece activo. El límite del archivo comprimido y del contenido de copia es 64 MiB. Una guía muy grande puede exceder la memoria disponible.

## Ventanas del holograma

Los paneles de vidrio normal y teñido, las vallas y los muros de materiales compatibles muestran las conexiones del plano. Un muro sin poste central muestra únicamente los lados bajos y altos indicados por su estado. En **Opciones → Mods → FinterLab** puedes ajustar la intensidad del holograma entre 25 y 150 % del valor predeterminado. La vista opaca y las alertas importantes no cambian con este ajuste. Prueba el giro de una esquina y revisa que la ventana gire con ella. Si faltan modelos del paquete de recursos o la vista se queda sin espacio para dibujar los detalles, algunos paneles pueden verse como postes. Para ver más detalle, fija una sola capa.

## Construcciones grandes

Se eliminaron los topes de 1.024 bloques, 2.048 celdas, 32 por eje y 48 estados. La cantidad que cabe depende de la memoria de Horizon, el archivo y los chunks cargados. Para construir lejos del jugador, mantén el destino cargado. La comprobación abarca el plano entero antes de empezar a escribir.

La copia, el envío, la comprobación, la colocación y el historial de las construcciones grandes avanzan por tandas. **Espera al mensaje de finalización antes de cerrar el mundo**. Si cierras en mitad de una operación, pueden quedar cambios sin historial. Una colocación completa consume un solo paso de deshacer. Si un bloque cambia durante la escritura, FinterLab intenta revertir lo que alcanzó a colocar.

Horizon comparte 16.384 instancias por vista entre los mods. Si se agotan, el HUD puede indicar **Vista reducida** o **Vista parcial**. Se priorizan secciones cercanas y los modelos principales; algunos detalles o superficies pueden faltar. Acércate, orienta la cámara o aísla una capa. Al colocar o exportar se usa el plano entero. La miniatura de la biblioteca usa escenas independientes y avisa con **Vista simplificada** si necesita agrupar bloques cercanos.

## Entidades experimentales

- `/flab copy`, los archivos Sponge y Litematica aceptan soportes para armadura, animales como vacas, cerdos y ovejas, aldeanos y varios otros mobs. La posición de los pies debe quedar dentro de la selección. Los marcadores dorados indican las posiciones de hasta 128 entidades en la vista previa.
- Gira en **Y** o refleja en X o Z. Se conserva la posición relativa, la orientación y, en los soportes, la pose y las opciones básicas de brazos, tamaño, base y marcador. El historial retira por UUID solo las entidades que creó la operación y que siguen cargadas. Rehacer crea copias nuevas en sus posiciones iniciales.
- Se copian solo los datos básicos. No se transfieren equipo, inventarios complejos, pasajeros, enlaces ni NBT arbitrario. Jugadores, cojines y vagonetas con contenedor quedan fuera de la captura directa. Revisa el contador de omitidas. Al volver a colocar la misma copia, sus entidades se crean otra vez.
- Antes de usar un plano en una construcción importante, verifica en una copia del mundo una rotación, la colocación, Ctrl+Z y Ctrl+Y. Comprueba que las entidades originales permanezcan en su sitio.

## Rendimiento

La copia guarda los materiales en una paleta. Las variantes con el mismo modelo se dibujan juntas y reutilizan memoria entre fotogramas. En un cubo macizo de piedra de 10 × 10 × 10, con el recorte de caras activo y el cubo entero en pantalla, quedan 488 cubos exteriores en holograma. En sólido pueden bastar 100 si miras de frente al centro de una cara. El archivo y el historial conservan los 1.000 bloques.

## Abrir tus archivos

1. Abre F8 o `/flab`, selecciona **Builds** y pulsa **Importar...**. Horizon abre `horizon-mod-data/finterlab/` en el explorador de la instancia. Si el sistema rechaza la apertura, entra manualmente en esa ruta.
2. Copia allí tus archivos `.schem`, `.schematic` o `.litematic` con sus propios nombres. Puedes organizarlos en subcarpetas. Regresa al juego y pulsa **Actualizar**. Los planos anteriores, incluidos los archivos `slot-1.schem` y similares, aparecen en la misma lista.
3. Busca por nombre o filtra por formato. La rueda pasa de página sobre la lista. Haz clic en una carpeta para entrar o usa **<** junto al nombre para subir un nivel.
4. Selecciona un archivo para ver la miniatura, el tamaño y la cantidad de bloques. Usa las flechas laterales o la rueda sobre la miniatura para verla desde ocho ángulos. Esto solo mueve la cámara de la ficha.
5. Pulsa **Cargar plano** para activar el holograma. Arrastra una flecha con el botón central para moverlo. Con **F8 → Guía y capas → Rings**, un clic central sobre el aro resaltado gira 90°.
6. Vuelve a **Construcción** para **Comprobar**. Una vez que te guste la posición, elige **Colocar...** y luego **Confirmar**. Esc cierra la confirmación previa. Durante la operación usa `/flab cancel`. El menú también incluye **Deshacer** y **Rehacer**.

### Guardar tu propio plano

Con una copia activa, ve a **Proyecto**, escribe un nombre y pulsa **Guardar**. Se guarda un archivo Sponge v3 con la orientación de los bloques en la carpeta que estés explorando. Si el nombre ya existe, elige otro. El botón **Importar...** abre siempre la raíz de FinterLab. Puedes compartir el archivo desde el explorador o cargarlo en otro mundo de la instancia.

F8 abre **Builds** de forma predeterminada. Usa **Proyecto** para consultar la miniatura y confirmar la retirada de la guía. `/flab help` muestra los comandos de texto.

## Tu primera copia

1. Construye una L de piedra y añade un tronco horizontal en un extremo. Apunta a un bloque de una esquina y escribe `/flab pos1`. El marco marca ese bloque.
2. Apunta a la esquina opuesta y usa `/flab pos2`. El marco incluye las dos esquinas. Comprueba las dimensiones en pantalla.
3. Usa `/flab copy`. Aparecerá una copia translúcida frente a ti con las flechas XYZ. Mantén el botón central sobre una flecha y desplaza la mira para moverla.
4. Escribe `/flab rings y`. Cuando el aro verde se ilumine, haz clic con el botón central para girar 90°. También puedes arrastrar siguiendo el aro. Usa `/flab all` para volver a las flechas.
5. Guarda el giro con `/flab save 1`. Usa `/flab check` para revisar el destino. Si hay un obstáculo, se marcará en rojo. Usa `/flab place` o **Colocar... → Confirmar** para colocar la copia. Prueba `/flab undo` y `/flab redo`.
6. Abre otro mundo en creativo y usa `/flab load 1`. Comprueba la orientación de la L y del tronco. Los huecos del plano dejan intactos los bloques del destino.

## Atajos para las ranuras anteriores

La biblioteca permite nombres libres. Los comandos de la versión anterior siguen teniendo nueve ranuras compartidas entre mundos de la misma instancia. Cambia el 1 de los comandos por cualquier número del 1 al 9. La carpeta es `horizon-mod-data/finterlab/` dentro de la carpeta de juego de la instancia.

| Comando | Qué hace |
| --- | --- |
| `/flab slots` | Muestra las ranuras ocupadas. |
| `/flab save 1` | Guarda la orientación visible en `slot-1.schem` en formato Sponge v3. Sin vista activa guarda la copia original. |
| `/flab overwrite 1` | Permite reemplazar el plano de esa ranura. |
| `/flab load 1` | Recupera el plano guardado como fantasma. |
| `/flab import schem 1` | Abre `1.schem` en formato Sponge v1–3. Para `.schematic` usa F8. |
| `/flab import litematic 1` | Abre `1.litematic` con una o varias regiones. |

Para importar mediante esos comandos, coloca una copia del archivo con el nombre numérico correspondiente en la raíz de la carpeta indicada. Puedes guardar el resultado en una ranura. La importación conserva los bloques y sus estados compatibles con el registro actual. Omite el origen absoluto, biomas, metadatos y puntos de anclaje del archivo. El contenido reaparece frente a ti. Para exportar, copia el archivo `slot-1.schem` fuera de esa carpeta.

## Controles

| Comando | Función |
| --- | --- |
| `/flab paste` | Recupera el fantasma original frente a ti, también después de colocar. |
| `/flab demo` | Muestra el arco de prueba. Vuelve a tu plano con `/flab paste`. |
| `/flab error next` · `/flab error prev` · `/flab error auto` | Selecciona el siguiente error, el anterior o vuelve a la selección automática en supervivencia. |
| `/flab here` · `/flab clear` | Recentra con la orientación inicial o quita la vista y las esquinas. Conservas la copia en memoria hasta salir del mundo. |
| `/flab rings` | Anillos rojo X, verde Y y azul Z. Admite `x`, `y`, `z` y `off`. |
| `/flab rotate y 90` · `/flab flip x` | Giro de 90, 180 o 270 grados en X, Y o Z. Reflejo en X o Z. |
| `/flab move up` | Un bloque por paso. Admite `down`, `east`, `west`, `north` y `south`. |
| `/flab all` · `/flab ghost` · `/flab solid` | Vista completa, translúcida u opaca. |
| `/flab gizmo` · `/flab box` · `/flab faces` | Ejes, bordes o caras. Vuelve a la vista completa antes de colocar. |
| `/flab status` · `/flab help` | Diagnóstico de la vista y ayuda. |
| `/flab cancel` | Solicita cancelar la colocación de un plano en creativo. Espera el resultado en el chat. |

## Visibilidad y límites del SDK

- El gizmo, las puntas, los anillos y las etiquetas XYZ se ven por encima del holograma, también a través de los bloques reales. El contorno, las caras y el marcador de obstáculo mantienen la profundidad normal. `/flab ghost` oculta los controles.
- La biblioteca lista hasta 1.024 entradas por carpeta. Se recomienda una interfaz de al menos 320 × 240 píxeles de juego. Si la miniatura no está disponible, puedes usar **Cargar plano** igualmente.

- Presupuestos independientes: 16 MiB de entrada, 64 MiB descomprimidos, 64 MiB de celdas y 64 MiB de transferencia creativa (incluidos estados y entidades). La paleta usa índices de 16 bits. El formato de salida Sponge admite hasta 32.767 por eje. Los archivos muy grandes pueden exceder la memoria o el tiempo de ejecución de Horizon.
- El lector admite hasta 262.144 etiquetas NBT. Las copias y guías limitan las entidades y los bloques con datos a 262.144 registros de cada tipo. El índice de errores de la guía añade un bit por celda (hasta 4 MiB); la comparación mantiene el máximo de 192 lecturas de bloques por ciclo.
- Se omiten los componentes complejos de los carteles. Las actualizaciones pendientes del archivo se omiten y se contabilizan, sin ejecutarlas. Los materiales ausentes del registro local siguen sin admitirse.
- Los giros Y y los reflejos horizontales usan Horizon. X y Z admiten cubos simples, ejes y estados compatibles de trampillas, escaleras y otros bloques direccionales. Una trampilla puede cambiar entre abierta y cerrada para mantener la bisagra. Una losa simple vertical, una bisagra imposible o una propiedad sin transformación segura impiden colocar o fijar la guía. Prueba otra orientación.
- El HUD indica cuántos bloques usan una representación aproximada, por ejemplo una escalera de esquina o un cubo de color para un modelo ausente. Al colocar se usa el estado registrado en Horizon.
- Se comprueba cada destino dentro del mundo, en zona cargada y fuera del jugador. Con Superponer desactivado un bloque diferente detiene la operación. Los que ya coinciden quedan fuera del historial. Solo edita el dueño en creativo sin otros jugadores. Hay ocho pasos de historial en la sesión. Las modificaciones manuales posteriores se respetan al deshacer.
