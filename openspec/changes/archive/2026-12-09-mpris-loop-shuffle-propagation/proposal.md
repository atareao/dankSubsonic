# Proposal

## Why

El daemon observa las propiedades `shuffle` (id 7) y `loop-playlist` (id 6) de mpv, pero
`handle_mpv_event` no las refleja en MPRIS: si cambian dentro de mpv (atajo del reproductor, bucle
de playlist, otro cliente), las propiedades MPRIS `Shuffle`/`LoopStatus` quedan desactualizadas.

Además, **la verificación empírica reveló que en mpv 0.42 `loop-playlist` es una propiedad de
elección (`no`/`inf`/`force`), no booleana**: `get_property` devuelve `false` cuando está off y
`"inf"`/`"force"` cuando está on. El código actual (`controller.rs` y el nuevo mapeo MPRIS) usa
`as_bool()`, que falla con los valores string → ni `/api/status` (`loop_mode`) ni MPRIS reflejan el
bucle. Es un bug real, no un caso de laboratorio.

## What Changes

- Añadir en `handle_mpv_event` el manejo de los eventos mpv `shuffle` y `loop-playlist` para
  actualizar MPRIS vía `set_shuffle_value`/`set_loop_status_value`.
- Introducir un **helper puro compartido** que interprete el valor de `loop-playlist` (bool o
  choice) como activado/desactivado, y usarlo tanto en el mapeo MPRIS (`main.rs`) como en la
  actualización de estado de mpv (`controller.rs::update_state_from_event`).
- Extraer el mapeo evento→actualización MPRIS a una función pura testeable.
- Sin cambios en la API/HTTP, contrato D-Bus ni QML.

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `mpris`: reflejar en MPRIS los cambios de `Shuffle`/`LoopStatus` originados en mpv, interpretando
  la propiedad choice `loop-playlist`.
- `daemon-status`: interpretar el valor real de `loop-playlist` (choice) al poblar
  `MpvState.loop_playlist`, de modo que `loop_mode` en `/api/status` no quede stale.

## Impact

- Código: `dankSubsonic/daemon/src/main.rs` (`handle_mpv_event` + helper de mapeo puro),
  `dankSubsonic/daemon/src/mpv/events.rs` (helper puro de parsing) y
  `dankSubsonic/daemon/src/mpv/controller.rs` (arm de `loop-playlist`). `src/mpris/player.rs` sin cambios.
- Sin dependencias nuevas, sin migración, sin cambios de contrato.

## Alcance / límites

- `LoopStatus = "Track"` no es representable: mpv solo expone bucle de playlist (`loop-playlist`);
  el bucle de pista (`loop-file`) no se observa. Se reflejan `"Playlist"`/`"None"`.
