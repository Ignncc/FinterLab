# AGENTS.md — FinterLab

## Alcance
Estas instrucciones aplican a todo el repositorio de FinterLab (`/workspaces/FinterLab`).

## Al iniciar una sesión

1. Desde la raíz del Codespace, consultar `git status -sb`, `git branch -vv` y
   `git log -5 --oneline --decorate`. Ejecutar `git fetch origin --tags` y
   comparar con la rama remota antes de editar. Respetar cambios sin guardar.
2. En `Ignncc/FinterLab`, **`main`** es la rama predeterminada y contiene
   la estable `v0.9.8`. Conservar `beta/0.9.8-smart-building` como histórica.
   **`beta/0.9.9-polish`** parte de `main` para Interface & Experience.
   La autorización de Interface & Experience cubre la beta.3 (Interface Polish).
   Esperar los resultados y nueva autorización antes de beta.4. No mover etiquetas ni
   integrar betas en `main` por rutina.
3. Leer [estado y pasos reproducibles](DEVELOPMENT_STATUS.md), luego
   [renderizado](docs/rendering.md) o [guías e importación](wiki.md) según
   la tarea. [ROADMAP](ROADMAP.md) separa propuestas y trabajo implementado.
   Si la rama avanzó, comprobar el código y las versiones antes de asumir
   que siguen vigentes las cifras de este documento.

### Interface Polish · beta.3

- Candidata desde `afacb6a` de `beta/0.9.9-polish`. Agrupar visualmente General,
  Supervivencia y Creativo, sin cambiar el registro ni las zonas de interacción.
- Validar las pruebas dirigidas de `panel::tests`, `universal_plan`,
  compilación WASM y SDK más `ci/check.py` antes de publicar.
- [Actions 52813416427](https://github.com/Ignncc/FinterLab/actions/runs/52813416427):
  ambos trabajos correctos sobre `3f766ad`, 4 pruebas de interfaz, 1 del
  plano, SDK y paquete comprobados. Se descargó el artefacto y se cotejó
  el SHA-256; publicación en Releases pendiente de sesión autenticada.
- [Guía de la beta](docs/0.9.9-beta.3.md). No afirmar compatibilidad universal
  de bloques ni modificar el renderizado en esta entrega.

### Interface Overhaul & Outline Fixes · 30 de diciembre de 2026

- [Beta.2.1](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.2.1)
  publicada como prerelease en `4f49a0e` desde `0dad4fe`.
  [Actions 52665896883](https://github.com/Ignncc/FinterLab/actions/runs/52665896883)
  correcta: 267 pruebas de biblioteca, 94 del verificador, SDK y `ci/check.py`.
  Ambas descargas públicas verificadas. En Codespaces, por petición expresa:
  268 de biblioteca con el cubo externo, 61 aisladas, 94 del verificador,
  tres auxiliares y comparación de CPU. No repetir por rutina.
- F8 abre Builds de forma predeterminada. `Page::NAV`
  identifica cada pestaña aunque se cambie el orden. Conservar `ui_corner`
  0–4; el valor 5 es superior centrado. La tabla de Controles y los atajos
  del HUD usan el registro de `shortcuts.rs`.
- `sections::Geometry` comparte máscaras; `outline::Cache` conserva normales
  y `visibility.rs` recorta los tramos frente a celdas completas en la vista
  normal. La opción de atravesar sigue siendo explícita. Conservar la prueba
  de habitación hueca y el recorte de dos paredes. [Validación y límites](docs/validacion-0.9.9-beta.2.1.md).
- El usuario confirmó funcionamiento de beta.2.1 sin desglose por caso y pidió
  recuadros oscuros; autorizó iniciar beta.3. No iniciar la auditoría de bloques
  de beta.4 ni la estable; mantener v0.9.8 como Latest.

### Vanilla UI & Rendering Fixes · 30 de diciembre de 2026

- [0.9.9-beta.2](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.2)
  publicada como prerelease en `0dad4fe`. [Actions 52657154793](https://github.com/Ignncc/FinterLab/actions/runs/52657154793)
  correcta: 260 pruebas de biblioteca, 94 del verificador, SDK y `ci/check.py`.
  Ambas descargas verificadas. Por petición expresa, en Codespaces: 261 de
  biblioteca con el cubo externo, 61 aisladas, 94 del verificador, tres planos
  históricos y [comparación de CPU](docs/rendering.md). No repetir por rutina.
- Classic Vanilla, ayudas y conflictos de teclado en F8. Conservar la validación
  de la paleta transformada antes de crear la tarea y las máscaras de Outline
  entre secciones. [Cinco pruebas en Horizon](docs/0.9.9-beta.2.md) pendientes.
  Esperar resultados y autorización. No iniciar beta.3 ni publicar estable.

### Interface & Experience · 29 de diciembre de 2026

- [0.9.9-beta.1](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.9-beta.1)
  publicada como prerelease en `3d1ac88`. [Actions 52613319580](https://github.com/Ignncc/FinterLab/actions/runs/52613319580)
  correcta: 248 pruebas de biblioteca y 94 del verificador, SDK y `ci/check.py`.
  El usuario pidió excepcionalmente todas las pruebas para esta entrega:
  249 de biblioteca en Codespaces con el cubo de 24, 61 aisladas, 94 del
  verificador y planos de 23, 13.824 y 300.000 bloques. Descargas públicas
  comprobadas. [Prueba en Minecraft](docs/0.9.9-beta.1.md) pendiente.
- F8 abre Proyecto. `shelf::Page` gobierna la navegación. `interface.rs`
  gestiona preferencias y HUD; `tips.rs`, las ayudas. `shortcuts.rs`
  registra once acciones, incluido el menú. Para recuperar el menú usa
  `/flab`. Mantener la elección de renderizado guardada; sólido inicial.

### Smart Building · 29 de diciembre de 2026

- [0.9.8 · Smart Building Update](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8)
  publicada como **estable y Latest** por autorización expresa, etiqueta
  `v0.9.8` en `4db4dd2`. [Actions 52557124944](https://github.com/Ignncc/FinterLab/actions/runs/52557124944)
  correcta (14 pruebas dirigidas, `universal_plan`, WASM, SDK y `ci/check.py`).
  En Codespaces: 34 pruebas dirigidas y `universal_plan`. Paquete y plano
  verificados por descarga pública. [Tutorial ES](docs/tutorial-es.md) ·
  [Tutorial EN](docs/tutorial-en.md). Mismo código y recursos que beta.5.1.
  Placement Restriction descartado. No iniciar 0.9.9 ni publicar otra versión
  sin autorización.
- [0.9.8-beta.5.1 · Structure Placement Fix](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.5.1)
  publicada como prerelease en `c3dae4d`. [Actions 52553232061](https://github.com/Ignncc/FinterLab/actions/runs/52553232061)
  correcta (14 pruebas dirigidas y `universal_plan`). Ambas descargas verificadas.
  [Colocación en creativo](docs/rendering.md#colocación-en-creativo-en-beta51):
  estantería cincelada vacía, exclusiones por estado, rechazo sin cambios
  verificado, historial compacto y reintentos de respuesta acotados.
  [Validación manual](docs/0.9.8-beta.5.1.md) confirmada por el usuario
  en Minecraft sin desglose por caso. Base de la estable 0.9.8.
- [0.9.8-beta.5 · Stability & Optimization](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.5)
  publicada como prerelease en `3f0b872`. [Actions 52546677330](https://github.com/Ignncc/FinterLab/actions/runs/52546677330)
  correcta (16 pruebas dirigidas y `universal_plan`). Ambos adjuntos verificados
  por descarga pública. El usuario confirma los sistemas Smart previos y la
  solución visual de beta.4.1. Se descarta la restricción independiente de
  colocación. [Cinco comprobaciones de beta.5](docs/0.9.8-beta.5.md) pendientes.
  Tras esta beta el usuario comunicó un fallo de colocación en creativo.
- [0.9.8-beta.4.1 · Outline Rendering Fix](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.4.1)
  publicada como prerelease en `dcf3df8`. [Actions 52428571678](https://github.com/Ignncc/FinterLab/actions/runs/52428571678)
  correcta (4 pruebas específicas y una de importación). Descargas verificadas.
  [Aristas agrupadas y caras libres](docs/rendering.md#smart-outline-en-beta41).
  La comprobación excepcional del cubo de 24 ya se realizó una vez. No repetir.
  [Corrección visual](docs/0.9.8-beta.4.1.md) confirmada por el usuario en Minecraft.
- [0.9.8-beta.4 · Smart Materials Update](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.4)
  publicada como prerelease en `873a30e`. [Actions 52421226116](https://github.com/Ignncc/FinterLab/actions/runs/52421226116)
  correcta (5 pruebas específicas y una de importación). Paquete y plano
  verificados por descarga pública. El usuario confirmó beta.3.2.
  El usuario confirmó las [cinco pruebas de Smart Materials](docs/0.9.8-beta.4.md).
- [0.9.8-beta.3.2 · Special Blocks Fix](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.3.2)
  publicada como prerelease en `5f683f1`. [Actions 52417941996](https://github.com/Ignncc/FinterLab/actions/runs/52417941996)
  correcta (4 pruebas específicas y una de importación). Descargas verificadas.
  `special.rs` comparte la geometría cerrada del cofre entre F8 y holograma.
  Atril y cofre normal individual: solo `facing`; comprobar los laterales antes
  del intercambio y al usar. [Prueba en juego](docs/0.9.8-beta.3.2.md)
  validada por el usuario, sin desglose.
- [0.9.8-beta.3.1 · Smart Outline Improvements](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.3.1)
  publicada como prerelease en `2019b56`. [Actions 52411345020](https://github.com/Ignncc/FinterLab/actions/runs/52411345020)
  correcta (2 pruebas específicas y una de importación). Descargas verificadas.
  Combinado inicial en supervivencia, Holograma en creativo. Preservar elecciones guardadas.
  El usuario confirma Smart Outline y comunica problemas con el cofre y el atril.
- [0.9.8-beta.3 · Smart Outline](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.3)
  publicada como prerelease en `a4a5742` desde `5a6afdb`.
  [Actions 52406680154](https://github.com/Ignncc/FinterLab/actions/runs/52406680154)
  correcta (14 casos específicos y uno del plano). Ambos adjuntos verificados por descarga pública.
  Se mantienen pendientes las pruebas en juego de beta.2.1. Ver
  [controles, límites y cinco preguntas](docs/0.9.8-beta.3.md).
  Detenerse tras la prerelease. Beta.4 y la estable requieren autorización.
- **Metodología permanente para betas** (prevalece sobre referencias históricas):
  único plano [FinterLab-Test.schem](ci/plan/FinterLab-Test.schem), 16 bloques
  no vacíos, sin regenerarlo ni añadir otros. Ajustar los filtros del workflow
  a las pruebas directamente relacionadas con cada cambio, comprobar las
  transiciones afectadas, `universal_plan`, compilación WASM e integridad del
  `.hmod` con SDK y `ci/check.py`. Omitir simulaciones de 23, 13.824 y 300.000
  bloques, benchmarks, comparaciones de FPS, análisis exhaustivos de memoria,
  auditorías y pruebas de sistemas sin cambios. Reservar las comprobaciones
  exhaustivas para la auditoría de 0.9.9 y la candidata de 1.0.0. El usuario
  prueba en Minecraft; máximo cinco preguntas sin mediciones de rendimiento.

- [0.9.8-beta.2.1 · Automatic Block Orientation](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.2.1)
  publicada como prerelease en `245cbe0`. [Actions 52367555304](https://github.com/Ignncc/FinterLab/actions/runs/52367555304)
  correcta (211 biblioteca, 58 escena, 89 verificador; hay casos compartidos).
  Paquete y cuatro planos verificados por descarga pública. El usuario comunicó que los
  bloqueos por mirada o cara en beta.2 impiden usos deseados. No hay recuento
  completo. La corrección usa una Part del servidor integrado y un modo
  permisivo inicial. [Validación de beta.2.1](docs/0.9.8-beta.2.1.md) pendiente.
- [0.9.8-beta.2 · Block Orientation Update](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.2)
  publicada como prerelease en `d8a33cd`. [Actions 52349595231](https://github.com/Ignncc/FinterLab/actions/runs/52349595231)
  correcta (205 biblioteca, 58 escena, 89 verificador; hay casos compartidos).
  Paquete y cuatro planos verificados por descarga pública. Los puntos 12–15
  del [cuestionario original](docs/0.9.8-beta.2.md) retoman las cuatro pruebas
  sin realizar de beta.1.1.
- [0.9.8-beta.1.1 · Smart Placement Fix & Inventory Update](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.1.1)
  publicada como prerelease en `0a9b93f`. [Actions 52216559434](https://github.com/Ignncc/FinterLab/actions/runs/52216559434)
  correcta (193 biblioteca, 58 escena, 89 verificador; hay casos compartidos).
  `.hmod` y tres planos verificados por descarga pública. Informe recibido:
  20 pruebas, 15 correctas, 0 fallos, 4 sin probar y 1 omitida. J funciona
  con el holograma colocado; el informe de fallo fue un error del tester.
  Conservar atajos y F8. Pendientes en Minecraft: faltantes, consumo exacto,
  rechazos y reconexión. Sin mediciones exactas de FPS.
- El usuario comunicó para beta.1: 10 correctas, 1 fallo de activación,
  7 sin realizar y 2 omitidas. En capturas de 3.537 bloques se observaron
  48–67 FPS. Smart Placement sigue pendiente de validación completa.
- [0.9.8-beta.1 · Smart Placement](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.8-beta.1)
  publicada como prerelease en `2bcf018`. [Actions 52210988143](https://github.com/Ignncc/FinterLab/actions/runs/52210988143)
  correcta: 185 pruebas de biblioteca, 58 de escena y 89 del verificador
  (con solapamiento). Descargas públicas del `.hmod` y tres planos verificadas.
  Base `ccd9868` de `beta/0.9.7-rendering`;
  0.9.7 sigue en beta.2 sin estable. Se preservan la rama y sus etiquetas.
- Ver [contratos del SDK](wiki.md#colocación-asistida),
  [orden de las betas](ROADMAP.md) y [registro](DEVELOPMENT_STATUS.md).
  Cada beta requiere pruebas, prerelease con `.hmod`, cuestionario en Markdown
  y resultados antes de seguir. La autorización recibida cubre solo 0.9.8.

### Referencia 0.9.7

- Para consultar [`beta/0.9.7-rendering`](https://github.com/Ignncc/FinterLab/tree/beta/0.9.7-rendering),
  usar las [instrucciones](https://github.com/Ignncc/FinterLab/blob/beta/0.9.7-rendering/AGENTS.md)
  y el [estado de desarrollo](https://github.com/Ignncc/FinterLab/blob/beta/0.9.7-rendering/DEVELOPMENT_STATUS.md)
  de esa rama.
- [0.9.7-beta.2 — Gizmo & Placement Update](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.2)
  publicada como **prerelease**. La etiqueta `v0.9.7-beta.2` apunta a `00e6013`.
  La rama incluye documentación posterior. El `.hmod` y los tres planos de
  prueba se recuperan de Releases; `dist/` está ignorado por Git.
- [Actions 52180341524](https://github.com/Ignncc/FinterLab/actions/runs/52180341524):
  179 pruebas de biblioteca, 58 de escena y 89 del verificador, sin fallos.
  Hay casos compartidos. Pasaron la comprobación del SDK y `ci/check.py`.
  Simulación de 300.000 bloques: 293 tandas y cero secciones reconstruidas
  con la caché preparada. El banco mide CPU nativa y excluye WASM, servidor y GPU.
- **Pendiente de 0.9.7:** recoger los resultados de las
  [15 pruebas manuales de beta.2](docs/0.9.7-beta.2.md) en una copia de un
  mundo local. Priorizar F5/FOV y puntería, parpadeo entre holograma y terreno,
  cancelación, historial, recuperación de guía, FPS y memoria. Las 15 pruebas
  superadas y los 55–60 FPS con 300.000 bloques corresponden a **beta.1**.
  Registrar resultados por versión en `DEVELOPMENT_STATUS.md`.

## Arquitectura y funcionalidades

Rust 2024, mod WASM con cliente y servidor integrado. Archivos en `finterlab/src/`:

| Área | Punto de entrada y responsabilidades |
| --- | --- |
| Ciclo de vida e interfaz | `lib.rs` conecta los hooks con `State`, comandos `/flab`, HUD y cambios de mundo. `shortcuts.rs` protege la entrada al cerrar menús o chat. `shelf.rs` gestiona biblioteca, miniatura, filtros y acciones; `panel.rs` dibuja F8. `lang.rs` y `assets/finterlab/lang/` cubren español e inglés. |
| Planos | `format.rs` lee NBT acotado: Litematica multirregión, Sponge v1–3 y Alpha parcial; exporta Sponge v3. `clipboard.rs` captura selecciones y resuelve estados. `blueprint.rs` conserva paleta portátil, celdas en orden X, Z, Y, avisos, entidades y datos admitidos. |
| Vista y controles | `scene.rs` transforma posiciones, giros y reflejos con `Pose`. `gizmo.rs` y `render.rs` comparten la geometría de dibujo y selección. V mueve, R gira. `sections.rs` calcula superficies; `render.rs` agrupa los modelos y los entrega por vista. |
| Smart Outline | `outline.rs` reúne opciones, plantillas de aristas de la paleta y lote de líneas. `sections.rs` mantiene la visibilidad por celda. O reasignable, F8 → Render 3D. Solo las marcas de la guía determinan el color y la retirada. |
| Supervivencia | `guide.rs` lee terreno. `survival.rs` calcula progreso, capas, conflictos y navegación. `resume.rs` y `resume_data.rs` guardan la guía comprimida por carpeta del mundo y dimensión. Al reanudar se vuelve a observar el mundo. |
| Smart Materials | `materials.rs` mantiene los ingredientes por paleta y actualiza el plano y una capa con las marcas de `Guide::walk`. `supplies.rs` consulta las 36 ranuras al ver la lista, conserva el recuento durante intercambios y gestiona iconos, búsqueda, orden, preferencias y TSV. [Contratos](wiki.md#smart-materials). |
| Colocación asistida | `smart.rs` vincula la mira del juego con la celda adyacente, elige la ranura e intenta un solo uso voluntario. `Guide::scan_priority` relee hasta ocho destinos distintos. J reasignable, `smart_placement` apagada inicialmente. |
| Orientación | `orientation.rs` clasifica la paleta transformada. `orient_use.rs` confirma `finterlab:orientation` v1 y propone propiedades mediante `BlockPart::state_for_placement` solo durante el clic real del propietario local. `smart_orientation` y `smart_visual` activadas inicialmente bajo Smart, `smart_strict` apagada. [Contratos y límites](wiki.md#orientación-automática-de-beta21). |
| Reposición | `inventory.rs` compara ambas ranuras y el cursor en el servidor integrado mediante `finterlab:inventory` v1. `smart_slot`: 1–9, inicialmente 9; 0 desactiva el intercambio. Las lecturas del menú se realizan al final del ciclo de servidor. |
| Creativo | `bridge.rs` valida y transporta solicitudes por `finterlab:arch` v9. `placement.rs` gestiona comprobación, escritura, entidades, restauración e historial. `progress.rs` valida las tandas y mantiene los contadores y la máscara temporal del cliente. |

## Sistemas que deben preservarse

- **Permisos y datos:** solo el propietario local, en creativo, a solas y en
  la dimensión correcta puede editar. Conservar la validación del servidor,
  las comprobaciones de altura, bordes, carga, jugador y contenido protegido.
  El seguimiento de supervivencia es de solo lectura (hasta 192 consultas de
  bloques por ciclo contando la comprobación al pulsar). La asistencia opcional
  solo usa la interacción oficial en guía local fijada. Conservar alcance,
  cara real, reglas del servidor y una pulsación por intento. Nunca contar como
  éxito un envío encolado ni reintentar automáticamente. La única reposición
  autorizada es un `swap_inventory_slots` oficial con una ranura de mochila
  y otra de barra. Un intercambio a la vez, comprobaciones antes y después,
  proteger herramientas y componentes y cancelar el uso ante cualquier duda.
  Revalidar objetivo, apoyo, material y paleta durante la reposición y al
  confirmar orientación. No exigir la mirada para familias automáticas.
  Casos manuales: clic original en permisiva y bloqueo antes de intercambiar
  en estricta. Proponer solo las propiedades admitidas del mismo bloque;
  respetar permisos, obstrucción, estado ambiental y conexiones del juego.
  No usar cadenas de clics, mover el cursor ni revertir a ciegas.
  Enter fija la guía o cambia de capa en supervivencia y coloca en
  creativo. Conservar Inicio, las reasignaciones y el ratón fuera del gizmo.
- **Compatibilidad:** una celda cero puede ser aire, una omisión o un hueco
  entre regiones. Ni borrar terreno ni marcar sobrantes a partir de ese dato.
  Preservar los avisos, las guías antiguas, las ranuras y los formatos.
  Usar estados portátiles y datos tipados; excluir NBT arbitrario y eventos.
  Respetar los presupuestos de entrada (16 MiB), descompresión, celdas y
  transferencia (64 MiB cada uno). La memoria del plano depende de su volumen.
- **Edición:** comprobar el destino antes de escribir. Distinguir exclusiones
  de escrituras confirmadas por relectura. El servidor procesa 4.096 unidades
  por paso, hasta 1.024 escrituras simples. Mantener la secuencia, la pose
  inmóvil, el reintento de un único mensaje ante `Backpressure` y el progreso
  por tanda. Una colocación ocupa un paso de los ocho del historial de sesión.
  `/flab cancel` permite restaurar hasta que se creen entidades; después hay
  que esperar el resultado y usar Ctrl+Z. Respetar cambios ajenos al revertir.
  Cerrar el mundo durante la operación puede dejar cambios parciales.
- **Renderizado:** conservar secciones de 16³, preparación diferida por
  cercanía, recorte por campo visual, máscaras de caras internas, descarte
  de caras posteriores cuando proceda y lotes reutilizables por modelo.
  Parchear la celda y sus vecinos incluso entre secciones. Mantener separadas
  vista libre, guía y colocación. El holograma temporal usa alfa 128/255 y
  un bit por celda retirada; no sobrescribir las preferencias. Liberar el
  estado temporal al terminar y las cachés al descargar el mundo.
- **Gizmo:** usar profundidad del pivote y proyección de la cámara activa
  para dibujo y selección (F8: 60–140 %). Mantener el arrastre en bloques,
  el pivote real y los giros de 90°. Antes de cambiar estos sistemas,
  reproducir el problema, añadir pruebas y comparar con la base publicada.

## Restricciones de Horizon

- Nightly `c666da0ce8ba97d5542e9d321d40f9df10455e29`, API `0.2`, `side = "both"`,
  única capacidad `registries`. Contrastar `finterlab/Cargo.toml`,
  `finterlab/horizon-mod.toml`, `HORIZON` del workflow y `ci/check.py`.
  No introducir código nativo, llamadas internas, ejecución de comandos del
  juego, escritura directa de inventario ni control forzado de cámara o ratón.
- Hay **16.384 instancias compartidas por vista**. Al agotarlas puede faltar
  geometría; conservar el plano completo para colocar y exportar. Una máscara
  no nula afecta a la ruta de instanciación; el motor ordena transparencias.
  El ordinal de `BlockState` no es un `BlockStateId` global. Mantener modelos
  del paquete y alternativas para recursos ausentes. Consultar las
  [fuentes del SDK y decisiones de rendimiento](docs/rendering.md).

## Perfil y criterio de ingeniería
Actuar como un ingeniero sénior especializado en Rust, WebAssembly, gráficos 3D y arquitectura de software. Priorizar la calidad sobre la velocidad.

## Reglas permanentes
- Todo el desarrollo debe realizarse en la nube.
- Utilizar GitHub Actions para las compilaciones.
- Distribuir las betas mediante GitHub Releases con su archivo `.hmod`.
- Incluir un resumen de cambios y una guía de pruebas en cada beta.
- Mantener la compatibilidad con Minecraft Horizon.
- Priorizar estabilidad, rendimiento y calidad del código.
- No publicar versiones estables sin mi autorización.
- No eliminar funcionalidades existentes sin justificación.

## Contexto del proyecto
- FinterLab es un mod para Minecraft Horizon (WASM) construido con el SDK de Horizon.
- Versión/metadata principal: `finterlab/horizon-mod.toml` y `finterlab/Cargo.toml` deben mantenerse coherentes.
- El artefacto distribuible es un archivo `.hmod` (por ejemplo `dist/finterlab-<version>.hmod`).
- La documentación de usuario principal está en `README.md` y `finterlab/README.md`.

## Flujo de trabajo y entregas

1. En Codespaces, seguir [preparación, pruebas y publicación](DEVELOPMENT_STATUS.md).
   Para una nueva beta sincronizar versión en los dos manifiestos y
   `finterlab/Cargo.lock`, ambos README, `CHANGELOG.md` y notas en `docs/`.
   Revisar `git diff --check`, pruebas y cambios antes del commit y push.
2. Solo distribuir el `.hmod` generado por [GitHub Actions](.github/workflows/wasm.yml)
   con `cargo horizon-mod build --wasm`. Exigir éxito de `build` y
   `plan-checker` para el SHA exacto. Verificar el paquete con el SDK y
   `ci/check.py`. El verificador usa el plano universal en `plan-checker`.
3. Para una beta autorizada descargar el artefacto, cotejar el SHA-256 del
   `.hmod` con el registro de Actions y publicar en GitHub Releases como
   prerelease sobre ese commit. Incluir cambios, Nightly, pruebas realizadas,
   límites, guía manual con resultados esperados y enlace directo. Verificar
   etiqueta, adjuntos y descargas públicas.
4. Anotar avance, decisiones, versión, pruebas, riesgos y siguiente paso en
   `DEVELOPMENT_STATUS.md`. Actualizar este resumen si cambia la base.
   Hacer commits descriptivos y comprobar que el remoto coincide con la rama.

## Calidad y compatibilidad
- Priorizar siempre estabilidad y rendimiento en mundos reales (carga, colocación, deshacer/rehacer, guías, render/holograma).
- Mantener compatibilidad con la versión/SDK de Horizon fijada por el proyecto salvo actualización explícita y validada.
- No eliminar comandos, flujos, formatos soportados ni comportamientos existentes sin justificación técnica documentada.
- Si una limitación o compromiso es necesario, dejarlo documentado con impacto y mitigación.

## Cambios de código y documentación
- Mantener consistencia con la estructura y estilo del código Rust existente en `finterlab/src/`.
- Cuando se cambie comportamiento visible, actualizar la documentación relevante (`README.md` y/o `finterlab/README.md`) en el mismo cambio.
- No introducir dependencias, permisos o llamadas innecesarias; conservar el enfoque de seguridad y mínimo privilegio del mod.

## Estándares obligatorios de desarrollo
1. Analizar la arquitectura y el código existente antes de implementar cambios.
2. No inventar APIs, métodos ni funcionalidades del SDK de Horizon. Verificar su existencia en el código fuente o documentación oficial.
3. Priorizar soluciones robustas, mantenibles y eficientes.
4. Evitar código duplicado, dependencias innecesarias y soluciones temporales.
5. Investigar la causa raíz de cada error en lugar de ocultar sus síntomas.
6. Gestionar correctamente errores, límites, archivos inválidos y casos extremos.
7. Evitar panic, unwrap y expect injustificados en Rust.
8. Revisar asignaciones de memoria, operaciones repetitivas y cuellos de botella del renderizado.
9. Ejecutar las validaciones existentes, pruebas y comprobaciones de compilación antes de publicar.
10. Revisar críticamente el diff final y buscar regresiones introducidas por los cambios.
11. Mantener compatibilidad con las funcionalidades existentes.
12. No declarar que una función está corregida si no se ha verificado. Diferenciar pruebas automatizadas de pruebas dentro de Minecraft.
13. No publicar una beta si la compilación o las validaciones obligatorias fallan.
14. Trabajar mediante cambios pequeños y commits descriptivos, evitando reescrituras innecesarias.
15. Mantener toda la ejecución y compilación en la nube.
