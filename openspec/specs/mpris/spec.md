# mpris Specification

## Purpose
TBD - created by archiving change fix-mpris-signals. Update Purpose after archive.

## Requirements

### Requirement: El daemon emite PropertiesChanged al cambiar PlaybackStatus

El daemon DEBE (MUST) emitir la señal `org.freedesktop.DBus.Properties.PropertiesChanged` sobre la
interfaz `org.mpris.MediaPlayer2.Player` siempre que cambie la propiedad `PlaybackStatus`,
incluyendo el valor nuevo en el diccionario de cambios (`changed`) y vacío el array de invalidados.

- La emisión DEBE realizarse desde el `PlayerImpl` registrado en el path
  `/org/mpris/MediaPlayer2`, mediante el `SignalEmitter` de `zbus` y el método generado
  `playback_status_changed` (`&self`, `&SignalEmitter<'_>`).
- `PlayerImpl::set_playback_status(&self, status: &str)` DEBE (MUST) emitir la señal tras
  actualizar el valor interno.
- La emisión DEBE ser segura desde cualquier contexto, incluido un método D-Bus del propio
  `PlayerImpl` (p. ej. `Play`, `Pause`, `Stop`), sin reentrar en el `ObjectServer`.
- Si no hay `SignalEmitter` asociado (arranque), la mutación DEBE seguir aplicándose sin emitir ni
  fallar.

#### Scenario: El paso a Playing emite PropertiesChanged

- **Given** un `PlayerImpl` servido en el bus de sesión en `/org/mpris/MediaPlayer2` con un `SignalEmitter` asociado a ese path
- **When** se invoca `set_playback_status("Playing")`
- **Then** el bus emite `PropertiesChanged` con `interface = org.mpris.MediaPlayer2.Player` y el diccionario `changed` contiene `PlaybackStatus = "Playing"`

#### Scenario: El paso a Paused emite PropertiesChanged

- **Given** un `PlayerImpl` servido con un `SignalEmitter` asociado y estado `Playing`
- **When** se invoca `set_playback_status("Paused")`
- **Then** el bus emite `PropertiesChanged` con `PlaybackStatus = "Paused"`

#### Scenario: El paso a Stopped emite PropertiesChanged

- **Given** un `PlayerImpl` servido con un `SignalEmitter` asociado
- **When** se invoca `set_playback_status("Stopped")`
- **Then** el bus emite `PropertiesChanged` con `PlaybackStatus = "Stopped"`

#### Scenario: Mutación sin emitter no falla

- **Given** un `PlayerImpl` recién construido sin `SignalEmitter` asociado
- **When** se invoca `set_playback_status("Playing")`
- **Then** el valor interno queda en `"Playing"` y no se produce error ni pánico

### Requirement: El daemon emite PropertiesChanged al cambiar Metadata

El daemon DEBE (MUST) emitir `PropertiesChanged` sobre `org.mpris.MediaPlayer2.Player` cuando
cambia la propiedad `Metadata` (nueva pista o limpieza de pista), incluyendo el diccionario nuevo.

- `PlayerImpl::update_metadata(&self, track: Option<&Track>)` DEBE (MUST) emitir la señal tras
  reemplazar el diccionario interno.
- El lock de escritura de `metadata` DEBE soltarse antes de esperar (`await`) la emisión.

#### Scenario: Nueva pista emite Metadata

- **Given** un `PlayerImpl` servido con un `SignalEmitter` asociado
- **When** se invoca `update_metadata(Some(&track))` con una pista de título conocido
- **Then** el bus emite `PropertiesChanged` cuyo diccionario `changed` contiene la clave `Metadata` con `xesam:title` igual al título de la pista

#### Scenario: Limpiar pista emite Metadata

- **Given** un `PlayerImpl` servido con un `SignalEmitter` asociado y una pista cargada
- **When** se invoca `update_metadata(None)`
- **Then** el bus emite `PropertiesChanged` cuyo diccionario `changed` contiene `Metadata` sin `xesam:title`

### Requirement: Los clientes MPRIS observan el estado real sin polling

Los clientes MPRIS que escuchen `PropertiesChanged` DEBEN (MUST) recibir el estado real
(`Playing`/`Paused`/`Stopped`) y el título actual sin depender de releer la propiedad. Esto es lo
que permite que el visualizador de audio (cava) y el widget multimedia nativo se activen al
reproducir.

#### Scenario: El cliente ve Playing tras el cambio de estado

- **Given** un cliente suscrito a `PropertiesChanged` de `org.mpris.MediaPlayer2.danksubsonic`
- **When** el daemon pasa a `Playing` (pista cargada y reproduciendo)
- **Then** el cliente recibe `PlaybackStatus = "Playing"` y `MprisController.activePlayer.playbackState` pasa a `Playing` en el shell

#### Scenario: El cliente ve el título nuevo al cambiar de pista

- **Given** un cliente suscrito a `PropertiesChanged`
- **When** el daemon carga una pista nueva
- **Then** el cliente recibe `Metadata` con el `xesam:title` de la pista nueva, sin volver a consultar la propiedad

### Requirement: El daemon emite PropertiesChanged al cambiar LoopStatus

El daemon DEBE (MUST) emitir `org.freedesktop.DBus.Properties.PropertiesChanged` sobre la interfaz
`org.mpris.MediaPlayer2.Player` siempre que cambie la propiedad `LoopStatus`, incluyendo el valor
nuevo en el diccionario `changed`.

- La emisión DEBE usar el método generado por `zbus` `loop_status_changed` desde el `SignalEmitter`
  asociado al `PlayerImpl` en `/org/mpris/MediaPlayer2`.
- `PlayerImpl::set_loop_status_value(&self, status: &str)` DEBE emitir la señal tras actualizar el
  valor interno.
- Si no hay `SignalEmitter` asociado (arranque), la mutación DEBE aplicarse sin emitir ni fallar.

#### Scenario: Cambiar el modo de bucle emite PropertiesChanged

- **WHEN** se invoca `set_loop_status_value("Track")` sobre un `PlayerImpl` servido con un `SignalEmitter` asociado
- **THEN** el bus emite `PropertiesChanged` con `interface = org.mpris.MediaPlayer2.Player` y `LoopStatus = "Track"` en el diccionario de cambios

#### Scenario: Mutación de LoopStatus sin emitter no falla

- **WHEN** se invoca `set_loop_status_value("Playlist")` sobre un `PlayerImpl` recién construido sin `SignalEmitter` asociado
- **THEN** el valor interno queda en `"Playlist"` y no se produce error ni pánico

### Requirement: El daemon emite PropertiesChanged al cambiar Shuffle

El daemon DEBE (MUST) emitir `PropertiesChanged` sobre `org.mpris.MediaPlayer2.Player` siempre que
cambie la propiedad `Shuffle`, incluyendo el valor nuevo en el diccionario `changed`.

- La emisión DEBE usar el método generado por `zbus` `shuffle_changed` desde el `SignalEmitter`.
- `PlayerImpl::set_shuffle_value(&self, enabled: bool)` DEBE emitir la señal tras actualizar el valor.
- Si no hay `SignalEmitter` asociado, la mutación DEBE aplicarse sin emitir ni fallar.

#### Scenario: Activar aleatorio emite PropertiesChanged

- **WHEN** se invoca `set_shuffle_value(true)` sobre un `PlayerImpl` servido con un `SignalEmitter` asociado
- **THEN** el bus emite `PropertiesChanged` con `Shuffle = true` en el diccionario de cambios

### Requirement: El daemon emite PropertiesChanged al cambiar Volume

El daemon DEBE (MUST) emitir `PropertiesChanged` sobre `org.mpris.MediaPlayer2.Player` siempre que
cambie la propiedad `Volume`, incluyendo el valor nuevo en el diccionario `changed`.

- La emisión DEBE usar el método generado por `zbus` `volume_changed` desde el `SignalEmitter`.
- `PlayerImpl::set_volume_value(&self, vol: f64)` DEBE emitir la señal tras actualizar el valor
  (aplicando el mismo `clamp(0.0, 1.0)` actual).
- Si no hay `SignalEmitter` asociado, la mutación DEBE aplicarse sin emitir ni fallar.

#### Scenario: Cambiar el volumen emite PropertiesChanged

- **WHEN** se invoca `set_volume_value(0.42)` sobre un `PlayerImpl` servido con un `SignalEmitter` asociado
- **THEN** el bus emite `PropertiesChanged` con `Volume = 0.42` en el diccionario de cambios

#### Scenario: Volumen fuera de rango se clampa antes de emitir

- **WHEN** se invoca `set_volume_value(1.7)` sobre un `PlayerImpl` servido con un `SignalEmitter` asociado
- **THEN** el valor interno queda en `1.0` y el bus emite `PropertiesChanged` con `Volume = 1.0`

### Requirement: Los setters D-Bus de LoopStatus, Shuffle y Volume notifican a otros clientes sin duplicar la señal

Cuando un cliente MPRIS escribe las propiedades `LoopStatus`, `Shuffle` o `Volume` a través de la
interfaz, los demás clientes suscritos DEBEN (MUST) observar el nuevo valor sin volver a consultar
la propiedad, recibiendo EXACTAMENTE UNA señal `PropertiesChanged` por cada cambio (sin duplicados).

- La emisión DEBE realizarse mediante el mecanismo de notificación de cambio ligado a la propiedad
  de lectura/escritura (el método `<prop>_changed` invocado automáticamente al ejecutarse el setter).
- El setter NO DEBE emitir una segunda señal adicional para el mismo cambio.
- La firma D-Bus observable de las propiedades (tipos y nombres) DEBE permanecer inalterada.
- El callback asociado (`loop_status`/`shuffle`/`volume`) DEBE seguir invocándose exactamente una vez.

#### Scenario: Un cliente escribe Volume y otro lo observa una sola vez

- **WHEN** un cliente MPRIS escribe `Volume = 0.5` vía `org.freedesktop.DBus.Properties.Set`
- **THEN** el bus emite exactamente una señal `PropertiesChanged` con `Volume = 0.5`
- **AND** el callback de volumen registrado se invoca exactamente una vez

#### Scenario: Escribir Volume no produce señal duplicada

- **WHEN** un cliente escribe `Volume = 0.3` vía `org.freedesktop.DBus.Properties.Set` y se observan las señales `PropertiesChanged` durante una ventana corta
- **THEN** se recibe una única señal `PropertiesChanged` con `Volume = 0.3` y ninguna repetición del mismo cambio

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
