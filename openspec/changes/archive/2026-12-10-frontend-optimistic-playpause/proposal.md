# Propuesta: Feedback optimista de play/pausa en el bar (frontend-optimistic-playpause)

## Why

El icono de play/pausa del bar solo refleja el cambio cuando llega el siguiente sondeo de estado (`SubsonicService.pollInterval = 2000` ms). Tras pulsar, el usuario ve un retardo de hasta ~2 s antes de que el icono cambie: una regresión de UX perceptible en una acción frecuente.

## What Changes

- Nueva unidad pura `PlaybackOptimism.qml` (QtObject) que resuelve el estado optimista sin red.
- `SubsonicService.qml`: aplica el estado optimista en `controlPlay()`/`controlPause()` antes del HTTP, revierte en error, y filtra sondeos obsoletos/confirmados mediante `statusUpdate()`.
- `DankSubsonicWidget.qml`: `root.playing` deriva de `SubsonicService.optimisticPlaying`.
- Tests QtQuickTest del resolutor puro.

## Impact

- Frontend: `PlaybackOptimism.qml` (nuevo), `SubsonicService.qml`, `DankSubsonicWidget.qml`, tests QML.
- Contratos: sin cambios de API; daemon intacto.
- Riesgo: bajo-medio (solo estado de UI; la reversión garantiza coherencia).

## No-goals

- No cambia backend ni MPRIS. No añade optimismo a next/prev/seek/volume.
