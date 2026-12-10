# PLAN-006 — Emitir PropertiesChanged para LoopStatus/Shuffle/Volume (MPRIS)

- Issue: n/a — el directorio no es repo git (gitflow/PR no aplican; ver HANDOFF.md).
- OpenSpec change: `emit-props-loop-shuffle-volume` → archivado como
  `2026-12-09-emit-props-loop-shuffle-volume`.
- Doc: `docs/emit-props-loop-shuffle-volume.md`.

## Objetivo
El daemon MPRIS `dank-subsonic-daemon` debe emitir `PropertiesChanged` para `LoopStatus`,
`Shuffle` y `Volume` (además de `PlaybackStatus`/`Metadata`), con TDD y sin señal duplicada.

## Tareas
- [x] RED: tests de bus para `set_loop_status_value`/`set_shuffle_value`/`set_volume_value` +
  test D-Bus `dbus_set_volume_…` con aserción anti-duplicado.
- [x] GREEN: variantes `PropertyChange::{LoopStatus,Shuffle,Volume}`; emisión en setters internos;
  setters de interfaz `async` sin emisión manual (auto-emisión de `zbus`).
- [x] REFACTOR: clippy `-D warnings` y fmt limpios; `#[allow(dead_code)]` justificados.
- [x] AUDIT: `@rust-reviewer` PASS.
- [x] e2e: `cargo test` 89/89; build release; daemon reinstalado `active`; API OK;
  `PropertiesChanged` observado para `Volume` y `LoopStatus` vía `dbus-monitor`.
- [x] Docs + archivo del change + HANDOFF.

## Incidencia relevante
`zbus` auto-emite `<prop>_changed` en propiedades de lectura/escritura; añadir emisión manual en
los setters de interfaz producía señal DUPLICADA. Corregido: emisión manual solo en setters
internos. Spec/diseño ajustados y revalidados antes del GREEN.
