# widget-bar-visualizer

## Qué es

Refina el widget del bar del plugin DankSubsonic para acercarlo al **widget multimedia nativo** de DankMaterialShell:

- Añade un **visualizador de audio** (barras animadas) junto a la carátula mientras reproduce.
- Reduce los **iconos de control** al tamaño del nativo (glifo 12 px, botón 20×20) con color de contenido de la barra.
- Reduce el **texto** de dos líneas (título/artista) al tamaño del nativo vía `Theme.barTextSize(...)`.

## Ficheros implicados

- `dankSubsonic/DankSubsonicWidget.qml` — bloque `horizontalBarPill` y nuevo import `qs.Modules.DBar.Widgets`.
- OpenSpec: `openspec/changes/widget-bar-visualizer/` (delta `frontend-bar`).

## Cómo funciona

### Visualizador de audio

Se usa el componente nativo `AudioVisualization` (de `qs.Modules.DBar.Widgets`), colocado justo tras la carátula:

```qml
AudioVisualization {
    visible: root.hasMedia && CavaService.cavaAvailable && SettingsData.audioVisualizerEnabled
    enabled: root.surfaceLive
    width: Theme.iconSizeMedium
    height: Theme.iconSizeMedium
    anchors.verticalCenter: parent.verticalCenter
}
```

- Es un `Item` **auto-gestionado**: anima (ShaderEffect) cuando `isPlaying` de MPRIS es verdadero y lee las barras de **cava** (`CavaService.values`).
- El daemon del plugin registra MPRIS como `org.mpris.MediaPlayer2.danksubsonic` y es el **único player MPRIS** del sistema, así que `MprisController.activePlayer` = el daemon y el visualizador sigue su estado de reproducción. Por eso **no** se gatea con el estado del servicio (`root.playing`): hacerlo sería una segunda fuente de verdad (ver "Decisiones").
- cava no corre en reposo: arranca **bajo demanda** porque `AudioVisualization` incluye internamente `Ref { service: CavaService }`, que incrementa `refCount` mientras el componente está `live` (reproduciendo).
- Si `cava` no está disponible o `audioVisualizerEnabled` está desactivado, el visualizador se oculta y el bar mantiene carátula + controles + texto. En un `Row` de QML, un hijo con `visible: false` no ocupa espacio.

### Controles e iconos

Los 3 `DIconButton` (anterior / play-pausa / siguiente) usan las medidas del nativo:

```qml
DIconButton {
    buttonSize: Theme.iconSizeMedium   // 20
    iconSize: 12
    widthMode: "narrow"                // width = iconSize + 4*2 = 20 (cuadrado)
    iconColor: Theme.widgetIconColor   // color de contenido de la barra
    // iconName, tooltipText, Accessible.name, onClicked...
}
```

`DIconButton` fija internamente `width = iconSize + horizontalInset*2` (ignora `buttonSize` para el ancho); con `widthMode: "narrow"` y `size: "s"`, `horizontalInset = 4` → 20 px de ancho y 20 de alto. `Theme.widgetIconColor` (= `surfaceText`) equivale al `contentColor` del widget nativo.

### Texto

Las dos `StyledText` (título/artista, ambas con `elide: Text.ElideRight`) usan:

```qml
font.pixelSize: Theme.barTextSize(root.barThickness, root.barConfig?.fontScale, root.barConfig?.maximizeWidgetText)
```

La misma fórmula que el widget nativo `Media.qml`. `root` (`PluginComponent`) expone `barThickness` y `barConfig`.

### Sin pista

Se mantiene el comportamiento previo: icono `music_note` + `Subsonic`/`Offline`, sin controles, carátula ni visualizador.

## API / contrato

Sin cambios. Sigue vigente el contrato del feature `widget-bar-controls`: `/api/status` (fuente de `currentTrack.coverArtId`), `/api/cover`, controles vía `/api/control/*`.

## Cómo desplegar

Es un cambio **solo QML** (no requiere recompilar el daemon). El plugin se carga desde el symlink:

```
~/.config/DankMaterialShell/plugins/dankSubsonic -> /home/lorenzo/sandbox/desk/dankSubsonic
```

Tras editar, DMS debe **recargar el plugin** (si no se refresca solo, reinicia el shell).

## Decisiones

- **Fuente de verdad única de "reproduciendo":** el visualizador se gatea con `enabled: root.surfaceLive` (como el nativo) y deja que su `isPlaying` interno (MPRIS) anime. NO se usa `enabled: root.playing`, que sería una segunda fuente de verdad susceptible de desincronizarse respecto a MPRIS.
- **Paridad de tamaños con el nativo** (a petición del usuario): glifo 12, botón 20×20, texto vía `Theme.barTextSize`.
- Se conserva `DIconButton` (accesibilidad `Accessible.name`, tooltip, StateLayer, FocusRing) en vez de replicar los `Rectangle`+`DIcon`+`StateLayer` del nativo.

## Verificación

- `/usr/lib/qt6/bin/qmlformat -w 4 DankSubsonicWidget.qml` → EXIT 0 (los binarios de `/usr/bin` son stubs Qt5 rotos; usar los reales de Qt6).
- `/usr/lib/qt6/bin/qmllint DankSubsonicWidget.qml` → 0 errores de sintaxis (avisos por módulos/tipos DMS no resolubles desde CLI, preexistentes).
- Auditoría `@react-reviewer` (adaptada a QML): PASS.
- Visual (manual): barras animando al reproducir; iconos y texto al tamaño del nativo.

## Follow-ups

- El visualizador refleja el **player MPRIS activo** del sistema. Si en el futuro hubiera otro player MPRIS con foco, las barras seguirían a ese player (mismo comportamiento que el widget nativo).
- Heredados de `widget-bar-controls` (ver `docs/widget-bar-controls.md`): contabilidad de `current_size` en la caché, borrado de disco en `enforce_size_limit`, feedback optimista de play/pausa, Content-Type fijo `image/jpeg`.
