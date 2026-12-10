# frontend-bar Specification

## Purpose
TBD - created by archiving change widget-bar-controls. Update Purpose after archive.

## Requirements

### Requirement: Controles de reproducción en el bar

El widget del bar DEBE (MUST) mostrar botones de anterior, play/pausa y siguiente cuando el daemon está conectado y hay una pista actual, y cada botón DEBE invocar el control correspondiente (`controlPrev()`, `controlPlay()`, `controlPause()`, `controlNext()`).

El icono de play/pausa DEBE (MUST) reflejar el nuevo estado de forma inmediata al pulsar (mismo frame), sin esperar la confirmación del daemon ni el siguiente ciclo de sondeo. Si la orden falla, el icono DEBE (MUST) revertir al estado conocido previo. Mientras una orden esté pendiente, un estado recibido que refleje el valor anterior NO DEBE (MUST NOT) hacer parpadear el icono dentro de la ventana de gracia; solo la confirmación (estado igual al solicitado) o la expiración de la gracia lo resuelven.

#### Scenario: Pausar mientras suena

- **Given** el daemon conectado y una pista reproduciéndose
- **When** el usuario pulsa el botón de pausa
- **Then** se llama `controlPause()` y el icono pasa a play de inmediato (sin esperar el sondeo)

#### Scenario: Reanudar en pausa

- **Given** el daemon conectado y la reproducción en pausa
- **When** el usuario pulsa el botón de play
- **Then** se llama `controlPlay()` y el icono pasa a pausa de inmediato

#### Scenario: Siguiente y anterior

- **When** el usuario pulsa el botón de siguiente o el de anterior
- **Then** se llama `controlNext()` o `controlPrev()` respectivamente

#### Scenario: Reversión ante fallo de la orden

- **Given** una orden de play/pausa pendiente
- **When** la petición HTTP falla (red/HTTP)
- **Then** el icono revierte al estado conocido previo y se emite `errorOccurred`

#### Scenario: Estado obsoleto no provoca parpadeo

- **Given** una orden de pausa pendiente y estado previo reproduciendo
- **When** llega un sondeo que aún reporta `isPlaying=true` dentro de la ventana de gracia
- **Then** el icono permanece en pausa (no parpadea)

#### Scenario: Confirmación del daemon

- **Given** una orden de pausa pendiente
- **When** llega un sondeo que reporta `isPlaying=false`
- **Then** el icono permanece en pausa y se limpia el estado pendiente

#### Scenario: Expiración de la gracia sin confirmación

- **Given** una orden pendiente que el daemon no refleja
- **When** transcurre la ventana de gracia sin confirmación
- **Then** el icono revierte al estado real reportado por el daemon

### Requirement: Metadatos de la pista en el bar (dos líneas)

Cuando hay pista, el bar DEBE (MUST) mostrar la carátula y, a su lado, el visualizador de audio, además de dos líneas apiladas: el título en la superior y el autor en la inferior, AMBOS con elipsis a la derecha (`elide: Text.ElideRight`). Los iconos de control y el texto DEBEN (MUST) alinearse en tamaño con el widget multimedia nativo (glifo ~12 px, control ~20 px, texto vía `Theme.barTextSize(barThickness, fontScale, maximizeText)`). Cuando no hay pista, el bar DEBE (MUST) mostrar el estado (`Subsonic`/`Offline`) sin controles, carátula ni visualizador.

#### Scenario: Con pista en curso

- **Given** una pista actual con título y autor
- **Then** el bar muestra la carátula, el visualizador junto a ella, el título (con elipsis) y el autor (con elipsis) apilados, con los iconos y el texto al tamaño del widget nativo

#### Scenario: Sin pista

- **Given** que no hay pista actual
- **Then** el bar no muestra controles, carátula ni visualizador, y muestra el texto `Subsonic` o `Offline`

### Requirement: Carátula en el popup

El popup DEBE (MUST) mostrar la carátula de la pista actual en su cabecera, resolviéndola vía `/api/cover`.

#### Scenario: Pista en curso con carátula

- **Given** una pista actual con `coverArtId` no vacío
- **Then** la cabecera del popup muestra la imagen de la carátula

### Requirement: Visualizador de audio en el bar

Cuando hay pista, el bar DEBE (MUST) mostrar el visualizador de audio (`AudioVisualization`, alimentado por cava) junto a la carátula, animado mientras `isPlaying` es verdadero. Si cava no está disponible o el visualizador está deshabilitado, el bar DEBE (MUST) omitir el visualizador y mantener carátula + controles + texto.

#### Scenario: Reproduciendo

- **Given** que hay pista y cava está disponible
- **When** la pista se está reproduciendo
- **Then** se ven las barras animadas junto a la carátula

#### Scenario: En pausa

- **Given** que hay pista y la reproducción está en pausa
- **Then** el visualizador no anima (barras a cero)

#### Scenario: cava no disponible

- **Given** que el visualizador de audio no está disponible
- **Then** el bar no muestra el visualizador y mantiene carátula, controles y texto

### Requirement: La carátula del bar usa una dimensión válida

La carátula del bar (`CoverArtCache`) DEBE (MUST) tener anchura y altura finitas y positivas para
ser visible. El tamaño DEBE (MUST) ser el nativo (`Theme.iconSizeMedium`, 20 px), igual que el
visualizador de audio contiguo. NO DEBE (MUST NOT) derivarse de `Theme.barThickness`, que es una
función y produce `NaN`.

#### Scenario: La carátula se dibuja con pista

- **Given** una pista actual (`root.hasMedia` verdadero)
- **Then** la carátula se muestra con anchura y altura iguales a `Theme.iconSizeMedium` (no nulas) junto al visualizador

#### Scenario: Sin pista no hay carátula

- **Given** que no hay pista actual
- **Then** la carátula no se muestra
