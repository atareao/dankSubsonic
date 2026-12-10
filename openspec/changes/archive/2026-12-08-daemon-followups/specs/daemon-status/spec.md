## ADDED Requirements

### Requirement: merge_status fusiona volumen, shuffle y loop_mode

`merge_status` MUST fusionar el estado vivo de mpv en el snapshot de `DaemonStatus` no solo para posición/duración/`is_playing`, sino también para `volume`, `shuffle` y `loop_mode`, para evitar valores stale en `/api/status`.

- `merged.volume` MUST reflejar `mpv.volume`.
- `merged.shuffle` MUST reflejar `mpv.shuffle`.
- `merged.loop_mode` MUST derivarse de `mpv.loop_playlist`: `true` => `"Playlist"`, `false` => `"None"` (mapeo consistente con el uso actual del código).
- La regla de `is_playing` (helper `derive_is_playing`) MUST permanecer sin cambios.

#### Scenario: merge_status aplica volume, shuffle y loop_mode desde mpv
- **Given** un `DaemonStatus` con `volume = 100.0`, `shuffle = false`, `loop_mode = "None"`
- **And** un `MpvState` con `volume = 42.0`, `shuffle = true`, `loop_playlist = true`, `duration = 10.0`, `paused = false`, `idle = false`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `volume = 42.0`
- **And** `shuffle = true`
- **And** `loop_mode = "Playlist"`
- **And** `is_playing = true` (regla existente preservada)

#### Scenario: merge_status refleja loop desactivado
- **Given** un `DaemonStatus` con `loop_mode = "Playlist"`
- **And** un `MpvState` con `loop_playlist = false`, `duration = 10.0`, `paused = true`, `idle = false`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `loop_mode = "None"`
- **And** `is_playing = false` (regla existente preservada)

#### Scenario: merge_status no deja volume/shuffle stale aunque no haya duración
- **Given** un `DaemonStatus` con `volume = 100.0`, `shuffle = false`
- **And** un `MpvState` con `volume = 10.0`, `shuffle = true`, `loop_playlist = false`, `duration = 0.0`, `paused = false`, `idle = true`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `volume = 10.0` y `shuffle = true`
- **And** `is_playing = false` (sin duración/idle)