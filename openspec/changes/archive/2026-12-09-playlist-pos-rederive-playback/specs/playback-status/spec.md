# Spec Delta

## ADDED Requirements

### Requirement: el evento `playlist-pos-1` re-deriva is_playing y sincroniza MPRIS

Al procesar un evento de propiedad `"playlist-pos-1"` con una posición válida (`>= 1`), el handler
de eventos mpv MUST, además de actualizar la pista actual y `duration_ms` (comportamiento existente):

- re-derivar `is_playing` con la regla única (`derive_is_playing`) usando el estado real de mpv
  (`paused`/`idle`/duración conocida), y
- sincronizar MPRIS con `set_playback_status` según el mapeo `Playing`/`Paused`/`Stopped`.

La decisión de recomputar DEBE exponerse mediante el mapeo puro de eventos (`MprisUpdate`), de modo
que sea testeable sin mpv. La notificación MPRIS MUST realizarse después de soltar el lock de
`status`.

- Una posición inválida (`0` o negativa) NO DEBE disparar recomputación de `is_playing`.
- El resto de ramas del handler y la regla de derivación no cambian.

#### Scenario: Cambio de pista reproduciendo mantiene Playing

- **Given** un `DaemonStatus` reproduciendo y un `MpvState` con `paused = false`, `idle = false` y duración conocida
- **When** llega un evento `"playlist-pos-1"` con posición válida
- **Then** se actualizan la pista actual y `duration_ms`, se re-deriva `is_playing = true` y MPRIS recibe `"Playing"`

#### Scenario: Cambio de pista en pausa no produce Playing

- **Given** un `MpvState` con `paused = true`, `idle = false` y duración conocida
- **When** llega un evento `"playlist-pos-1"` con posición válida
- **Then** `is_playing` queda en `false` y MPRIS recibe `"Paused"`

#### Scenario: Posición inválida no dispara recomputación

- **Given** un evento `"playlist-pos-1"` con valor `0` o negativo
- **When** se procesa el evento
- **Then** no se actualiza la pista ni se re-deriva `is_playing`

#### Scenario: Mapeo puro del evento playlist-pos-1 (testable sin mpv)

- **Given** el nombre `"playlist-pos-1"` con valor `1`
- **When** se evalúa `mpris_update_for_mpv_event("playlist-pos-1", data)`
- **Then** devuelve `Some(MprisUpdate::RecomputePlaybackStatus)`
- **And** con valor `0` devuelve `None`
