# Proposal

## Why

El handler de eventos mpv (`daemon/src/main.rs`, `handle_mpv_event`) re-deriva `is_playing` y
sincroniza MPRIS en las ramas `"duration"`, `"pause"`, `"idle-active"` y `StartFile`. Sin embargo,
la rama `"playlist-pos-1"` (`main.rs:296-308`) solo actualiza la pista actual y `duration_ms` en
`DaemonStatus`, pero **NO re-deriva `is_playing` ni llama a `set_playback_status`**. Consecuencia:
cuando cambia la posición de la playlist (avance/retroceso de pista) el `PlaybackStatus` de MPRIS y
el `is_playing` del status HTTP pueden quedar desincronizados respecto al estado real de mpv —en
particular al pasar a una pista con duración distinta o tras una duración previamente desconocida—
hasta que llegue otro evento (`duration`/`pause`) que lo recomponga. Esto viola la regla única de
`playback-status` ("toda mutación de `is_playing` actualiza MPRIS de forma coherente").

## What Changes

- Exponer la decisión de re-derivar como parte del mapeo puro de eventos: nueva variante
  `MprisUpdate::RecomputePlaybackStatus`, y `mpris_update_for_mpv_event("playlist-pos-1", data)`
  devuelve `Some(RecomputePlaybackStatus)` cuando la posición es válida (`>= 1`), y `None` en caso
  contrario. (Mismo patrón ya usado para `shuffle`/`loop-file`/`loop-playlist`.)
- En la rama `"playlist-pos-1"` de `handle_mpv_event`: tras el comportamiento actual (actualizar
  índice de la cola, pista actual y `duration_ms`), si el mapeo devuelve `RecomputePlaybackStatus`,
  obtener el `MpvState` real y llamar a `apply_playback_state(status, mpris_player, &mpv_state,
  false)` para re-derivar `is_playing` con la regla única y sincronizar MPRIS.
- Mantener la regla: el lock de `status` no se mantiene durante el await de MPRIS.
- Sin cambios en el resto de ramas ni en la regla de derivación (`derive_is_playing`).

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `playback-status`: se añade un requisito de que el evento `playlist-pos-1` (posición válida)
  re-derive `is_playing` y sincronice MPRIS, y se amplía el mapeo puro de eventos con
  `MprisUpdate::RecomputePlaybackStatus`.
