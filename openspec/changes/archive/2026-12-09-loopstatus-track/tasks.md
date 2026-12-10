# Tasks

## 1. RED — Tests que fallan

- [x] 1.1 (events.rs) `loop_property_enabled`: cubre bool y strings `"inf"/"force"/"yes"`/`"no"`/`""`/desconocido. (Renombrar los tests existentes de `loop_playlist_enabled`.) Verificación: FALLA (RED) por el rename/helper.
- [x] 1.2 (events.rs) `derive_loop_status`: `(true,false)`→"Track"; `(false,true)`→"Playlist"; `(true,true)`→"Track"; `(false,false)`→"None". Verificación: FALLA (RED).
- [x] 1.3 (controller.rs) `update_state_from_event` arm `loop-file`: `"inf"`/`true`→`loop_file=true`; `false`/`"no"`→`false`; desconocido no cambia. Verificación: FALLA (RED).
- [x] 1.4 (main.rs) `mpris_update_for_mpv_event`: `"loop-file"` reconocido → `RecomputeLoopStatus`; `"loop-playlist"` reconocido → `RecomputeLoopStatus`; `"shuffle"`→`Shuffle`; desconocido/no reconocido → `None`. Verificación: FALLA (RED).
- [x] 1.5 (http/state.rs) `merge_status` `loop_mode`: `(loop_file=true, loop_playlist=*)`→"Track"; `(false,true)`→"Playlist"; `(false,false)`→"None". Verificación: FALLA (RED).
- [x] 1.6 (opcional, bus) emisión `PropertiesChanged` para `loop-file`→`set_loop_status_value("Track")`. Si no viable sin mpv, cubrir por tests puros y `player.rs`; justificar.

## 2. GREEN — Implementación mínima

- [x] 2.1 Renombrar `loop_playlist_enabled`→`loop_property_enabled` y añadir `derive_loop_status` en `events.rs`; añadir `MpvCommand::set_loop_file(bool)` (y `get_loop_file`). Verificación: 1.1–1.2 VERDE.
- [x] 2.2 `MpvState.loop_file`; observar `loop-file` (id 9); arm en `update_state_from_event`; `get_property("loop-file")`. Verificación: 1.3 VERDE.
- [x] 2.3 `main.rs`: `MprisUpdate::RecomputeLoopStatus`; `mpris_update_for_mpv_event` actualizado; `handle_mpv_event` recomputa `LoopStatus` desde `mpv.get_state()`. Verificación: 1.4 VERDE.
- [x] 2.4 `set_loop_status_callback` mapea `"None"/"Track"/"Playlist"` a los dos toggles. Verificación: e2e.
- [x] 2.5 `merge_status` usa `derive_loop_status`. Verificación: 1.5 VERDE.
- [x] 2.6 No alterar brazos existentes ni `player.rs`. Verificación: suite sin regresiones.

## 3. REFACTOR / CALIDAD

- [x] 3.1 `cargo clippy --all-targets -- -D warnings` y `cargo fmt -- --check` limpios.

## 4. Verificación e2e y despliegue

- [x] 4.1 `cargo test` completo en VERDE. Verificación: 0 fallos.
- [x] 4.2 Build release; reinstalar binario (servicio detenido) y reiniciar. Verificación: `active`; `/api/status` OK.
- [x] 4.3 e2e real (mpv IPC): `loop-file "inf"` → MPRIS `LoopStatus="Track"` y `loopMode="Track"`; `loop-playlist "inf"` (loop-file off) → `"Playlist"`; ambas off → `"None"`. Restaurar.
- [x] 4.4 Auditoría `@rust-reviewer`. Verificación: PASS o hallazgos aplicados.

## 5. Cierre

- [x] 5.1 `openspec archive loopstatus-track --yes`.
- [x] 5.2 `docs/loopstatus-track.md`; actualizar `plans/` y `HANDOFF.md`.
