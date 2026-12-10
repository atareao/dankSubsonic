# PLAN-009 (ARCHIVED) — Soportar LoopStatus="Track" (loop-file) en MPRIS y estado

- Issue: n/a — el directorio no es repo git.
- OpenSpec change: `loopstatus-track` → archivado como `2026-12-09-loopstatus-track`
  (capabilities `mpris` + `daemon-status`).
- Doc: `docs/loopstatus-track.md`.

## Objetivo
Completar el soporte de `LoopStatus` (MPRIS): observar `loop-file` (`no`/`inf`) y combinar con
`loop-playlist` (`no`/`inf`/`force`) para soportar `"Track"`/`"Playlist"`/`"None"` en ambos sentidos y
en `/api/status loop_mode`. Precedencia `Track` > `Playlist`.

## Tareas
- [x] RED: tests puros `loop_property_enabled` (con `allow_force`), `derive_loop_status`, `mpris_update_for_mpv_event` (RecomputeLoopStatus), arm loop-file, `merge_status`.
- [x] GREEN: helper genérico + `derive_loop_status` + `set_loop_file`; `MpvState.loop_file`; observación id 9; forward recomputa desde `mpv.get_state()`; reverse escribe ambos toggles.
- [x] REFACTOR: clippy `-D warnings` + fmt limpios.
- [x] AUDIT: `@rust-reviewer` PASS.
- [x] e2e forward (mpv IPC): `loop-file inf`→`Track`; `loop-playlist inf`→`Playlist`; ambas inf→`Track`; off→`None` (MPRIS + `/api/status`).
- [x] e2e reverse (dbus-send `LoopStatus`): `Track`→(loop-file inf, loop-playlist false); `Playlist`→inverso; `None`→ambas off.
- [x] Docs + archivo del change + HANDOFF.

## Límites
- `"force"` no es válido para `loop-file` (modelado con `allow_force`).

## Decisión clave
Forward recomputa el `LoopStatus` combinado desde el `MpvState` vivo (el controller lo actualiza antes
de reenviar el evento) porque depende de dos propiedades; lógica pura centralizada en `derive_loop_status`.
