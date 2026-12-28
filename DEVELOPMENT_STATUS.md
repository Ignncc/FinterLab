# FinterLab · continuidad de 0.9.7-beta.2

Repositorio `Ignncc/FinterLab`, rama `beta/0.9.7-rendering`. Base de beta.2:
`e693552` (0.9.7-beta.1, Actions 52172320250, correcta). SDK fijado:
Horizon Nightly `c666da0ce8ba97d5542e9d321d40f9df10455e29`, API 0.2.

## 0.9.7-beta.2 · Gizmo & Placement Update

- **[Prerelease pública verificada](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.2)**.
  La etiqueta `v0.9.7-beta.2` apunta al commit compilado `00e6013`.
  [Descarga directa del mod](https://github.com/Ignncc/FinterLab/releases/download/v0.9.7-beta.2/finterlab-0.9.7-beta.2.hmod).
  Verificados los hashes y descargados los cuatro adjuntos sin autenticación:
  el mod coincide byte a byte con Actions y los tres planos con los ensayados.
  Notas idénticas a `docs/0.9.7-beta.2.md`. Solo se publicó la beta.
- **Pendiente:** las 15 pruebas de beta.2 en Minecraft. Revisar en especial
  la selección con F5, profundidad y parpadeo durante la sincronización,
  cancelación en un mundo de prueba, FPS y RAM/VRAM con 300.000 bloques.
  Mantener el mundo abierto hasta recibir el resultado de cada operación.
- Rama recuperada limpia `beta/0.9.7-rendering`, sincronizada en `eca0b09`.
  Se conserva el renderer de `e693552`, la Nightly y la API indicadas arriba.
- **Resultado comunicado por el usuario para beta.1:** 15 pruebas manuales
  superadas sin fallos detectados en Minecraft. Plano de 300.000 bloques:
  antes 9–12 FPS, con beta.1 55–60 FPS. Es una medición del usuario en su
  equipo, no una medición de beta.2 ni del banco sintético.
- Escala visual implementada en `scene.rs`, `gizmo.rs`, `render.rs`, `lib.rs`:
  diámetro frontal de los aros 36 % de la altura de pantalla, grosor en
  píxeles según `WorldLine` del SDK. Detección con rayo normalizado; el
  arrastre sigue en bloques. 45 pruebas existentes de escena, gizmo y
  renderer correctas y una nueva prueba a 2–512 bloques, FOV 35/70/105°,
  ambos sentidos y precisión de traslación y giro. Sin prueba en Minecraft.
- `98499d2` guarda el gizmo. `placement.rs` ya distingue exclusiones de
  preflight y escrituras con relectura correcta. Se agregó cancelación por
  el rollback existente antes de crear entidades y una transformación
  inversa en `scene.rs`. 23 pruebas del motor de colocación correctas:
  incluyen cancelación, cambios ajenos y escritura sin efecto.
- `e36f826` guarda la transacción. Integración en `bridge.rs`, `progress.rs`,
  `lib.rs`, `render.rs` y `sections.rs`: canal tipado v9, informes por tanda,
  máscara de un bit por celda, HUD y `/flab cancel`. El color temporal
  se separa de las pruebas de visibilidad del modo sólido. `guide.rs` y
  `shelf.rs` impiden reemplazar la operación activa. Pasan 173 pruebas de
  biblioteca en Codespaces tras la integración inicial.
- `8b597c5` guarda el canal y el holograma. F8 → Render 3D permite ajustar
  el tamaño de los controles entre 60 y 140 % en ambos modos. Pasan 45
  pruebas de panel, render y atajos, incluida la puntería descentrada con
  tres posiciones de cámara simuladas. Falta la comprobación de F5 real.
- `eb9f29a` guarda el ajuste. En Codespaces pasan **179 pruebas de biblioteca**
  y **89 del verificador** (hay solapamiento). Mundo simulado y mensajes
  tipados de Horizon para 23, 13.824 y 300.000 bloques. Comprobados errores,
  pausas, cancelación y liberación, caras recién expuestas y 48 orientaciones.
  Se reintenta un único mensaje cuando Horizon indica cola llena.
- El primer banco reveló trabajo extra durante la preparación. Se separó la
  clasificación de vista libre, guía y colocación al entrar en cada sección.
  Cinco ejecuciones por versión en Codespaces, 300.000 bloques sólidos:
  mediana de visita con cámara móvil 106,82 → 105,35 µs; preparación
  completa 6,603 → 6,801 ms. Misma geometría. En 293 tandas de 1.024 o
  menos, 0,195 ms de mediana por parche y visita, cero secciones rehechas
  tras calentar la caché. CPU nativa sintética, sin medición en Minecraft.
- `6b37002` guarda las pruebas y el banco de colocación. Actualizados los
  manifiestos, Cargo.lock, ambos README y CHANGELOG para 0.9.7-beta.2.
- Compilación oficial de `00e60130d04a2b1435490f64fd3bce4bde7d3a28`:
  [Actions 52180341524](https://github.com/Ignncc/FinterLab/actions/runs/52180341524)
  correcta en `build` y `plan-checker`. 58 pruebas de escena, 179 de biblioteca
  y 89 del verificador correctas, `cargo horizon-mod check` y `ci/check.py` OK.
  WASM de 17.810.771 bytes; `.hmod` de 4.337.912 bytes. Auditoría independiente:
  coinciden los 19 archivos Rust, el README, idiomas, SDK, permisos y hashes.
  SHA-256 del `.hmod`: `5e69fa994c043cd36d5e41c13addc91f428f77bdf63bd3e0bc2ed5d2e32ea295`.
  En Actions, 293 tandas de geometría de colocación: 127,66 µs de mediana,
  143,94 µs p95, 37.504 bytes de máscara y cero secciones reconstruidas.
  El verificador de la candidata recorrió los tres `.schem` de prueba en
  ocho poses, incluido historial y Survival, y conservó el contenido Sponge
  descomprimido al reexportar. [Método y mediciones](docs/rendering.md).
  [Notas y 15 comprobaciones manuales](docs/0.9.7-beta.2.md).

## 0.9.7-beta.1 · beta publicada y probada

- [Prerelease `v0.9.7-beta.1`](https://github.com/Ignncc/FinterLab/releases/tag/v0.9.7-beta.1)
  sobre **`e693552`**, último cambio del mod. Los commits posteriores son
  documentación. [Descarga directa](https://github.com/Ignncc/FinterLab/releases/download/v0.9.7-beta.1/finterlab-0.9.7-beta.1.hmod)
  verificada sin autenticación, idéntica byte a byte al archivo de Actions.
  GitHub confirma `isPrerelease=true`, `isDraft=false`, los cuatro adjuntos
  y la etiqueta en el commit compilado. No hay entrega estable autorizada.
- [Cuestionario de beta.1](docs/0.9.7-beta.1.md). No se comunicaron cifras
  de RAM, VRAM ni tiempos separados de CPU y GPU.
- **Decisiones:** conservar 16³, con recorte por caja y caché de CPU. El
  presupuesto compartido de Horizon puede dejar vistas parciales. Siguen
  las aproximaciones cuando falta un modelo. Se descartaron la fusión de
  caras con UV incompatibles y la oclusión por software sin una fuente
  fiable de visibilidad. Ver [arquitectura y mediciones](docs/rendering.md).

## Recuperación · 27 de diciembre de 2026

- Último commit recuperado `1e51e13`: `lib.rs`, `panel.rs`, `shelf.rs`,
  traducciones y ajustes persistentes de sólido/holograma, caras, cámara e intensidad.
- `ce1e9e3`: `render.rs`, `guide.rs`, `survival.rs`, `lib.rs`: lotes de
  modelos, poses, parches de vecinos, indicadores de guía y reutilización.
- `8676948`: `sections.rs`, `scene.rs`: máscaras locales, secciones,
  matriz de cámara, construcción progresiva y pruebas. El botón Todas las
  capas, Home configurable y `/flab layer all` ya existían en la base.
- Sin seguimiento previo en este documento ni ejecución de Actions para
  0.9.7. Se recuperaron también cambios pendientes en `sections.rs` (compactar
  interiores), `.github/workflows/wasm.yml` y `tools/render_bench.rs` (CPU).
  Manifiestos aún en 0.9.6-beta.4 al recuperar. Sin resultados previos
  verificables para esta rama. El enlace ignorado del SDK apuntaba a un
  directorio temporal ausente al recuperar el entorno.

## Revisión técnica y primera validación

- Restaurado el SDK en Codespaces desde `codeload.github.com/horizon-rust/horizon/tar.gz/c666da0ce8ba97d5542e9d321d40f9df10455e29`
  (extraer en `/tmp/opencode/horizon/` para el enlace existente). Rust 1.101.0:
  164 pruebas recuperadas correctas. El banco original pasó y se amplió con planos
  dispersos, un cubo mayor y prueba de edición sobre interior comprimido.
- `camera_read.rs` usa matrices por columnas, proyección Z invertida y efectos de cámara.
  `host/draw.rs`, `world_geometry.rs` y `native_custom_geometry.rs`: 16.384 instancias
  visibles compartidas; se paga el envío WASM aun si Horizon luego recorta. Alpha
  menor que 255 fuerza translucidez. Una máscara distinta de cero elige CPU.
  `block_state_model` exige un ID numérico global, distinto del ordinal de
  `BlockState` obtenido por nombre. Mantener los modelos registrados del pack.
- `Mark::Excess` cubre cantidades sobrantes. Conservar la exclusión de celdas cero:
  aire, saltos y huecos entre regiones comparten representación.

## Caché y lotes

- `8bbd394`: banco en Actions, seis pruebas de secciones correctas en Codespaces.
  Se mantiene 16³ como compromiso: en 100×30×100 macizo el lado 8 fue
  más rápido al mover la cámara; en la versión dispersa el 16 consumió
  menos memoria y tiempo que el 8. En 128³ el 32 retuvo más memoria.
- Implementado: reutilizar lotes completos si cámara, capa, ajustes, capacidad
  y geometría coinciden; resolver una sola vez las rutas compartidas, evitar
  asignaciones en interiores y mostrar el error del HUD en modo sólido.
  Los cambios de opacidad por revisión de celdas en guía transparente
  exigen recalcular el color al preparar sus instancias.
- Se corrigió la conversión de `Identifier::parse` (`Result`) y la expectativa
  del test con la cámara dentro de una capa (se conservan ambas tapas).
  167 casos pasaron en la primera ejecución y el restante pasó tras el ajuste.

## Recorte antes de construir

- `a987c97` guarda los lotes y el indicador de error. Se añadieron construcción
  diferida y prioridad por cercanía en `sections.rs`. Los bloques sin clasificar
  se contabilizan como fuera de cámara únicamente cuando ya están preparadas
  todas las secciones visibles, a partir del total validado en el plano.
- 31 pruebas de secciones y renderer correctas en Codespaces. Banco ampliado:
  calienta la caché completa sin recorte y activa la proyección al medir el
  movimiento. Se añadieron ocho ciclos de importación, caché, borrado
  y liberación del estado al descargar el mundo.

## Compilación y verificación de la beta

- `07a02b2`: cacheado diferido y prueba de ocho ciclos correcta. Actualizados
  ambos README, CHANGELOG, `Cargo.toml`, `Cargo.lock` y `horizon-mod.toml`.
  `show_setting_when_choice` condiciona también la opacidad en Opciones → Mods.
- **170 pruebas de biblioteca correctas en Codespaces** con el SDK fijado.
  El banco CPU terminó correctamente. `git diff --check` limpio.
- Commit de la candidata: `e693552b97ba0b09ebc1c26be19ac40dd0b6293c`,
  publicado en la rama. [Actions 52172320250](https://github.com/Ignncc/FinterLab/actions/runs/52172320250).
- `docs/rendering.md` documenta decisiones, contrato del SDK y mediciones.
  `docs/0.9.7-beta.1.md` reúne las notas y el cuestionario. Comparación en
  Codespaces: el muestreo original de `0173ea9` produjo 3.176 copias y
  3.456 caras de cubo en 24³. El sólido frontal dio 576 copias y 576 caras.
  Son estimaciones de geometría previas al motor, sin prueba de FPS.
- Los ejemplos de `dist/` (23, 13.824 y 300.000 bloques) pasaron el
  verificador de planos con ocho poses, historial simulado, Survival y
  reexportación Sponge sin cambios al descomprimir. Son archivos de datos
  opcionales, ajenos a la compilación del mod.
- Actions **correcta**: `build` (WASM de 17.783.743 bytes, 56 pruebas de
  escena y 170 de biblioteca, comprobación del SDK y `ci/check.py`) y
  `plan-checker` (87 pruebas, 300.000 bloques, entradas dañadas, medidas
  CPU y verificador WASI). Los conjuntos se solapan. Comparados los 18
  fuentes Rust, documentación, idiomas y hashes del `.hmod` descargado
  con el commit compilado. 4.313.747 bytes, SHA-256
  `008f2a826e10faa7e2c528eb6d3ff72c9547ab5fe57a7e504e51ad29bcc448a1`.

## Reanudar

```sh
git status -sb
git log -5 --oneline
gh run list --branch beta/0.9.7-rendering --limit 3
gh run view 52180341524
gh release view v0.9.7-beta.2
git diff v0.9.7-beta.2..HEAD -- finterlab/ ci/ .github/ tools/
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --locked --manifest-path finterlab/Cargo.toml --lib
rustc --edition=2024 --cfg test -O tools/render_bench.rs -o /tmp/opencode/render_bench
/tmp/opencode/render_bench
```

Si falta `.horizon/sdk/api`, usar el SDK fijado en `finterlab/Cargo.toml`.
El flujo `.github/workflows/wasm.yml` construye el WASM, valida el paquete
con el SDK y `ci/check.py` y ejecuta el verificador independiente de planos.
