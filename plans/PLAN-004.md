# Plan — widget-bar-visualizer (dankSubsonic)

## Objetivo

Acercar el widget del bar al widget multimedia nativo de DMS:
- **Visualizador de audio** (barras animadas, cava) junto a la carátula mientras reproduce.
- **Iconos** de control más pequeños (glifo 12 px, botón 20×20) con color de contenido de la barra.
- **Texto** de dos líneas más pequeño, vía `Theme.barTextSize(...)`.

## Alcance

- Frontend únicamente: `dankSubsonic/DankSubsonicWidget.qml` (bloque `horizontalBarPill`) + import `qs.Modules.DBar.Widgets`.
- Sin cambios en el daemon ni en el contrato HTTP/MPRIS.

## Tareas

Ver `openspec/changes/archive/2026-12-08-widget-bar-visualizer/tasks.md`. Resumen:

1. Importar `qs.Modules.DBar.Widgets` y añadir `AudioVisualization` junto a la carátula (`visible: hasMedia && cavaAvailable && audioVisualizerEnabled`, `enabled: surfaceLive`).
2. Reducir los 3 `DIconButton`: `buttonSize: Theme.iconSizeMedium`, `iconSize: 12`, `widthMode: "narrow"` (20×20), `iconColor: Theme.widgetIconColor`.
3. Texto a `Theme.barTextSize(root.barThickness, root.barConfig?.fontScale, root.barConfig?.maximizeWidgetText)`.

## Verificación

- `qmlformat`/`qmllint` (Qt6 reales `/usr/lib/qt6/bin/`) sin errores de sintaxis.
- Auditoría `@react-reviewer`: 2 MAYOR (doble puerta de "playing"; footprint de botones) → resueltos (`enabled: surfaceLive`, `widthMode:"narrow"` + `iconColor` contextual) → PASS.
- Visual: barras animando al reproducir; iconos y texto a tamaño nativo; en pausa, barras a cero.

## Referencias

- `openspec/specs/frontend-bar/spec.md` (spec fusionada).
- `docs/widget-bar-visualizer.md`.
- `HANDOFF.md`. Nota: el directorio NO es repo git → sin gitflow/PR.
