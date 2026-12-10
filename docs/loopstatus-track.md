# loopstatus-track

## Qué es
Soporte completo de MPRIS `LoopStatus` (`"None"`/`"Track"`/`"Playlist"`) en el daemon, combinando las
propiedades `loop-file` y `loop-playlist` de mpv, en **ambos** sentidos (mpv→MPRIS y MPRIS→mpv) y en
`/api/status` (`loop_mode`).

## Ficheros implicados
- `dankSubsonic/daemon/src/mpv/events.rs` — `loop_property_enabled`, `derive_loop_status`, comandos
  `set_loop_file`/`get_loop_file`/`set_loop_playlist`/`get_loop_playlist`.
- `dankSubsonic/daemon/src/mpv/controller.rs` — `MpvState.loop_file`, observación id 9, arm `loop-file`.
- `dankSubsonic/daemon/src/main.rs` — `MprisUpdate::RecomputeLoopStatus`, forward y callback reverse.
- `dankSubsonic/daemon/src/http/state.rs` — `merge_status` (`loop_mode` combinado).
- Specs: `openspec/specs/mpris/spec.md` y `openspec/specs/daemon-status/spec.md`.
- Change archivado: `openspec/changes/archive/2026-12-09-loopstatus-track/`. Plan: `plans/PLAN-009.md`.

## Cómo funciona
- **Dominio real (mpv 0.42):** `loop-file` es choice `no`/`inf` (`false`/`"no"` off; `"inf"`/`true` on;
  `"force"` **no** es válido). `loop-playlist` es `no`/`inf`/`force`.
- **Helper puro** `loop_property_enabled(data, allow_force) -> Option<bool>`: normaliza bool y strings;
  `force`/`yes` solo se aceptan si `allow_force` (loop-playlist sí, loop-file no).
- **`derive_loop_status(loop_file, loop_playlist) -> &'static str`:** `loop_file`→`"Track"`; si no
  `loop_playlist`→`"Playlist"`; si no `"None"`. **Precedencia `Track` > `Playlist`.**
- **Forward:** `controller.rs` observa `loop-file` y `loop-playlist` y actualiza `MpvState`; reenvía el
  evento por mpsc. `main.rs::handle_mpv_event` recomputa el `LoopStatus` combinado desde
  `mpv.get_state()` (ya actualizado) y llama a `set_loop_status_value` (emite `PropertiesChanged`).
- **Reverse:** `set_loop_status_callback` mapea `"None"`→(loop-file off, loop-playlist off);
  `"Track"`→(loop-file on, loop-playlist off); `"Playlist"`→(loop-playlist on, loop-file off).
- **`/api/status` `loop_mode`:** `merge_status` usa `derive_loop_status`, así que refleja el bucle real.

## Variables / configuración
Ninguna nueva.

## Cómo habilitar / desplegar
```
cd dankSubsonic/daemon
cargo build --release
systemctl --user stop dank-subsonic-daemon            # evitar ETXTBSY
install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon
systemctl --user start dank-subsonic-daemon
```
e2e por IPC mpv (`/tmp/mpv-dank-subsonic.sock`):
```
{"command":["set_property","loop-file","inf"]}       # -> MPRIS LoopStatus "Track", loopMode "Track"
{"command":["set_property","loop-playlist","inf"]}   # (loop-file off) -> "Playlist"
# ambas inf -> "Track" (precedencia); off -> "None"
```
Reverse (cliente MPRIS): `dbus-send ... Properties.Set LoopStatus variant:string:"Track"` →
mpv `loop-file=inf`/`loop-playlist=false`.

## Decisiones
- Precedencia `Track` sobre `Playlist` cuando ambos bucles están activos (el bucle de fichero repite la
  pista actual aunque la playlist esté en bucle).
- `loop_property_enabled` con flag `allow_force` para modelar que `loop-file` no acepta `force`.
- Forward recomputa desde el `MpvState` vivo (no de un valor aislado) porque `LoopStatus` depende de dos
  propiedades.

## Follow-ups
- El brazo `loop-file`/`loop-playlist` de `handle_mpv_event` escribe `status.loop_mode`, aunque
  `merge_status` ya lo re-deriva de `MpvState`; inofensivo (last-writer-wins sobre la fuente viva).
