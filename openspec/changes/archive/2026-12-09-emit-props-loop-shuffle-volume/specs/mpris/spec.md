# Spec Delta

## ADDED Requirements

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
