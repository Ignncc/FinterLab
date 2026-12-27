# AGENTS.md — FinterLab

## Alcance
Estas instrucciones aplican a todo el repositorio de FinterLab (`/workspaces/FinterLab`).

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
- Trabajar en cambios pequeños, verificables y seguros; evitar regresiones y cambios innecesarios.
- Antes de dar por lista una entrega, revisar que el cambio preserve la compatibilidad con Horizon y no rompa funcionalidades existentes.
- Las compilaciones oficiales se generan en GitHub Actions (`.github/workflows/wasm.yml`), no en entornos locales como fuente de distribución.
- El workflow actual construye con `cargo horizon-mod build --wasm`, ejecuta pruebas/checks y valida el paquete con `ci/check.py`.
- Para betas publicadas en GitHub Releases:
  - Adjuntar el archivo `.hmod` listo para usar.
  - Incluir en la publicación un resumen de cambios claro.
  - Incluir en la publicación una guía de pruebas concreta (pasos y resultados esperados).
  - Marcar la publicación como prerelease/beta cuando corresponda.

## Calidad y compatibilidad
- Priorizar siempre estabilidad y rendimiento en mundos reales (carga, colocación, deshacer/rehacer, guías, render/holograma).
- Mantener compatibilidad con la versión/SDK de Horizon fijada por el proyecto salvo actualización explícita y validada.
- No eliminar comandos, flujos, formatos soportados ni comportamientos existentes sin justificación técnica documentada.
- Si una limitación o compromiso es necesario, dejarlo documentado con impacto y mitigación.

## Cambios de código y documentación
- Mantener consistencia con la estructura y estilo del código Rust existente en `finterlab/src/`.
- Cuando se cambie comportamiento visible, actualizar la documentación relevante (`README.md` y/o `finterlab/README.md`) en el mismo cambio.
- No introducir dependencias, permisos o llamadas innecesarias; conservar el enfoque de seguridad y mínimo privilegio del mod.
