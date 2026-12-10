# Tasks

## 1. RED — Tests que fallan

- [x] 1.1 Añadir test de bus `set_loop_status_value_emits_properties_changed`: `PlayerImpl` servido con `SignalEmitter`, invocar `set_loop_status_value("Track")` y esperar `PropertiesChanged` con `LoopStatus = "Track"` (timeout). Verificación: `cargo test mpris` — el test nuevo FALLA (RED) y los existentes siguen verdes.
- [x] 1.2 Añadir test `set_shuffle_value_emits_properties_changed`: invocar `set_shuffle_value(true)` y esperar `Shuffle = true`. Verificación: test FALLA (RED).
- [x] 1.3 Añadir test `set_volume_value_emits_properties_changed`: invocar `set_volume_value(0.42)` y esperar `Volume = 0.42`; y caso `set_volume_value(1.7)` → `Volume = 1.0` (clamp). Verificación: tests FALLAN (RED).
- [x] 1.4 Añadir test `dbus_set_volume_emits_properties_changed_and_invokes_callback_once` (cliente escribe la propiedad vía `org.freedesktop.DBus.Properties.Set`, se observa `PropertiesChanged` + callback exactamente una vez) y un test/aserción de NO duplicado (se observan las señales en una ventana corta y se cuenta 1). NOTA: este test ya pasa en RED porque zbus auto-emite; su valor es la aserción anti-duplicado. Verificación: la aserción de duplicado FALLA (RED) con la emisión manual y pasa tras quitarla.

## 2. GREEN — Implementación mínima

- [x] 2.1 Ampliar `enum PropertyChange` con `LoopStatus`, `Shuffle`, `Volume` y añadir sus brazos en `emit_property_change` (`loop_status_changed`/`shuffle_changed`/`volume_changed`). Verificación: `cargo test mpris` en VERDE.
- [x] 2.2 Hacer que `set_loop_status_value`, `set_shuffle_value` y `set_volume_value` emitan tras mutar (patrón `set_playback_status`, sin retener locks al emitir). Verificación: tests 1.1–1.3 en VERDE.
- [x] 2.3 Convertir `set_loop_status`, `set_shuffle` y `set_volume` (interfaz D-Bus) a `async fn` usando `write().await`, conservando el `clamp` y la invocación del callback, y emitiendo la señal. Verificación: test 1.4 en VERDE; `cargo check` sin errores.
- [x] 2.4 Ajustar `main.rs` si alguna llamada a los setters internos requiere `await` (ya lo hacía para `set_volume_value`). Verificación: `cargo check` sin errores.

## 3. REFACTOR / CALIDAD

- [x] 3.1 Retirar `#[allow(dead_code)]` de los setters internos si dejan de estar muertos. Verificación: `cargo clippy --all-targets -- -D warnings` limpio.
- [x] 3.2 `cargo fmt -- --check` y `cargo clippy --all-targets -- -D warnings` limpios. Verificación: ambos comandos terminan con éxito.

## 4. Verificación e2e y despliegue

- [x] 4.1 Suite completa `cargo test` en VERDE (sin regresiones). Verificación: 0 fallos.
- [x] 4.2 `cargo build --release`; detener servicio, instalar binario en `~/.local/bin/dank-subsonic-daemon`, reiniciar. Verificación: `systemctl --user status dank-subsonic-daemon` = `active`; `curl -s http://127.0.0.1:47821/api/status` responde.
- [x] 4.3 Verificar en `dbus-monitor` que escribir volumen/repeat/shuffle desde un cliente emite `PropertiesChanged`. Verificación: señales observadas.
- [x] 4.4 Auditoría `@rust-reviewer` del diff. Verificación: PASS o hallazgos aplicados.

## 5. Cierre

- [x] 5.1 `openspec archive emit-props-loop-shuffle-volume --yes` (fusiona delta en `openspec/specs/mpris/spec.md`).
- [x] 5.2 Crear `docs/emit-props-loop-shuffle-volume.md` y actualizar `plans/` + `HANDOFF.md`.
