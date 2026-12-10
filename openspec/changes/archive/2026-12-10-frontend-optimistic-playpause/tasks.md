# Checklist TDD — frontend-optimistic-playpause

## RED
- [x] Escribir `tests/tst_PlaybackOptimism.qml` (QtQuickTest) con los escenarios del resolutor: command optimista, confirmación, estado obsoleto dentro de gracia, expiración/revierte, commandFailed revierte. Ejecutar `qmltestrunner` y confirmar fallo (módulo aún inexistente).

## GREEN
- [x] Implementar `PlaybackOptimism.qml` (QtObject puro) hasta tests verdes.
- [x] Wiring `SubsonicService.qml`: instancia del resolutor, `optimisticPlaying`, señal `playbackChanged(bool)`, controlPlay/Pause optimista + revert en error, statusUpdate al recibir estado.
- [x] Wiring `DankSubsonicWidget.qml`: `root.playing` desde `SubsonicService.optimisticPlaying` (bar + popout).

## REFACTOR
- [x] `/usr/lib/qt6/bin/qmllint` sin errores en QML tocados.
- [x] `/usr/lib/qt6/bin/qmlformat` aplicado.

## VERIFY
- [x] `qmltestrunner` verde en todos los escenarios.
- [ ] E2E real (daemon+mpv, `dms restart`): icono cambia al instante; reversión con daemon parado; `/api/status` coherente.
- [ ] Auditoría `@react-reviewer`.

## Cierre
- [ ] `openspec archive frontend-optimistic-playpause --yes`.
- [ ] `docs/frontend-optimistic-playpause.md`.
- [ ] `HANDOFF.md`; plan archivado (`plans/PLAN-013-ARCHIVED.md`).
