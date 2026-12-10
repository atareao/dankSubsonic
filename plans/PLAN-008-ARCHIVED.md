# PLAN-008 (ARCHIVED) — Reflejar en MPRIS los cambios de shuffle/loop de mpv

- Issue: n/a — el directorio no es repo git.
- OpenSpec change: `mpris-loop-shuffle-propagation` → archivado como
  `2026-12-09-mpris-loop-shuffle-propagation` (capabilities `mpris` + `daemon-status`).
- Doc: `docs/mpris-loop-shuffle-propagation.md`.

## Objetivo
`handle_mpv_event` debía reflejar en MPRIS los cambios de `shuffle`/`loop-playlist` de mpv. La
verificación e2e reveló que `loop-playlist` es una *choice* en mpv 0.42 (`false`/`"no"` off;
`"inf"`/`"force"`/`true` on), no bool → se amplió el alcance para corregir el parseo en el state y
en MPRIS.

## Tareas
- [x] RED: tests puros del helper `loop_playlist_enabled` (events.rs), del mapeo MPRIS (main.rs) y de `update_state_from_event` (controller.rs), incluido el dominio string.
- [x] GREEN: helper puro compartido; brazos `shuffle`/`loop-playlist` en `handle_mpv_event`; fix del arm `loop-playlist` en el controller.
- [x] REFACTOR: clippy `-D warnings` + fmt limpios.
- [x] AUDIT: `@rust-reviewer` PASS.
- [x] e2e real (mpv IPC): `shuffle true` → MPRIS `Shuffle=true`; `loop-playlist "inf"/"force"` → `LoopStatus="Playlist"` y `/api/status loopMode="Playlist"`; `"no"/false` → `"None"`.
- [x] Docs + archivo del change + HANDOFF.

## Límites
- `LoopStatus="Track"` fuera de alcance (mpv solo expone `loop-playlist`, no `loop-file`).

## Decisión clave
Helper puro `loop_playlist_enabled` compartido por controller y mapeo MPRIS; `MpvState.loop_playlist`
se mantiene `bool` (modelo on/off suficiente para estado y MPRIS).
