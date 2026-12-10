# Checklist TDD — widget-bar-visualizer

## Frontend (QML)

- [x] Añadir `import qs.Modules.DBar.Widgets` en `DankSubsonicWidget.qml`.
- [x] Añadir `AudioVisualization` en `horizontalBarPill`, junto a la carátula: `visible: root.hasMedia`, `enabled: root.playing`, tamaño ~`Theme.iconSizeMedium`.
- [x] Reducir los 3 `DIconButton`: `buttonSize: Theme.iconSizeMedium`, `iconSize: 12`.
- [x] Texto de dos líneas con `font.pixelSize: Theme.barTextSize(root.barThickness, root.barConfig?.fontScale, root.barConfig?.maximizeWidgetText)`.

## VERIFY

- [x] `qmlformat` (Qt6 real `/usr/lib/qt6/bin/qmlformat`) sin errores de parseo.
- [x] `qmllint` sin errores de sintaxis (los avisos por módulos DMS no resolubles son esperados).
- [x] Verificación visual: barras animadas al reproducir; iconos y texto como el widget nativo.

## Cierre

- [x] `docs/widget-bar-controls.md` (actualizar) o `docs/widget-bar-visualizer.md`.
- [x] `openspec archive widget-bar-visualizer`.
