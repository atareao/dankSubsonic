# playback-status Specification

## Purpose
Define una única regla de verdad para `is_playing` en el daemon Subsonic (`!paused && !idle && duration > 0`), aplicada de forma consistente en `merge_status` y en el handler de eventos mpv (incluida la llegada diferida de `duration`), y sincronizar MPRIS en toda mutación de estado.

## Requirements

### Requirement: Helper puro de derivación

Firma propuesta (módulo `http::state` o `mpv`/util, accesible desde `main` y `state`):

```rust
/// Deriva el estado de reproducción a partir del estado real de mpv.
/// Regla única: reproduciendo solo cuando no está pausado, no está idle y hay duración conocida.
pub fn derive_is_playing(paused: bool, idle: bool, duration_s: f64) -> bool
```

- Devuelve `true` únicamente cuando `!paused && !idle && duration_s > 0.0` (MUST).
- Es una función pura (sin IO, sin efectos secundarios).
- El handler de eventos y `merge_status` DEBEN usar este helper (no reimplementar la condición inline).

#### Scenario: Reproduciendo normal
- **Given** un estado mpv con `paused = false`, `idle = false`, `duration = 120.5`
- **When** se evalúa `derive_is_playing(paused, idle, duration)`
- **Then** el resultado es `true`

#### Scenario: Pausa con duración conocida
- **Given** un estado mpv con `paused = true`, `idle = false`, `duration = 120.5`
- **When** se evalúa `derive_is_playing(paused, idle, duration)`
- **Then** el resultado es `false`

#### Scenario: Idle activo
- **Given** un estado mpv con `paused = false`, `idle = true`, `duration = 120.5`
- **When** se evalúa `derive_is_playing(paused, idle, duration)`
- **Then** el resultado es `false`

#### Scenario: Duración desconocida (cero)
- **Given** un estado mpv con `paused = false`, `idle = false`, `duration = 0.0`
- **When** se evalúa `derive_is_playing(paused, idle, duration)`
- **Then** el resultado es `false`

#### Scenario: Unpause antes de conocer la duración (sin parpadeo)
- **Given** un estado mpv con `paused = false`, `idle = false`, `duration = 0.0` (duración aún no conocida)
- **When** se evalúa `derive_is_playing(paused, idle, duration)`
- **Then** el resultado es `false` (no se reporta "playing" transitorio)
- **And when** posteriormente llega la duración (`paused = false`, `idle = false`, `duration = 200.0`)
- **Then** el resultado es `true` (transición estable a playing solo cuando la duración es conocida)

#### Scenario: Idle activo aunque paused sea false y haya duración
- **Given** un estado mpv con `paused = false`, `idle = true`, `duration = 95.0`
- **When** se evalúa `derive_is_playing(paused, idle, duration)`
- **Then** el resultado es `false` (idle prevalece; no se reporta playing)

### Requirement: merge_status aplica la regla sobre MpvState

Firma existente (se mantiene):

```rust
pub fn merge_status(status: &DaemonStatus, mpv: &crate::mpv::controller::MpvState) -> DaemonStatus
```

- `merged.is_playing` se calcula como `derive_is_playing(mpv.paused, mpv.idle, mpv.duration)`.
- Ya no se ignora `mpv.idle` ni se decide solo por `duration > 0.0 / paused` (MUST).

#### Scenario: merge_status reporta playing con estado mpv válido
- **Given** un `DaemonStatus` con `is_playing = false`
- **And** un `MpvState` con `paused = false`, `idle = false`, `duration = 30.0`, `position = 5.0`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `is_playing = true`, `position_ms = 5000`, `duration_ms = 30000`

#### Scenario: merge_status reporta no-playing cuando mpv está idle
- **Given** un `DaemonStatus` con `is_playing = true` (valor previo obsoleto)
- **And** un `MpvState` con `paused = false`, `idle = true`, `duration = 30.0`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `is_playing = false` (idle invalida playing aunque no esté paused y haya duración)

#### Scenario: merge_status reporta no-playing sin duración conocida
- **Given** un `DaemonStatus` con `is_playing = true`
- **And** un `MpvState` con `paused = false`, `idle = false`, `duration = 0.0`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `is_playing = false`

#### Scenario: merge_status reporta no-playing en pausa
- **Given** un `DaemonStatus` con `is_playing = true`
- **And** un `MpvState` con `paused = true`, `idle = false`, `duration = 30.0`
- **When** se invoca `merge_status(&status, &mpv)`
- **Then** el resultado tiene `is_playing = false`

### Requirement: handler de eventos aplica la regla

- Evento `"pause"`: actualiza `is_playing` usando la regla (con `paused` del evento, `idle`/duración conocidos el estado actual). No marca "playing" si la duración no es conocida o si está idle.
- Evento `"duration"`: al actualizar `duration_ms`, re-deriva `is_playing` con la regla usando el estado real compartido (`paused`/`idle` desde `MpvState`, duración recién conocida).
- `StartFile` / `"idle-active"` / `Idle { idle }`: cualquier mutación de `is_playing` se deriva por la regla usando el estado real disponible (`MpvState`/status), sin hardcodear `playing=true`. `StartFile` NO fuerza `is_playing = true` de forma incondicional.
- `"idle-active"` con `idle == false`: re-deriva `is_playing` con la regla (no fuerza playing; solo recalcula con el estado real) (MUST).

#### Scenario: evento pause sin duración conocida no produce playing
- **Given** un `DaemonStatus` con `duration_ms = 0`, `is_playing = false`
- **When** llega un evento `"pause"` con `paused = false` (unpause) y la duración sigue siendo 0
- **Then** `is_playing` permanece `false` (derivado por la regla, no por `!paused` solo)

#### Scenario: evento pause con duración conocida y no idle produce playing
- **Given** un `DaemonStatus` con `duration_ms = 120000`, `is_playing = false` y estado no idle
- **When** llega un evento `"pause"` con `paused = false`
- **Then** `is_playing` pasa a `true`

#### Scenario: StartFile no fuerza playing sin confirmación de estado
- **Given** un evento `StartFile` y el estado mpv aún sin duración conocida (`duration = 0.0`) o en idle
- **When** se procesa el evento
- **Then** `is_playing` NO se fuerza a `true` incondicionalmente; queda `false` hasta que la regla se cumpla (duración conocida, no paused, no idle)

#### Scenario: idle-active con idle == false re-deriva sin forzar playing
- **Given** `DaemonStatus` con `is_playing = false`, `duration_ms = 0`, mpv `paused = false`, `idle = false`
- **When** llega `"idle-active"` con `idle = false`
- **Then** se re-deriva `is_playing` según la regla (queda `false` porque no hay duración) y MPRIS se sincroniza coherente; no se fuerza `true`

### Requirement: la llegada de duration re-deriva is_playing (runtime)

- Cuando llega un evento de propiedad `"duration"` con duración conocida, el handler MUST actualizar `duration_ms` y re-derivar `is_playing` con la regla usando el estado real (`paused`/`idle`), sincronizando MPRIS. Esto evita el atasco tras un unpause previo con duración desconocida.

#### Scenario: unpause antes de duración y luego llega duration (sin atasco)
- **Given** `DaemonStatus` con `is_playing = false`, `duration_ms = 0`
- **And** llega un evento `"pause"` con `paused = false` (unpause) mientras `idle = false` y la duración sigue desconocida
- **Then** `is_playing` permanece `false` (sin parpadeo)
- **When** llega después un evento de propiedad `"duration"` con `200.0` (con `paused = false`, `idle = false` en el estado real)
- **Then** el handler re-deriva `is_playing = true` y notifica MPRIS `"Playing"`

#### Scenario: duration llega pero sigue paused
- **Given** `DaemonStatus` con `is_playing = false`, `duration_ms = 0`, mpv `paused = true`, `idle = false`
- **When** llega un evento `"duration"` con `200.0`
- **Then** `is_playing` permanece `false` y MPRIS notifica `"Paused"` (no playing)

### Requirement: toda mutación de is_playing actualiza MPRIS de forma coherente

- Cada ruta del handler que cambie o re-derive `is_playing` debe sincronizar MPRIS (`set_playback_status`) con el valor derivado.
- Mapeo MPRIS: `is_playing == true` => `"Playing"`; `is_playing == false` y `idle == true` => `"Stopped"`; `is_playing == false` y `idle == false` => `"Paused"`.
- La notificación MPRIS se realiza después de soltar el lock de `status` (no mantener el guard durante el await) (MUST).

#### Scenario: idle-active true publica Stopped y limpia track
- **Given** un estado reproduciendo (`is_playing = true`)
- **When** llega `"idle-active"` con `idle = true`
- **Then** `is_playing` pasa a `false`, `current_track` queda en `None` y MPRIS recibe `"Stopped"`

#### Scenario: Idle { idle: true } publica Stopped
- **Given** un estado reproduciendo (`is_playing = true`)
- **When** llega `Idle { idle: true }`
- **Then** `is_playing` pasa a `false`, `current_track` queda en `None` y MPRIS recibe `"Stopped"`

#### Scenario: StartFile deriva y sincroniza MPRIS
- **Given** un `StartFile` con `duration_ms = 180000` y estado mpv `paused = false`, `idle = false`
- **When** se procesa el evento
- **Then** `is_playing` queda en `true` y MPRIS recibe `"Playing"`

#### Scenario: StartFile sin duración no publica Playing
- **Given** un `StartFile` con `duration_ms = 0` y estado mpv `paused = false`, `idle = false`
- **When** se procesa el evento
- **Then** `is_playing` queda en `false` y MPRIS recibe `"Paused"` (o `"Stopped"` si idle); no se publica `"Playing"`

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
