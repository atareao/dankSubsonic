# emit-props-loop-shuffle-volume

## Qué es
El daemon `dank-subsonic-daemon` (MPRIS) emite ahora
`org.freedesktop.DBus.Properties.PropertiesChanged` también para `LoopStatus`, `Shuffle` y
`Volume`, no solo para `PlaybackStatus`/`Metadata`. Los clientes MPRIS (shell DMS, panel
multimedia nativo) observan cambios de volumen/repeat/shuffle sin releer la propiedad.

## Ficheros implicados
- `dankSubsonic/daemon/src/mpris/player.rs` — enum `PropertyChange` (+`LoopStatus`/`Shuffle`/
  `Volume`), `emit_property_change`, setters internos y setters de interfaz D-Bus.
- Spec: `openspec/specs/mpris/spec.md` (4 requisitos nuevos). Change archivado:
  `openspec/changes/archive/2026-12-09-emit-props-loop-shuffle-volume/`.
- Plan: `plans/PLAN-006.md`.

## Cómo funciona
- **Setters internos** `set_loop_status_value`/`set_shuffle_value`/`set_volume_value` (fuera del
  bloque `#[interface]`): escriben el `RwLock` y `await` una emisión manual vía
  `emit_property_change(PropertyChange::…)`, usando los métodos generados por `zbus`
  (`loop_status_changed`/`shuffle_changed`/`volume_changed`). Patrón idéntico a
  `set_playback_status`.
- **Setters de interfaz** `set_loop_status`/`set_shuffle`/`set_volume` (dentro de `#[interface]`,
  propiedad de lectura/escritura): solo escriben el valor (`write().await`, `clamp(0.0,1.0)` en
  volumen) e invocan el callback. **No** emiten manualmente: `zbus` invoca automáticamente
  `<prop>_changed` al ejecutarse el setter. Emitir a mano produciría señal duplicada.
- Si no hay `SignalEmitter` asociado (arranque), la mutación se aplica sin emitir ni fallar
  (guarda ya existente en `emit_property_change`).

## Variables / configuración
Ninguna nueva. Sin cambios en QML ni firmas D-Bus observables.

## Cómo habilitar / desplegar
```
cd dankSubsonic/daemon
cargo build --release
systemctl --user stop dank-subsonic-daemon            # evitar ETXTBSY al copiar
install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon
systemctl --user start dank-subsonic-daemon
```
Verificación: `curl -s http://127.0.0.1:47821/api/status` y observación de `PropertiesChanged`
con `dbus-monitor` al escribir `Volume`/`LoopStatus` desde un cliente.

## Decisiones
- Emisión manual SOLO en los setters internos; los de interfaz confían en la auto-emisión de
  `zbus`. Decisión tomada tras detectar una señal doble (un test D-Bus pasaba ya en RED porque
  `zbus` auto-emitía); ver `design.md` del change archivado (D3).
- Se conservó `clamp(0.0,1.0)` del volumen en ambos caminos.
- Setters de interfaz convertidos a `async fn` con `write().await`.

## Follow-ups
- El round-trip real de volumen (MPRIS Set → callback → `mpv.set_volume` → evento mpv →
  `set_volume_value` → emisión) puede producir un segundo `PropertiesChanged` para el mismo
  valor; es una emisión de otro subsistema (permitida por MPRIS), no un duplicado del mismo set.
- `set_loop_status_value`/`set_shuffle_value` solo se ejercitan en tests (API pública para
  integraciones externas); llevan `#[allow(dead_code, reason=…)]`.
