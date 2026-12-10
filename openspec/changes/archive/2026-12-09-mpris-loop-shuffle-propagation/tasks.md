# Tasks

## 1. RED — Tests que fallan

- [x] 1.1 (events.rs) Tests puros de `loop_playlist_enabled`: `Bool(true/false)` → `Some(true/false)`; `"no"` → `Some(false)`; `"inf"`/`"force"` → `Some(true)`; valor no reconocido (número/`"weird"`) → `None`. Verificación: FALLA (RED).
- [x] 1.2 (main.rs) Tests puros de `mpris_update_for_mpv_event`: `shuffle` true/false → `Some(Shuffle(..))`; `loop-playlist` `"inf"`/`"force"`/`true` → `Some(LoopStatus("Playlist"))`, `false`/`"no"` → `"None"`; `volume`/desconocida/no reconocida → `None`. Verificación: FALLA (RED).
- [x] 1.3 (controller.rs) Test de `update_state_from_event` para `loop-playlist`: con `"inf"`/`"force"`/`true` → `MpvState.loop_playlist = true`; `false`/`"no"` → `false`; valor no reconocido no cambia. Verificación: FALLA (RED).
- [x] 1.4 (bus, opcional) Test de emisión para el camino `shuffle`→`set_shuffle_value`→`PropertiesChanged`, reutilizando el patrón de `player.rs`. Si no es viable sin `MpvController`, OMITIR y justificar (ya cubierto por los tests de `player.rs`).

## 2. GREEN — Implementación mínima

- [x] 2.1 Añadir `loop_playlist_enabled` en `src/mpv/events.rs`. Verificación: test 1.1 VERDE.
- [x] 2.2 Añadir `enum MprisUpdate` + `mpris_update_for_mpv_event` en `main.rs` usando el helper; aplicar en `handle_mpv_event` con `set_shuffle_value`/`set_loop_status_value`. Verificación: test 1.2 VERDE.
- [x] 2.3 `controller.rs::update_state_from_event`: arm `loop-playlist` usa `loop_playlist_enabled` (no `as_bool`). Verificación: test 1.3 VERDE; `/api/status` `loop_mode` correcto.
- [x] 2.4 No alterar los brazos existentes ni `player.rs`. Verificación: suite completa sin regresiones.

## 3. REFACTOR / CALIDAD

- [x] 3.1 `cargo clippy --all-targets -- -D warnings` y `cargo fmt -- --check` limpios. Verificación: ambos OK.

## 4. Verificación e2e y despliegue

- [x] 4.1 `cargo test` completo en VERDE. Verificación: 0 fallos.
- [x] 4.2 Build release; reinstalar binario (servicio detenido) y reiniciar. Verificación: servicio `active`; `/api/status` OK.
- [x] 4.3 e2e real: por IPC de mpv (`/tmp/mpv-dank-subsonic.sock`), `set_property shuffle true` y `loop-playlist "inf"`; verificar con `dbus-monitor` emisión de `PropertiesChanged` `Shuffle=true`/`LoopStatus="Playlist"` y `/api/status` `shuffle:true`/`loopMode:"Playlist"`; restaurar. Verificación: señales + estado observados.
- [x] 4.4 Auditoría `@rust-reviewer`. Verificación: PASS o hallazgos aplicados.

## 5. Cierre

- [x] 5.1 `openspec archive mpris-loop-shuffle-propagation --yes`.
- [x] 5.2 `docs/mpris-loop-shuffle-propagation.md`; actualizar `plans/` y `HANDOFF.md`.
