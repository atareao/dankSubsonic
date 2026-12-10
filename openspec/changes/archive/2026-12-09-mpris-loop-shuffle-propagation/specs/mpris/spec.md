# Spec Delta

## ADDED Requirements

### Requirement: El daemon refleja en MPRIS los cambios de Shuffle originados en mpv

Cuando mpv notifica un cambio de la propiedad `shuffle`, el daemon DEBE (MUST) actualizar la
propiedad MPRIS `Shuffle` del `PlayerImpl`, emitiendo `PropertiesChanged` de forma coherente.

- Al recibir un evento de propiedad mpv `shuffle` con valor booleano, el daemon DEBE invocar
  `PlayerImpl::set_shuffle_value(bool)` con ese valor.
- Si no hay `SignalEmitter` asociado, la actualización interna DEBE aplicarse sin emitir ni fallar.

#### Scenario: mpv activa shuffle y MPRIS lo refleja

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `Shuffle = false`
- **When** llega un evento mpv `shuffle` con valor `true`
- **Then** el daemon actualiza el valor interno a `true` y el bus emite `PropertiesChanged` con `Shuffle = true`

#### Scenario: mpv desactiva shuffle y MPRIS lo refleja

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `Shuffle = true`
- **When** llega un evento mpv `shuffle` con valor `false`
- **Then** el bus emite `PropertiesChanged` con `Shuffle = false`

### Requirement: El daemon refleja en MPRIS los cambios de LoopStatus originados en mpv

Cuando mpv notifica un cambio de la propiedad `loop-playlist`, el daemon DEBE (MUST) actualizar la
propiedad MPRIS `LoopStatus` del `PlayerImpl`.

- En mpv, `loop-playlist` es una propiedad de elección cuyo valor es `false` (o `"no"`) cuando el
  bucle está desactivado, y `"inf"`/`"force"` (o `true`) cuando está activo. El daemon DEBE
  interpretar ambos tipos.
- Bucle activo DEBE mapear a `LoopStatus = "Playlist"`; inactivo a `"None"`.
- El daemon DEBE invocar `PlayerImpl::set_loop_status_value("Playlist" | "None")`.
- Un valor no reconocido DEBE ignorarse sin cambiar la propiedad.
- Si no hay `SignalEmitter` asociado, la actualización interna DEBE aplicarse sin emitir ni fallar.

#### Scenario: mpv activa el bucle de playlist (valor choice "inf")

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "None"`
- **When** llega un evento mpv `loop-playlist` con valor `"inf"`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "Playlist"`

#### Scenario: mpv activa el bucle de playlist (valor booleano true)

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "None"`
- **When** llega un evento mpv `loop-playlist` con valor `true`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "Playlist"`

#### Scenario: mpv desactiva el bucle de playlist

- **Given** un `PlayerImpl` con `SignalEmitter` asociado y `LoopStatus = "Playlist"`
- **When** llega un evento mpv `loop-playlist` con valor `false` o `"no"`
- **Then** el bus emite `PropertiesChanged` con `LoopStatus = "None"`

### Requirement: El mapeo de eventos de mpv a propiedades MPRIS es puro y verificable

El mapeo de un evento de propiedad mpv a una actualización de propiedad MPRIS DEBE (MUST) estar
aislado en una función pura, verificable sin mpv ni bus de sesión.

- La función DEBE devolver `Some` para `shuffle`/`loop-playlist` y `None` para cualquier otra
  propiedad.
- Para `shuffle`, exige valor booleano.
- Para `loop-playlist`, interpreta tanto `false`/`"no"` (inactivo) como `"inf"`/`"force"`/`true`
  (activo); valores no reconocidos devuelven `None`.

#### Scenario: Propiedad no manejada no produce actualización

- **When** se evalúa el mapeo para una propiedad distinta de `shuffle`/`loop-playlist` (p. ej. `volume`)
- **Then** el mapeo devuelve `None`

#### Scenario: Valor de loop-playlist no reconocido se ignora

- **When** se evalúa el mapeo para `loop-playlist` con un valor no reconocido (p. ej. un número)
- **Then** el mapeo devuelve `None`
