# Proposal

## Why

`LoopStatus` de MPRIS tiene tres valores: `"None"`, `"Track"` y `"Playlist"`. Hoy el daemon solo
soporta `"Playlist"`/`"None"`, derivándolo **únicamente** de `loop-playlist` de mpv:

- El daemon **no observa** `loop-file`, así que un bucle de pista hecho dentro de mpv (atajo, otro
  cliente) no se refleja en MPRIS: se queda como `"None"`/`"Playlist"`.
- `/api/status` → `loop_mode` (`merge_status`) también deriva solo de `loop-playlist`.
- En dirección inversa, `set_loop_status_callback` mapea `"Track"` **y** `"Playlist"` a
  `loop-playlist = true`, es decir, un cliente MPRIS que pida bucle de pista activa el bucle de
  **playlist** (incorrecto).

Verificación empírica (mpv 0.42): `loop-file` es una *choice* `no`/`inf` (`false`/`"no"` off;
`"inf"`/`true` on). NOTA: a diferencia de `loop-playlist`, `loop-file` **no** acepta `"force"`.

## What Changes

- **Observar `loop-file`**: añadir la observación (id 9) y actualizar `MpvState.loop_file` en el
  controller.
- **Derivar `LoopStatus` de ambas**: nuevo helper puro `derive_loop_status(loop_file, loop_playlist)`
  → `"Track"` si `loop_file`, si no `"Playlist"` si `loop_playlist`, si no `"None"`. Se usa tanto en
  el mapeo MPRIS (forward) como en `merge_status` (`/api/status loop_mode`).
- **Forward MPRIS**: en `handle_mpv_event`, los eventos `loop-file`/`loop-playlist` recomputan el
  `LoopStatus` combinado leyendo el `MpvState` ya actualizado por el controller.
- **Reverse MPRIS**: `set_loop_status_callback` mapea `"None"`→(ambas off), `"Track"`→(loop-file on,
  loop-playlist off), `"Playlist"`→(loop-playlist on, loop-file off). Añadir comando `set_loop_file`.
- **Helper genérico**: generalizar `loop_playlist_enabled` → `loop_property_enabled` (bool o
  `no`/`inf`/`force`/`yes`) y reutilizarlo para `loop-file` y `loop-playlist`.

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `mpris`: reflejar/propagar `LoopStatus` con los tres valores (`None`/`Track`/`Playlist`) en ambos
  sentidos (mpv↔MPRIS), combinando `loop-file` y `loop-playlist`.
- `daemon-status`: derivar `loop_mode` de `loop-file` **y** `loop-playlist`.

## Impact

- Código: `dankSubsonic/daemon/src/mpv/events.rs` (helper genérico + comandos), `mpv/controller.rs`
  (observación + estado + arm), `main.rs` (mapeo forward + callback reverse),
  `http/state.rs` (`merge_status`).
- Cambio de contrato interno menor: `MpvState` gana el campo `loop_file: bool`.
- Sin dependencias nuevas, sin migración, sin cambios en la API/HTTP expuesta ni en QML
  (`loop_mode` sigue siendo un string `"None"|"Track"|"Playlist"`).

## Alcance / límites

- Precedencia documentada: si `loop-file` está activo, `LoopStatus = "Track"` gana sobre
  `"Playlist"` (el bucle de fichero hace que la pista actual repita aunque la playlist esté en bucle).
