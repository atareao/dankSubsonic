# daemon-status Specification

## Purpose
Definir cómo `merge_status` fusiona el estado vivo de mpv (posición, duración, `is_playing`, volumen, shuffle y `loop_mode`) en el `DaemonStatus` expuesto por el daemon, evitando valores stale en `/api/status`.

## Requirements

### Requirement: merge_status fusiona volumen, shuffle y loop_mode

`merge_status` MUST fusionar el estado vivo de mpv en el snapshot de `DaemonStatus` no solo para posición/duración/`is_playing`, sino también para `volume`, `shuffle` y `loop_mode`, para evitar valores stale en `/api/status`.

- `merged.volume` MUST reflejar `mpv.volume`.
- `merged.shuffle` MUST reflejar `mpv.shuffle`.
- `merged.loop_mode` MUST derivarse de `mpv.loop_file` y `mpv.loop_playlist` mediante
  `derive_loop_status`: `"Track"` si el bucle de fichero está activo; si no, `"Playlist"` si el
  bucle de playlist lo está; si no, `"None"`.
- La regla de `is_playing` (helper `derive_is_playing`) MUST permanecer sin cambios.

#### Scenario: merge_status aplica volume, shuffle y loop_mode desde mpv
- **Given** un `DaemonStatus` con `volume = 100.0`, `shuffle = false`, `loop_mode = "None"`
- **And** un `MpvState` con `volume = 42.0`, `shuffle = true`, `loop_file = false`, `loop_playlist = true`, `duration = 10.0`, `paused = false`, `idle = false`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `volume = 42.0`
- **And** `shuffle = true`
- **And** `loop_mode = "Playlist"`
- **And** `is_playing = true` (regla existente preservada)

#### Scenario: merge_status refleja loop desactivado
- **Given** un `DaemonStatus` con `loop_mode = "Playlist"`
- **And** un `MpvState` con `loop_file = false`, `loop_playlist = false`, `duration = 10.0`, `paused = true`, `idle = false`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `loop_mode = "None"`
- **And** `is_playing = false` (regla existente preservada)

#### Scenario: merge_status no deja volume/shuffle stale aunque no haya duración
- **Given** un `DaemonStatus` con `volume = 100.0`, `shuffle = false`
- **And** un `MpvState` con `volume = 10.0`, `shuffle = true`, `loop_file = false`, `loop_playlist = false`, `duration = 0.0`, `paused = false`, `idle = true`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `volume = 10.0` y `shuffle = true`
- **And** `is_playing = false` (sin duración/idle)

#### Scenario: merge_status deriva loop_mode de ambas propiedades de bucle
- **Given** un `MpvState` con `loop_file = true` y `loop_playlist = false`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `loop_mode = "Track"`
- **And** con `loop_file = true` y `loop_playlist = true` → `loop_mode = "Track"`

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

### Requirement: El daemon interpreta el valor real de `loop-file` de mpv

`MpvState.loop_file` DEBE (MUST) reflejarse a partir de la propiedad mpv `loop-file`, que es de
elección (`no`/`inf`) y no siempre booleana.

- Los valores `false` (bool) y `"no"` DEBEN interpretarse como bucle de fichero DESACTIVADO.
- Los valores `true` (bool) y `"inf"` DEBEN interpretarse como bucle de fichero ACTIVADO.
- Un valor no reconocido DEBE ignorarse sin cambiar el estado.

#### Scenario: loop-file="inf" se refleja como activo

- **Given** un `MpvState` con `loop_file = false`
- **When** llega un evento mpv `loop-file` con valor `"inf"`
- **Then** `MpvState.loop_file` queda en `true`
