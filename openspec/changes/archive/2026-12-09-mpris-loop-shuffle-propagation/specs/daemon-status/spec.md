# Spec Delta

## ADDED Requirements

### Requirement: El daemon interpreta el valor real de `loop-playlist` de mpv

`MpvState.loop_playlist` DEBE (MUST) reflejarse a partir del valor real de la propiedad mpv
`loop-playlist`, que es de elección (`no`/`inf`/`force`) y no siempre booleana.

- Los valores `false` (bool) y `"no"` DEBEN interpretarse como bucle DESACTIVADO.
- Los valores `true` (bool), `"inf"` y `"force"` DEBEN interpretarse como bucle ACTIVADO.
- Un valor no reconocido DEBE ignorarse sin cambiar el estado.
- `merge_status` DEBE seguir exponiendo `loop_mode = "Playlist"` cuando el bucle está activo y
  `"None"` cuando no lo está.

#### Scenario: loop-playlist="inf" se refleja como activo

- **Given** un `MpvState` con `loop_playlist = false`
- **When** llega un evento mpv `loop-playlist` con valor `"inf"`
- **Then** `MpvState.loop_playlist` queda en `true`
- **And** `/api/status` (vía `merge_status`) reporta `loop_mode = "Playlist"`

#### Scenario: loop-playlist="force" se refleja como activo

- **Given** un `MpvState` con `loop_playlist = false`
- **When** llega un evento mpv `loop-playlist` con valor `"force"`
- **Then** `MpvState.loop_playlist` queda en `true`

#### Scenario: loop-playlist=false se refleja como inactivo

- **Given** un `MpvState` con `loop_playlist = true`
- **When** llega un evento mpv `loop-playlist` con valor `false` (o `"no"`)
- **Then** `MpvState.loop_playlist` queda en `false`
- **And** `/api/status` reporta `loop_mode = "None"`
