# fix-mpris-signals

## Qué es

Corrige dos regresiones del widget del bar del plugin DankSubsonic:

1. **La carátula no se dibujaba.**
2. **El visualizador de audio no animaba** (cava nunca arrancaba) y el widget multimedia nativo mostraba metadatos obsoletos.

## Ficheros implicados

- `dankSubsonic/daemon/src/mpris/player.rs` — emisión de `PropertiesChanged`; tests inline.
- `dankSubsonic/daemon/src/main.rs` — asocia el `SignalEmitter` a la conexión.
- `dankSubsonic/DankSubsonicWidget.qml` — dimensión de la carátula.
- OpenSpec: `openspec/specs/mpris/spec.md` (nueva), `openspec/specs/frontend-bar/spec.md` (delta).

## Causa raíz

### 1) Visualizador (daemon)

El daemon implementa MPRIS con `zbus` pero mutaba `PlaybackStatus`/`Metadata` **sin emitir**
`org.freedesktop.DBus.Properties.PropertiesChanged`. Verificado con `dbus-monitor`: al cambiar de
pista/estado, **0** señales provenían del daemon (de 192 capturadas). Los clientes MPRIS cachean
esas propiedades y solo se refrescan con esa señal, así que el shell DMS nunca veía `Playing` →
`AudioVisualization.live = false` → `CavaService` no subía el refcount → **cava no arrancaba** (y el
widget nativo quedaba con el título viejo).

### 2) Carátula (QML)

`DankSubsonicWidget.qml` usaba `width: Math.max(16, Theme.barThickness - 12)`, pero
`Theme.barThickness` es una **función** (`Theme.qml`), no una propiedad → `NaN` → el `CoverArtCache`
quedaba invisible.

## Cómo funciona el fix

- **Daemon:** `PlayerImpl` guarda un `signal_emitter` (`Arc<StdRwLock<Option<SignalEmitter<'static>>>>`).
  Tras `.build()` en `main.rs` se hace `set_signal_emitter(SignalEmitter::from_parts(connection.clone(),
  ObjectPath::from_static_str_unchecked("/org/mpris/MediaPlayer2")))`. `set_playback_status` y
  `update_metadata` emiten (`playback_status_changed` / `metadata_changed`) tras mutar, **soltando el
  lock antes del `.await`** y sin reentrar en el `ObjectServer` (sin deadlock desde `Play/Pause/Stop`).
  Si aún no hay emitter, se registra a `debug` y no falla.
- **QML:** la carátula usa `Theme.iconSizeMedium` (20 px), igual que el `AudioVisualization` contiguo.

## Errores encontrados durante la verificación (y correcciones)

- **Falso verde en los tests MPRIS:** el nombre D-Bus del test terminaba en `.{n}` (elemento que
  empieza por dígito), inválido para D-Bus. `Builder::build()` fallaba y `setup()` tragaba el error con
  `.ok()?`, así que los 3 tests **se saltaban y "pasaban"**. Corregido: nombre `…test.p{pid}.t{n}`,
  y `setup()` solo salta si falta `DBUS_SESSION_BUS_ADDRESS` (`.expect` si el build falla). RED real
  demostrado (desactivar la emisión → `timed out waiting for PlaybackStatus PropertiesChanged`).
- **`DMS_DISABLE_HOT_RELOAD=1`** en el shell: los cambios QML **no** se aplican al guardar; hay que
  **reiniciar el shell** (`dms restart`) para que el plugin recargue.
- **`cp` ETXTBSY:** copiar sobre `~/.local/bin/dank-subsonic-daemon` con el servicio corriendo falla;
  parar (`systemctl --user stop`) → copiar → `start`.

## Verificación (e2e)

- `cargo test` 85/85; `cargo test mpris` 3/3 ejecutando (sin skip); `clippy -D warnings` y `fmt --check` limpios.
- Daemon reinstalado (binario con el fix) y servicio `active`.
- `dbus-monitor` captura `PropertiesChanged`/`PlaybackStatus` con el daemon como sender.
- Al reproducir: `pgrep cava` → `cava -p /tmp/dms-cava-*.conf`; las **barras animan** (diff entre frames ≠ 0).
- **Carátula** visible en el bar (captura antes/después).

## Config / operación

- Servicio daemon: `systemctl --user {restart,status} dank-subsonic-daemon`; binario `~/.local/bin/dank-subsonic-daemon`.
- El plugin se carga por **symlink** `~/.config/dms/plugins/dankSubsonic → /home/lorenzo/sandbox/desk/dankSubsonic`.
- Como el hot-reload está desactivado, tras editar QML: `dms restart`.

## Follow-ups

- Emitir `PropertiesChanged` también para `LoopStatus`/`Shuffle`/`Volume` (seguimiento del reviewer).
- Nota: los tests crean un jugador MPRIS `…danksubsonic.test.*` efímero en el bus de sesión; el shell
  lo ve un instante (ruido en logs). Considerar un nombre/namespace que el shell ignore.
- Follow-ups preexistentes de `cover_cache.rs` (ver `docs/widget-bar-controls.md`).
