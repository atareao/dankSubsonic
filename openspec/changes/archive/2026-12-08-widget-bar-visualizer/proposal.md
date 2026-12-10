# Propuesta: Visualizador de audio + tamaños nativos en el bar (widget-bar-visualizer)

## Why

El bar del plugin difiere del widget multimedia nativo de DMS:
- El nativo muestra un **visualizador de audio** (barras animadas, `AudioVisualization` vía cava) mientras reproduce; el plugin no.
- Los iconos de control y el texto del plugin son **más grandes** que en el nativo.

## What Changes

- Añadir `AudioVisualization` (`import qs.Modules.DBar.Widgets`) **junto a la carátula**, visible cuando hay pista y animado mientras reproduce (barras a cero en pausa).
- Reducir los controles al tamaño del nativo (glifo ~12 px, control ~20 px) y el texto a `Theme.barTextSize(...)`.

## Impact

- `dankSubsonic/DankSubsonicWidget.qml` (bloque `horizontalBarPill`), nuevo import `qs.Modules.DBar.Widgets`.
- Sin cambios en el daemon ni en el contrato HTTP/MPRIS.

## No-goals

- No se toca la cola, la biblioteca ni los endpoints. No se cambia la lógica de reproducción.
