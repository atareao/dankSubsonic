# Design

## Context

Ver `proposal.md - Why`. Estado actual de `dankSubsonic/daemon/src/mpris/player.rs`:

- Existe el enum `PropertyChange { PlaybackStatus, Metadata }` y `emit_property_change(which)` que
  clona el `SignalEmitter` y despacha a `playback_status_changed` / `metadata_changed`.
- `set_playback_status` es `async`, escribe el `RwLock` y `await` la emisión; `update_metadata`
  suelta el lock antes de emitir.
- Los setters internos `set_loop_status_value` / `set_shuffle_value` / `set_volume_value` mutan sin
  emitir (los dos primeros marcados `#[allow(dead_code)]`).
- Los setters de interfaz `set_loop_status` / `set_shuffle` / `set_volume` son **síncronos**, usan
  `try_write()` y luego invocan el callback; no pueden `await`.

## Goals / Non-Goals

**Goals:**
- Emitir `PropertiesChanged` para `LoopStatus`, `Shuffle` y `Volume` en ambos caminos (mutación
  interna desde el daemon y escritura vía D-Bus), reutilizando el patrón existente.

**Non-Goals:**
- No se toca `Position` (se actualiza por sondeo/invalidación según el estándar MPRIS).
- No se cambia la semántica de `PlaybackStatus`/`Metadata` ni los callbacks.
- No se modifican firmas D-Bus visibles ni el QML.

## Decisions

- **D1 — Ampliar `PropertyChange` con `LoopStatus`, `Shuffle`, `Volume`.** Reutiliza el despacho
  central `emit_property_change` idéntico a `PlaybackStatus`; alternativa descartada: emitir inline
  en cada setter (duplicaría el manejo de "sin emitter" y el logging).
- **D2 — Emitir en los setters internos `set_*_value`.** Es el camino real cuando cambia el estado
  desde `main.rs` (p. ej. evento de volumen de mpv → `set_volume_value`). Patrón idéntico a
  `set_playback_status`.
- **D3 — Los setters D-Bus NO emiten manualmente (zbus ya lo hace).** En zbus, un
  `#[zbus(property)]` de lectura/escritura invoca automáticamente `<prop>_changed` al ejecutarse el
  setter, emitiendo `PropertiesChanged` una vez. Por tanto, `set_loop_status`/`set_shuffle`/`set_volume`
  solo DEBEN mutar el valor e invocar el callback; añadir una emisión manual produciría DOBLE señal
  (verificado empíricamente: el test D-Bus pasaba ya en RED). Alternativa descartada: `emits_changed_signal = "false"`
  + emisión manual (evita la doble señal, pero mezcla dos paradigmas y pierde la notificación automática).
- **D4 — Setters de interfaz como `async fn` con `write().await`.** Permiten soltar el lock sin
  `try_write` y conservan `clamp` y callback. (Ya no necesitan `await` de la emisión, que es
  automática.)
- **D5 — Sin `SignalEmitter` la mutación se aplica igual** (misma guarda en `emit_property_change`).

## Risks / Trade-offs

- [Cambiar un property setter D-Bus de sync a async altera el trait generado] → `zbus` soporta
  ambos; se valida con `cargo check`/`clippy` y con los tests de integración de bus (`PlayerImpl`
  servido en bus de sesión real).
- [Duplicidad si un camino D-Bus y un evento mpv emiten casi a la vez] → tolerado: MPRIS admite
  `PropertiesChanged` redundantes; los clientes deduplican por valor. No rompe ningún escenario.
- [Tests de bus introducen jugador efímero `…danksubsonic.test.*`] → ya documentado; se acepta el
  ruido transitorio en logs.

## Migration Plan

Desarrollo TDD (RED→GREEN→REFACTOR) en `player.rs`; sin migración de datos ni D-Bus. Despliegue:
`cargo build --release` y reinstalación del binario con el servicio **detenido** (evitar ETXTBSY),
luego `systemctl --user restart dank-subsonic-daemon` y verificación con `dbus-monitor`.

## Open Questions

- Ninguna bloqueante. Se decidirá en implementación si `set_volume_value` debe omitir la emisión
  cuando el valor no cambia (optimización), reevaluable con los tests.
