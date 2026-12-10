# Delta: mpris

## ADDED Requirements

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
