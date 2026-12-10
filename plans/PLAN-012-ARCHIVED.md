# PLAN-012 — playlist-pos-1 re-deriva is_playing (playlist-pos-rederive-playback)

- **Issue GitHub:** n/a (el directorio NO es repo git; gitflow/PR no aplican).
- **Change OpenSpec:** `openspec/changes/playlist-pos-rederive-playback/`.
- **Fecha:** 2026-12-09.

## Objetivo

Corregir que el evento `playlist-pos-1` (cambio de pista) no re-derivaba `is_playing` ni
sincronizaba MPRIS, dejando el `PlaybackStatus`/status HTTP desincronizado hasta otro evento.

## Alcance

- Nueva variante `MprisUpdate::RecomputePlaybackStatus` y mapeo `"playlist-pos-1"` (pos válida ≥1) en
  `mpris_update_for_mpv_event`.
- Rama `"playlist-pos-1"` de `handle_mpv_event`: tras el comportamiento actual, `apply_playback_state`
  para re-derivar `is_playing` y sincronizar MPRIS.

## Fuera de alcance

- Regla de derivación (`derive_is_playing`), `merge_status`, otras ramas, lógica de cola, HTTP API.

## Tareas (TDD)

1. RED: test puro del mapeo (`mpris_update_for_mpv_event("playlist-pos-1", 1)` →
   `RecomputePlaybackStatus`; `0`/`-1`/no-entero → `None`).
2. GREEN: variante + mapeo + `apply_playback_state` en la rama.
3. REFACTOR: clippy `-D warnings`, `cargo fmt --check`.
4. E2E: `cargo test`, `build --release`, reinstalar con servicio detenido, cambio de pista con mpv
   vivo observando `/api/status` y `dbus-monitor PlaybackStatus`; auditoría `@rust-reviewer`.
5. Cierre: `openspec archive`; `docs/playlist-pos-rederive-playback.md`; `HANDOFF.md`; plan archivado.

## Criterios de aceptación

- El cambio de `playlist-pos-1` (pos válida) dispara recomputación de `is_playing` y MPRIS coherente.
- Posición inválida no dispara recomputación.
- `cargo test` verde; clippy `-D warnings` y fmt limpios; e2e coherente.

## Riesgos

- Redoble idempotente de recomputación si luego llega `duration` → sin efecto observable
  (ver `design.md`).
