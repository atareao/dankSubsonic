# mpris-loop-shuffle-propagation

## Qué es
El daemon refleja en MPRIS (`Shuffle`, `LoopStatus`) y en `/api/status` (`shuffle`, `loop_mode`) los
cambios de `shuffle`/`loop-playlist` que ocurren dentro de mpv (atajo del reproductor, bucle de
playlist, otro cliente), no solo los pedidos por un cliente MPRIS.

## Ficheros implicados
- `dankSubsonic/daemon/src/mpv/events.rs` — helper puro `loop_playlist_enabled`.
- `dankSubsonic/daemon/src/main.rs` — `mpris_update_for_mpv_event` + brazos `shuffle`/`loop-playlist` en `handle_mpv_event`.
- `dankSubsonic/daemon/src/mpv/controller.rs` — arm `loop-playlist` en `update_state_from_event`.
- Specs: `openspec/specs/mpris/spec.md` y `openspec/specs/daemon-status/spec.md`.
- Change archivado: `openspec/changes/archive/2026-12-09-mpris-loop-shuffle-propagation/`. Plan: `plans/PLAN-008-ARCHIVED.md`.

## Cómo funciona
- **Helper puro `loop_playlist_enabled(&serde_json::Value) -> Option<bool>`**: en mpv 0.42
  `loop-playlist` es una *choice*, no binaria: `get_property` devuelve `false` (off) o `"inf"`/
  `"force"` (on). El helper normaliza: `Bool(b)`→`b`; `"inf"/"force"/"yes"`→`true`; `"no"/""`→`false`;
  resto→`None`.
- **MPRIS**: `handle_mpv_event` (main.rs) mapea el evento con `mpris_update_for_mpv_event`
  (`shuffle`→`Shuffle(bool)`; `loop-playlist`→`LoopStatus("Playlist"|"None")`) y llama a
  `PlayerImpl::set_shuffle_value`/`set_loop_status_value` (emiten `PropertiesChanged`).
- **Estado**: `controller.rs::update_state_from_event` usa el helper para poblar
  `MpvState.loop_playlist`; `merge_status` deriva `/api/status` (`loop_mode = "Playlist"|"None"`).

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
Verificación e2e (mpv IPC en `/tmp/mpv-dank-subsonic.sock`):
`{"command":["set_property","shuffle",true]}`, `{"command":["set_property","loop-playlist","inf"]}`
→ `dbus-monitor` muestra `PropertiesChanged` de `Shuffle`/`LoopStatus`;
`/api/status` muestra `shuffle:true`/`loopMode:"Playlist"`.

## Decisiones
- `loop-playlist` es *choice*: usar un helper de parsing en vez de `as_bool()` (que fallaba con
  strings y dejaba `loop_mode` stale). Helper compartido por ambos consumidores.
- `MpvState.loop_playlist` se mantiene `bool` (modelo on/off cubre tanto estado como MPRIS).
- `LoopStatus = "Track"` fuera de alcance (mpv solo expone bucle de playlist, no `loop-file`).

## Follow-ups
- Reflejar `loop-file` (bucle de pista) si se desea soportar `LoopStatus = "Track"`.
- El brazo `loop-playlist` de `handle_mpv_event` escribe `status.loop_mode`, aunque `merge_status`
  ya lo re-deriva de `MpvState`; inofensivo (last-writer-wins sobre la fuente viva).
