# Proposal

## Why

El daemon ya emite `PropertiesChanged` para `PlaybackStatus` y `Metadata`, pero sigue mutando
`LoopStatus`, `Shuffle` y `Volume` sin notificar. Los clientes MPRIS (incluido el propio shell
DMS y el panel multimedia nativo) solo ven cambios de volumen/modo si releen la propiedad —
con `--no-polling` no lo hacen. Esto deja el estado desincronizado: mover el volumen desde el
widget o cambiar repeat/shuffle no se refleja en otros clientes.

## What Changes

- `PlayerImpl` emite `PropertiesChanged` sobre `org.mpris.MediaPlayer2.Player` al cambiar
  `LoopStatus`, `Shuffle` y `Volume`, siguiendo el patrón actual de `PlaybackStatus`/`Metadata`.
- Se añaden variantes `LoopStatus`, `Shuffle` y `Volume` al enum interno `PropertyChange` y sus
  brazos en `emit_property_change`, usando los métodos generados por `zbus`
  (`loop_status_changed`, `shuffle_changed`, `volume_changed`).
- Los setters internos (`set_loop_status_value`, `set_shuffle_value`, `set_volume_value`) pasan a
  emitir la señal tras mutar el valor (patrón `set_playback_status`).
- Los setters D-Bus de la interfaz (`set_loop_status`, `set_shuffle`, `set_volume`, invocados por
  clientes MPRIS al escribir la propiedad) pasan a ser `async` para poder esperar (`await`) la
  emisión sin reentrar en el `ObjectServer`.
- Si no hay `SignalEmitter` asociado, la mutación se mantiene y no se emite ni falla (sin cambios
  de comportamiento respecto a la rama actual).

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `mpris`: se añaden requisitos de emisión de `PropertiesChanged` para `LoopStatus`, `Shuffle` y
  `Volume` (nuevos escenarios happy-path y caso sin emitter); no se modifica la semántica existente
  de `PlaybackStatus`/`Metadata`.

## Impact

- Código: `dankSubsonic/daemon/src/mpris/player.rs` (enum `PropertyChange`, `emit_property_change`,
  setters internos y setters de interfaz D-Bus). Posible ajuste menor en `dankSubsonic/daemon/src/main.rs`
  si la firma de los setters internos pasa a `async` (ya son `.await`).
- API/D-Bus: nueva emisión de `PropertiesChanged`; la firma D-Bus de las propiedades no cambia.
- Sin dependencias nuevas ni migraciones. Sin cambios en QML.
