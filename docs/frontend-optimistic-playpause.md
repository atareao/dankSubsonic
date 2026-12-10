# Feedback optimista de play/pausa en el bar (frontend-optimistic-playpause)

## Qué es

El icono de play/pausa del widget del bar (y del popout) ahora refleja el cambio de estado **inmediatamente al pulsar** (mismo frame), sin esperar la confirmación del daemon ni el siguiente ciclo de sondeo (polling de 2 s). Si la orden HTTP falla, el icono revierte al estado conocido previo. Mientras una orden está pendiente, un sondeo obsoleto dentro de la ventana de gracia (~3 s) no hace parpadear el icono; solo la confirmación (estado igual al solicitado) o la expiración de la gracia lo resuelven.

## Ficheros implicados

### Nuevos
- `dankSubsonic/PlaybackOptimism/PlaybackOptimism.qml` — Resolutor puro de estado optimista (QtObject, testeable).
- `dankSubsonic/PlaybackOptimism/qmldir` — Declaración de módulo QML `PlaybackOptimism 1.0`.
- `dankSubsonic/tests/tst_PlaybackOptimism.qml` — Tests QtQuickTest (6 escenarios).

### Modificados
- `dankSubsonic/SubsonicService.qml`:
  - Instancia `playbackOptimism` (tipo `PlaybackOptimism`, declarado en el mismo `qmldir` del plugin; **NO** importar el módulo desde dentro de sí mismo — la auto-importación falla).
  - Expone `readonly property bool optimisticPlaying` y señal `playbackChanged(bool)`.
  - `controlPlay()` / `controlPause()`: aplican `command(true|false, now)` antes del HTTP; en error llaman `commandFailed()` y emiten `playbackChanged` con el revert.
  - Polling (`pollTimer.onTriggered` y `startPolling`): llaman `statusUpdate(actual, now)` antes de emitir `statusChanged`; si `changed`, emiten `playbackChanged`.

- `dankSubsonic/DankSubsonicWidget.qml`:
  - Nuevo `Connections` a `SubsonicService.playbackChanged` → actualiza `root.playing`.
  - `onStatusChanged`: **ya no** asigna `root.playing` desde `status.isPlaying` (lo hace el resolutor optimista).
  - Handlers de clic (bar L255-259, popout L366) invocan `controlPlay/Pause` sin cambios (ellos ya aplican optimista).

## Cómo funciona

`PlaybackOptimism` es una máquina de estados sin red con 4 variables internas:
- `_playing` (estado actual mostrado)
- `_lastKnown` (último estado confirmado por el daemon)
- `_pending` (hay orden en vuelo)
- `_deadline` (now + `graceMs`, por defecto 3000 ms)

Métodos públicos:
- `command(desired, now)` → fija `_playing=desired`, `_lastKnown=prev`, `_pending=true`, `_deadline=now+graceMs`.
- `statusUpdate(actual, now)` →
  - Sin pending: adopta `actual`.
  - Con pending y `actual===_playing`: confirma → limpia pending.
  - Con pending y `actual≠_playing`:
    - `now < _deadline`: ignora (obsoleto dentro de gracia).
    - `now ≥ _deadline`: revierte a `actual`, limpia pending.
- `commandFailed()` → revierte a `_lastKnown`, limpia pending.

Todos devuelven `{ state: {playing,lastKnown,pending,deadline}, changed }`.

## Variables/config

- `graceMs` (propiedad de `PlaybackOptimism`, default 3000): ventana de gracia para ignorar sondeos obsoletos. Debe ser > `pollInterval` (2000) + latencia típica.
- `pollInterval` en `SubsonicService` (2000 ms): frecuencia del sondeo `/api/status`.

## Cómo habilitar/desplegar

1. El plugin ya está linkado en `~/.config/dms/plugins/dankSubsonic`.
2. **Reiniciar DMS** (hot-reload desactivado): `dms restart`.
3. El daemon no requiere cambios ni reinicio (ya corre la release instalada).

## Verificación manual

Con daemon+mpv vivos:
1. Pulsar play/pausa en el bar → el icono cambia **al instante** (sin esperar ~2 s).
2. Parar el daemon (`systemctl --user stop dank-subsonic-daemon`) y pulsar play/pausa → el icono cambia y **revierte** al cabo de ~3 s (grace expiry) + se muestra error toast.
3. `curl -s http://127.0.0.1:47821/api/status` tras confirmación → `isPlaying` coherente con el icono.

## Tests

Ejecutar:
```bash
cd /home/lorenzo/sandbox/desk/dankSubsonic
QML_IMPORT_PATH=. /usr/lib/qt6/bin/qmltestrunner -input tests/tst_PlaybackOptimism.qml
```
6 tests (init/cleanup + 6 escenarios) → todos PASS.

## Decisiones y follow-ups

- **No singleton**: `PlaybackOptimism` es un `QtObject` instanciable (no `pragma Singleton`) para permitir tests con `graceMs` distinto y aislamiento por test.
- **graceMs = 3000**: elegido > `pollInterval` (2000) para absorber un ciclo de polling + latencia. Ajustable si se reduce el polling.
- **Solo play/pausa**: next/prev/seek/volume siguen sin optimismo (no tienen estado binario inmediato).
- **Revisión `@react-reviewer` pendiente** antes de archivar.
- **E2E visual pendiente** (requiere `dms restart` manual).

## Notas de implementación — resolución del módulo QML

DMS/Quickshell **no** resuelve `import PlaybackOptimism 1.0` cuando el tipo vive en un subdirectorio del plugin. Estructura que funciona:

- `dankSubsonic/PlaybackOptimism/PlaybackOptimism.qml` + `dankSubsonic/PlaybackOptimism/qmldir` (módulo `PlaybackOptimism`, usado por los **tests** con `QML_IMPORT_PATH=.`).
- `dankSubsonic/qmldir` (módulo `dankSubsonic`) declara además: `PlaybackOptimism 1.0 PlaybackOptimism/PlaybackOptimism.qml`.
- `SubsonicService.qml` pertenece al módulo `dankSubsonic`, así que usa `PlaybackOptimism { }` **sin import** (los tipos del mismo `qmldir` son visibles).
- **NUNCA** poner `import dankSubsonic 1.0` dentro de `SubsonicService.qml`: es auto-importación y falla con `module "dankSubsonic" is not installed`.

### Regresión evitada (lección)

Al cablear el cambio se reescribió `SubsonicService.qml` completo y se perdieron por el camino tres funciones (`browse`, `playTracks`, `moveInQueue`) y se renombró `coverUrl`→`getCoverUrl`. El arreglo fue quirúrgico: restaurar los nombres/funciones esperadas por `LibraryModel.qml`/`QueueModel.qml`/`CoverArtCache.qml`. **Lección:** editar QML con cambios quirúrgicos, no con reescrituras completas.

## Referencias

- Plan: `plans/PLAN-013.md` (archivado tras cierre).
- Spec delta: `openspec/changes/frontend-optimistic-playpause/specs/frontend-bar/spec.md`.
- Change archivado: `openspec/changes/archive/2026-12-10-frontend-optimistic-playpause/` (tras `openspec archive`).
