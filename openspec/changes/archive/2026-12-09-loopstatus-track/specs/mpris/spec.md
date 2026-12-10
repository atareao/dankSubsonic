# Spec Delta

## MODIFIED Requirements

### Requirement: El daemon refleja en MPRIS los cambios de LoopStatus originados en mpv

Cuando mpv notifica un cambio de `loop-file` o `loop-playlist`, el daemon DEBE (MUST) actualizar la
propiedad MPRIS `LoopStatus` del `PlayerImpl` combinando AMBAS propiedades.

- El daemon DEBE observar la propiedad mpv `loop-file` (además de `loop-playlist`).
- `LoopStatus` DEBE derivarse de forma pura: `"Track"` si el bucle de fichero está activo; si no,
  `"Playlist"` si el bucle de playlist está activo; si no, `"None"`.
- `loop-file` es una *choice* `no`/`inf` (`false`/`"no"` off; `"inf"`/`true` on); `loop-playlist` es
  `no`/`inf`/`force`. En ambos casos valores no reconocidos DEBEN ignorarse.
- Al recibir un evento `loop-file` o `loop-playlist` reconocido, el daemon DEBE recomputar el
  `LoopStatus` combinado a partir del estado vivo de mpv e invocar
  `PlayerImpl::set_loop_status_value`.
- Si no hay `SignalEmitter` asociado, la actualización interna DEBE aplicarse sin emitir ni fallar.

#### Scenario: mpv activa el bucle de playlist (valor choice "inf")

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "None"`, y mpv con `loop-file = false`
- **When** llega un evento mpv `loop-playlist` con valor `"inf"`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "Playlist"`

#### Scenario: mpv activa el bucle de playlist (valor booleano true)

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "None"`, y mpv con `loop-file = false`
- **When** llega un evento mpv `loop-playlist` con valor `true`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "Playlist"`

#### Scenario: mpv desactiva el bucle de playlist

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "Playlist"`, y mpv con `loop-file = false`
- **When** llega un evento mpv `loop-playlist` con valor `false` o `"no"`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "None"`

#### Scenario: mpv activa el bucle de fichero y MPRIS lo refleja como "Track"

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "None"`, y mpv con `loop-playlist = false`
- **When** llega un evento mpv `loop-file` con valor `"inf"`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "Track"`

#### Scenario: bucle de fichero tiene precedencia sobre el de playlist

- **Given** mpv con `loop-file` activo y `loop-playlist` activo
- **When** llega un evento de bucle reconocido
- **Then** el `LoopStatus` resultante es `"Track"`

## ADDED Requirements

### Requirement: MPRIS LoopStatus se propaga a mpv distinguiendo Track y Playlist

Cuando un cliente MPRIS escribe `LoopStatus`, el daemon DEBE (MUST) aplicarlo a mpv diferenciando el
bucle de pista del de playlist.

- `"None"` DEBE desactivar `loop-file` y `loop-playlist`.
- `"Track"` DEBE activar `loop-file` y desactivar `loop-playlist`.
- `"Playlist"` DEBE activar `loop-playlist` y desactivar `loop-file`.

#### Scenario: cliente pide bucle de pista

- **Given** el callback `set_loop_status_callback` registrado
- **When** un cliente MPRIS escribe `LoopStatus = "Track"`
- **Then** el daemon envía `set_loop_file(true)` y `set_loop_playlist(false)` a mpv

#### Scenario: cliente pide bucle de playlist

- **Given** el callback registrado
- **When** un cliente escribe `LoopStatus = "Playlist"`
- **Then** el daemon envía `set_loop_playlist(true)` y `set_loop_file(false)` a mpv

#### Scenario: cliente desactiva el bucle

- **Given** el callback registrado
- **When** un cliente escribe `LoopStatus = "None"`
- **Then** el daemon envía `set_loop_file(false)` y `set_loop_playlist(false)` a mpv

### Requirement: La derivación de LoopStatus a partir de loop-file y loop-playlist es pura y verificable

La combinación de `loop-file` y `loop-playlist` en un `LoopStatus` DEBE (MUST) aislarse en una
función pura, verificable sin mpv ni bus.

- `derive_loop_status(loop_file, loop_playlist)` DEBE devolver `"Track"` si `loop_file`,
  `"Playlist"` si no y `loop_playlist`, y `"None"` si ninguna.

#### Scenario: Combinaciones de bucle

- **When** se evalúa `derive_loop_status` para `(true, false)`, `(false, true)`, `(true, true)` y `(false, false)`
- **Then** devuelve respectivamente `"Track"`, `"Playlist"`, `"Track"` y `"None"`
