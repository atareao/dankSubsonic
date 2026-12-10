# PLAN-013 — Feedback optimista de play/pausa en el bar (frontend-optimistic-playpause)

- **Issue GitHub:** n/a (el directorio NO es repo git; gitflow/PR no aplican).
- **Change OpenSpec:** `openspec/changes/frontend-optimistic-playpause/`.
- **Spec afectada:** `openspec/specs/frontend-bar/spec.md` (requisito "Controles de reproducción en el bar", MODIFIED).
- **Fecha:** 2026-12-09.

## Objetivo

Que el icono de play/pausa del bar refleje el cambio de estado de forma inmediata al pulsar (mismo frame, sin esperar la confirmación del daemon ni el sondeo de 2 s), revirtiendo si la orden falla y sin parpadeos por respuestas de estado obsoletas.

## Contexto verificado

- `SubsonicService.qml`: `pollInterval: 2000` (L36); `pollTimer` (L315-326) hace GET `/api/status` cada 2 s y emite `statusChanged`.
- `controlPlay()`/`controlPause()` (L234-244) solo lanzan POST `/api/control/{play,pause}`; no tocan estado local.
- `DankSubsonicWidget.qml`: `property bool playing` (L20); solo se reasigna en `onStatusChanged` desde `status.isPlaying` (L50). Los handlers de clic (L255-259 bar, L366 popout) no tocan `playing`.
- Resultado: el icono solo cambia al llegar el siguiente poll (hasta ~2 s).

## Alcance

- Nueva unidad pura y testeable `PlaybackOptimism.qml` (QtObject) que resuelve el estado de reproducción optimista (máquina de estados sin red): transiciones `command(desired)`, `statusUpdate(actual, now)`, `commandFailed()`.
- `SubsonicService.qml`: instanciar el resolutor, exponer `optimisticPlaying` + señal `playbackChanged(bool)`, conectar `controlPlay/Pause` (aplican optimista antes del HTTP; en error `commandFailed()`), y aplicar `statusUpdate()` al recibir cada estado antes de emitir `statusChanged`.
- `DankSubsonicWidget.qml`: `root.playing` pasa a reflejar `SubsonicService.optimisticPlaying` (vía señal/`onStatusChanged`), no `status.isPlaying`; los handlers de clic siguen invocando `controlPlay/Pause` (que ahora aplican optimista).
- Tests QtQuickTest (`qmltestrunner`) del resolutor puro.

## Fuera de alcance

- Cambios backend/daemon (endpoints `/api/control/*` ya existen).
- Optimismo para next/prev/seek/volume (siguen igual).
- Persistencia, cola, MPRIS.

## Diseño del resolutor (contrato)

Estado: `{ playing: bool, lastKnown: bool, pending: bool, deadline: double }`. Devuelve `{ state, changed }`.

- `command(desired, now, graceMs)`: `playing=desired`, `pending=true`, `deadline=now+graceMs`; `changed` si `playing` cambió.
- `statusUpdate(actual, now)`: `lastKnown=actual`. Si `!pending` → `playing=actual`. Si `pending` y `actual===playing` → `pending=false` (confirmado). Si `pending` y `now<deadline` → mantener `playing` (ignorar obsoleto). Si `pending` y `now>=deadline` → `pending=false`, `playing=actual` (revertir).
- `commandFailed()`: `pending=false`, `playing=lastKnown`.
- `graceMs` por defecto ≈ 3000 ms (> `pollInterval` 2000 + latencia).

## Tareas (TDD — QtQuickTest + qmllint)

1. RED: `tests/tst_PlaybackOptimism.qml` con `qmltestrunner`: `command` fija optimista; `statusUpdate` con valor obsoleto dentro de gracia se ignora; confirmación limpia `pending`; expiración revierte; `commandFailed` revierte. Ejecutar y confirmar fallo.
2. GREEN: implementar `PlaybackOptimism.qml` hasta pasar los tests.
3. GREEN wiring: implementar cambios en `SubsonicService.qml` y `DankSubsonicWidget.qml`; validar con qmllint + revisión.
4. REFACTOR: `/usr/lib/qt6/bin/qmllint` sin errores; `/usr/lib/qt6/bin/qmlformat` sobre ficheros tocados.
5. E2E real: `dms restart`; con daemon+mpv vivos, pulsar play/pausa y comprobar cambio inmediato del icono; forzar error (daemon parado) y comprobar reversión. `curl /api/status` coherente tras confirmación.
6. Auditoría `@react-reviewer` (QML/JS). Cierre: `openspec archive`; `docs/frontend-optimistic-playpause.md`; `HANDOFF.md`; archivar plan.

## Criterios de aceptación

- Clic play/pausa → icono cambia en el mismo frame, sin esperar poll.
- Error de la orden → revierte con promptitud y se notifica error.
- Poll obsoleto dentro de la ventana de gracia no hace parpadear el icono.
- Confirmación del daemon mantiene el estado sin flicker.
- `qmltestrunner` verde; `qmllint` limpio; e2e coherente.
