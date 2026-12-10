# PLAN-005 — fix-mpris-signals

- **Issue:** (no aplica — sin repo git; petición directa del usuario)
- **OpenSpec change:** `openspec/changes/fix-mpris-signals/` (capabilities: `mpris` nueva, `frontend-bar` delta)
- **Estado:** COMPLETADO y archivado (fix verificado e2e).

## Objetivo

Eliminar las dos regresiones detectadas en el widget del bar de DankSubsonic:

1. **Visualizador de audio que no anima.** Causa raíz: el daemon (`mpris/player.rs`) muta
   `PlaybackStatus`/`Metadata` sin emitir `PropertiesChanged`, así que el shell DMS nunca ve
   `Playing` → `AudioVisualization.live` es `false` → `CavaService.refCount` no sube → **cava nunca
   arranca**. (Verificado con `dbus-monitor`: 0 señales del daemon de 192 capturadas.)
2. **Carátula invisible.** `DankSubsonicWidget.qml:215` usa `Theme.barThickness - 12`, pero
   `Theme.barThickness` es una **función** → `NaN` → el `CoverArtCache` no se dibuja.

## Alcance

- `dankSubsonic/daemon/src/mpris/player.rs`: añadir `signal_emitter` y emitir `<prop>_changed` en
  `set_playback_status` / `update_metadata`.
- `dankSubsonic/daemon/src/main.rs`: asociar `SignalEmitter::from_parts(connection, path)` tras
  `.build()`.
- `dankSubsonic/DankSubsonicWidget.qml`: `CoverArtCache` a `Theme.iconSizeMedium` (20 px).

## Fuera de alcance

- Cache de carátulas (`cover_cache.rs` follow-ups), contrato HTTP, cola, Seeked/Position reactiva.

## Arquitectura del fix (zbus 6.6)

- El macro `#[interface]` genera `pub async fn <prop>_changed(&self, emitter: &SignalEmitter<'_>)`
  que emite `org.freedesktop.DBus.Properties.PropertiesChanged` (visto en
  `zbus_macros-6.6.0/src/iface.rs:743`).
- `SignalEmitter::from_parts(conn, path)` (`zbus-6.x/src/object_server/signal_emitter.rs`) permite
  construir el emisor sin tocar el `ObjectServer` → **sin riesgo de deadlock** desde `Play/Pause/Stop`.
- `PlayerImpl` es `Clone` compartiendo `Arc<...>`; el emitter se asocia una vez y lo ven todas las
  copias servidas.

## Tareas

- [x] **RED** Rust: test `#[tokio::test]` en `src/mpris/player.rs` con bus de sesión + nombre único +
  `zbus::fdo::PropertiesProxy::receive_properties_changed`; afirmar `PlaybackStatus`/`Metadata`.
  `cargo test mpris` → rojo.
- [x] **GREEN** Rust: campo `signal_emitter` + `set_signal_emitter`; emitir en los setters; asociar
  en `main.rs`. `cargo test` verde.
- [x] **REFACTOR** Rust: `cargo fmt`, `cargo clippy -- -D warnings`, `cargo check`.
- [x] **RED/GREEN** QML: `CoverArtCache` a `Theme.iconSizeMedium`; `/usr/lib/qt6/bin/qmllint`.
- [x] **VERIFY** runtime: `pgrep cava` arranca, barras animan, carátula visible, widget nativo con
  título actual, `dbus-monitor` muestra `PropertiesChanged`.
- [x] **Cierre**: `docs/` + `HANDOFF.md` + `openspec archive fix-mpris-signals` + renombrar este plan
  a `PLAN-005-ARCHIVED.md`.

## Referencias

- `openspec/changes/fix-mpris-signals/{proposal.md,tasks.md,specs/}`.
- `docs/widget-bar-visualizer.md` (feature previa; su verificación visual no detectó el bug).
- Causa raíz cubierta por la spec existente `openspec/specs/playback-status/spec.md` (sincronizar
  MPRIS) pero nunca implementada como emisión de señales.
