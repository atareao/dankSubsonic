# Design

## Context

`handle_mpv_event` (`daemon/src/main.rs:232-347`) procesa `MpvEvent`. Ramas que re-deriven
`is_playing` vía `apply_playback_state` (`main.rs:385-401`): `"duration"` (:253-261), `"pause"`
(:262-270), `"idle-active"` (:309-316), `StartFile` (:322-335), `Idle` (:336-344). La rama
`"playlist-pos-1"` (:296-308) solo hace `queue_sync.set_index`/`on_track_started` y actualiza
`current_track`/`duration_ms`; no llama a `apply_playback_state`.

El mapeo puro `mpris_update_for_mpv_event(name, data) -> Option<MprisUpdate>` (`main.rs:431-438`)
ya traduce `"shuffle"` → `MprisUpdate::Shuffle(bool)` y `"loop-file"`/`"loop-playlist"` →
`MprisUpdate::RecomputeLoopStatus`; se testea sin mpv. Enum `MprisUpdate` en `main.rs:421-424`.

`apply_playback_state` deriva con `derive_from_state` (usa `derive_is_playing` + duración conocida
con fallback a `status.duration_ms`, `main.rs:349-378`), mapea la etiqueta con
`playback_status_label` (`"Playing"`/`"Paused"`/`"Stopped"`) y llama `set_playback_status` tras
soltar el lock.

## Goals / Non-Goals

**Goals:**
- Que un cambio de `playlist-pos-1` (posición válida) re-derive `is_playing` y sincronice MPRIS.
- Tener una costura pura testeable sin mpv para la decisión de recomputar (consistente con
  `mpris_update_for_mpv_event`).

**Non-Goals:**
- No se cambia la regla de derivación (`derive_is_playing`), `merge_status`, ni las demás ramas.
- No se toca la lógica de cola (`QueueSync`) ni el endpoint HTTP.
- No se añaden dependencias.

## Decisions

- **D1 — Extender `MprisUpdate` con `RecomputePlaybackStatus`.** Enum en `main.rs:421-424`.
  Encaja con el patrón de `shuffle`/`loop`.
- **D2 — Mapeo en `mpris_update_for_mpv_event`.** `"playlist-pos-1"` con
  `data.as_i64().filter(|p| *p >= 1)` → `Some(MprisUpdate::RecomputePlaybackStatus)`; si no, `None`.
  Función pura → testeable sin mpv (base del RED).
- **D3 — Aplicar en la rama `"playlist-pos-1"`.** El comportamiento actual (índice de cola,
  `current_track`, `duration_ms`) se conserva; DESPUÉS, si el mapeo devuelve
  `RecomputePlaybackStatus`, obtener `mpv.get_state().await` y llamar
  `apply_playback_state(status, mpris_player, &mpv_state, false).await`. El orden importa:
  `duration_ms` ya actualizado permite que `known_duration_s` use el fallback correcto.
- **D4 — Preservar lock ordering.** No mantener el guard de `status` durante el await de MPRIS
  (`apply_playback_state` ya lo hace así).

## Risks / Trade-offs

- [Redoble de recomputación si luego llega `duration`] → idempotente: `apply_playback_state` fija
  el mismo valor derivado; coste despreciable.
- [Posición `0`/negativa durante parada] → el mapeo devuelve `None` y no se re-deriva (correcto:
  sin pista activa).
- [El test puro no cubre el cableado del handler] → se complementa con escenario e2e (mpv vivo,
  cambio de pista, observar MPRIS/dbus y `/api/status`); documentado en `tasks.md`.

## Contracts

- `enum MprisUpdate` (`main.rs`): nueva variante `RecomputePlaybackStatus`.
- `fn mpris_update_for_mpv_event(name: &str, data: &serde_json::Value) -> Option<MprisUpdate>`:
  `"playlist-pos-1"` válido (`as_i64() >= 1`) → `Some(RecomputePlaybackStatus)`; si no, `None`.
- `handle_mpv_event`, rama `"playlist-pos-1"`: tras actualizar pista/duración, si el mapeo lo
  indica, `apply_playback_state(status, mpris_player, &mpv.get_state().await, false).await`.
