# FinterLab · continuidad de 0.9.7-beta.1

Repositorio `Ignncc/FinterLab`, rama `beta/0.9.7-rendering`. Base publicada:
`0173ea9` (0.9.6-beta.4, Actions 52137911911, correcta). SDK fijado:
Horizon Nightly `c666da0ce8ba97d5542e9d321d40f9df10455e29`, API 0.2.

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
  verificables para esta rama. El enlace ignorado del SDK apunta a un
  directorio temporal ausente; restaurar la revisión exacta para probar en Codespaces.

## Revisión técnica y primera validación

- Restaurado el SDK en Codespaces desde `codeload.github.com/horizon-rust/horizon/tar.gz/c666da0ce8ba97d5542e9d321d40f9df10455e29`
  (extraer en `/tmp/opencode/horizon/` para el enlace existente). Rust 1.101.0:
  164 pruebas recuperadas correctas. El banco original pasó; ampliar con planos dispersos,
  un cubo mayor y prueba de edición sobre interior comprimido.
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
  Siguiente: diferir por completo las secciones fuera de cámara sin perder
  la contabilidad de la vista previa creativa; verificar limpieza de recursos.

## Recorte antes de construir

- `a987c97` guarda los lotes y el indicador de error. Se añadieron construcción
  diferida y prioridad por cercanía en `sections.rs`. Los bloques sin clasificar
  se contabilizan como fuera de cámara únicamente cuando ya están preparadas
  todas las secciones visibles, a partir del total validado en el plano.
- 31 pruebas de secciones y renderer correctas en Codespaces. Banco ampliado:
  calienta la caché completa sin recorte y activa la proyección al medir el
  movimiento. Última tarea antes de empaquetar: comprobar ocho ciclos de
  importación, caché, borrado y liberación del estado al descargar el mundo.

## Candidata para Actions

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
- Pendiente: comprobar los dos trabajos de Actions, auditar el artefacto
  descargado, guardar métricas y publicar únicamente como prerelease.
  No hay pruebas dentro del juego ni medidas de GPU/FPS en este entorno.

## Reanudar

```sh
git status -sb
git log -5 --oneline
gh run list --branch beta/0.9.7-rendering --limit 3
gh run view 52172320250
gh release list --limit 3
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --locked --manifest-path finterlab/Cargo.toml --lib
rustc --edition=2024 --cfg test -O tools/render_bench.rs -o /tmp/opencode/render_bench
/tmp/opencode/render_bench
```

Si falta `.horizon/sdk/api`, usar el SDK fijado en `finterlab/Cargo.toml`.
El flujo `.github/workflows/wasm.yml` construye el WASM, valida el paquete
con el SDK y `ci/check.py` y ejecuta el verificador independiente de planos.
