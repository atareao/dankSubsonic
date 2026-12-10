# Checklist TDD — fix-mpris-signals

## Fase 1 — Daemon (Rust / zbus): emitir PropertiesChanged

### RED
- [x] Test inline en `src/mpris/player.rs` (`#[cfg(test)] mod tests`, `#[tokio::test]`): construir un `PlayerImpl`, servirlo en el bus de sesión con un nombre único (`org.mpris.MediaPlayer2.danksubsonic.test.<pid>`), asociar `SignalEmitter::from_parts(conn.clone(), "/org/mpris/MediaPlayer2")`, suscribirse a `PropertiesChanged` (segunda conexión + `zbus::fdo::PropertiesProxy::receive_properties_changed`), invocar `set_playback_status("Playing")` y afirmar `interface == org.mpris.MediaPlayer2.Player` y `changed["PlaybackStatus"] == "Playing"`. Si no hay bus de sesión, el test se salta (return temprano).
- [x] Test análogo para `update_metadata(Some(&track))` y `update_metadata(None)`: emitir `Metadata` (con/sin `xesam:title`).
- [x] Ejecutar `cargo test mpris` → **RED** (hoy no se emite ninguna señal).

### GREEN
- [x] `PlayerImpl`: añadir campo `signal_emitter: Arc<StdRwLock<Option<zbus::object_server::SignalEmitter<'static>>>>` y `pub fn set_signal_emitter(&self, emitter: SignalEmitter<'static>)`.
- [x] `set_playback_status`: tras `*self.playback_status.write().await = ...`, clonar el emitter y, si existe, `self.playback_status_changed(&emitter).await` (ignorar/log el error).
- [x] `update_metadata`: soltar el write-guard de `metadata` y luego emitir `self.metadata_changed(&emitter).await`.
- [x] `main.rs`: tras `.build()`, `mpris_player.set_signal_emitter(SignalEmitter::from_parts(connection.clone(), ObjectPath::from_static_str_unchecked("/org/mpris/MediaPlayer2")))`.
- [x] `cargo test mpris` → **GREEN**; `cargo test` completo verde.

### REFACTOR
- [x] `cargo fmt`; `cargo clippy -- -D warnings` sin avisos; `cargo check`.

## Fase 2 — Frontend (QML): carátula con dimensión válida

### RED
- [x] Comprobar con `/usr/lib/qt6/bin/qmllint` que el fichero parsea (baseline).

### GREEN
- [x] `DankSubsonicWidget.qml` (bloque `CoverArtCache`, L215): `width: Theme.iconSizeMedium` y `height: width` (20 px, igual que el `AudioVisualization` contiguo).

### VERIFY
- [x] `/usr/lib/qt6/bin/{qmlformat,qmllint}` sin errores de parseo/estilo (los avisos por módulos DMS no resolubles son esperados).

## Verificación runtime (end-to-end)
- [x] Recargar el plugin (`dms` recarga al guardar) y reproducir una pista.
- [x] `pgrep cava` arranca durante la reproducción; las barras del bar **animan**.
- [x] La **carátula** se ve en el bar.
- [x] `dbus-monitor` muestra `PropertiesChanged` del daemon `danksubsonic` al cambiar pista/estado.
- [x] El widget multimedia **nativo** muestra el título actual (ya no se queda estancado).

## Cierre
- [x] `docs/fix-mpris-signals.md` (o actualizar `docs/widget-bar-visualizer.md`) con causa raíz y fix.
- [x] Actualizar `plans/PLAN-005.md`, `HANDOFF.md`.
- [x] `openspec validate fix-mpris-signals` y `openspec archive fix-mpris-signals`.

## Hallazgos durante la verificación (importante)
- [x] **Falso verde detectado y corregido:** el nombre D-Bus del test terminaba en `.{n}` (elemento que empieza por dígito) → D-Bus lo rechaza; `Builder::build()` fallaba y `.ok()?` lo tragaba → los 3 tests "pasaban" saltándose. Corregido a `…test.p{pid}.t{n}` y `setup()` ahora solo salta si falta `DBUS_SESSION_BUS_ADDRESS` (`.expect` si el build falla). RED real verificado.
- [x] **`DMS_DISABLE_HOT_RELOAD=1`** en el shell: los cambios del plugin QML NO se aplican al guardar; hay que **reiniciar el shell** (`dms restart` / `systemctl --user restart dms.service`).
- [x] `cp` al binario en uso falla con **ETXTBSY**: parar el servicio antes de copiar.

## Verificación runtime (resultado)
- [x] Daemon reinstalado (binario con el fix) y servicio `active`.
- [x] `PropertiesChanged`/`PlaybackStatus` del daemon capturado con `dbus-monitor` (sender = PID del daemon).
- [x] `cava` arranca al reproducir (`pgrep cava` → `cava -p /tmp/dms-cava-*.conf`).
- [x] **Carátula** visible en el bar (captura antes/después; ausente → presente tras reiniciar el shell).
- [x] **Barras del visualizador animan** (diff entre frames ≠ 0).
