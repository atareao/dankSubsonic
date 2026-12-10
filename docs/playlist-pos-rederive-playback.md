# playlist-pos-rederive-playback

## Qué es
Corrección: el evento `playlist-pos-1` (cambio de pista en mpv) no re-derivaba `is_playing` ni
sincronizaba MPRIS, dejando el `PlaybackStatus` y el `isPlaying` del status HTTP desincronizados
hasta que llegara otro evento (`duration`/`pause`). Ahora el cambio de pista re-deriva el estado de
reproducción con la regla única y sincroniza MPRIS.

## Ficheros implicados
- `daemon/src/main.rs`: `enum MprisUpdate` (+`RecomputePlaybackStatus`),
  `mpris_update_for_mpv_event` (mapea `"playlist-pos-1"` válido) y la rama `"playlist-pos-1"` de
  `handle_mpv_event` (llama a `apply_playback_state` tras actualizar pista/duración).

## Cómo funciona
- `mpris_update_for_mpv_event("playlist-pos-1", data)` devuelve `Some(RecomputePlaybackStatus)`
  cuando la posición es válida (`as_i64() >= 1`); si no, `None`.
- En la rama del handler, tras actualizar `current_track`/`duration_ms` (comportamiento previo), si
  el mapeo lo indica se obtiene el `MpvState` real y se llama `apply_playback_state(...)`, que
  re-deriva `is_playing` con `derive_is_playing` y llama `set_playback_status` (Playing/Paused/
  Stopped). El lock de `status` no se mantiene durante el await de MPRIS.
- Posición `0`/negativa no dispara recomputación. Resto de ramas y regla de derivación sin cambios.

## Variables / configuración
Ninguna nueva. Sin dependencias nuevas.

## Cómo verificar
- Unit: `cargo test mpris_update_for_mpv_event_playlist_pos` (mapeo puro).
- E2E (mpv vivo, socket `/tmp/mpv-dank-subsonic.sock`): cambiar `playlist-play-index` mientras
  reproduce → `/api/status` `isPlaying` correcto y `dbus-monitor ... PlaybackStatus` emite
  `"Playing"`; en pausa → `"Paused"` (sin "Playing" espurio).

## Decisiones
- Exponer la decisión de recomputar por el mapeo puro `MprisUpdate` (mismo patrón que
  `shuffle`/`loop-*`), testeable sin mpv.
- Orden: actualizar pista/duración antes de re-derivar, para que el fallback de duración conocida
  use el valor recién fijado.

## Follow-ups
- Redoble idempotente si después llega `duration`: sin efecto observable.