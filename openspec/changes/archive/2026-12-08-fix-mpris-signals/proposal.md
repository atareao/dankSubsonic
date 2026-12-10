# Propuesta: Corregir señales MPRIS del daemon y la carátula del bar (fix-mpris-signals)

## Why

El daemon implementa MPRIS con `zbus` pero muta sus propiedades internas (`PlaybackStatus`,
`Metadata`) **sin emitir `PropertiesChanged`**. Verificado con `dbus-monitor`: al cambiar de
pista/estado, de 192 señales `PropertiesChanged` capturadas en el bus, **0** provienen del daemon.
Los clientes MPRIS (el shell DMS) cachean esas propiedades y solo se actualizan con esa señal, así
que nunca ven `Playing` ni el título nuevo: el **visualizador de audio nunca arranca** (cava no se
lanza) y el widget multimedia nativo muestra metadatos obsoletos.

Además, la carátula del widget del plugin es **invisible**: `DankSubsonicWidget.qml:215` usa
`Theme.barThickness - 12`, pero `Theme.barThickness` es una **función** (`Theme.qml`), no una
propiedad, así que el resultado es `NaN` y el `CoverArtCache` no se dibuja.

## What Changes

- **Daemon (zbus):** emitir `org.freedesktop.DBus.Properties.PropertiesChanged` sobre
  `org.mpris.MediaPlayer2.Player` cuando cambian `PlaybackStatus` y `Metadata`, usando el
  `SignalEmitter` generado por `zbus` (métodos `<prop>_changed`). El emisor se asocia a `PlayerImpl`
  tras construir la conexión, sin reentrar en el `ObjectServer`.
- **Frontend (bar):** corregir la carátula para usar una dimensión válida (`Theme.iconSizeMedium`,
  20 px), igual que el visualizador, eliminando el `NaN`.

## Capabilities

### New Capabilities
- `mpris`: emisión de `PropertiesChanged` (`PlaybackStatus` y `Metadata`) por el daemon.

### Modified Capabilities
- `frontend-bar`: la carátula del bar DEBE usar una dimensión válida y nativa.

## Impact

- `dankSubsonic/daemon/src/mpris/player.rs` (emitir señales + `set_signal_emitter`).
- `dankSubsonic/daemon/src/main.rs` (asociar el `SignalEmitter` a la conexión tras `serve_at`).
- `dankSubsonic/DankSubsonicWidget.qml` (bloque `CoverArtCache`).
- Sin cambios de contrato HTTP. Efecto observable: cava arranca al reproducir (barras animadas) y el
  widget nativo muestra el título actual.

## No-goals

- No se reescribe el modelo MPRIS ni se añade `Seeked`/`Position` reactiva.
- No se toca la cola, el cache de carátulas ni el contrato HTTP.
