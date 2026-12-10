# Delta: frontend-bar

## MODIFIED Requirements

### Requirement: Metadatos de la pista en el bar (dos líneas)

Cuando hay pista, el bar DEBE (MUST) mostrar la carátula y, a su lado, el visualizador de audio, además de dos líneas apiladas: el título en la superior y el autor en la inferior, AMBOS con elipsis a la derecha (`elide: Text.ElideRight`). Los iconos de control y el texto DEBEN (MUST) alinearse en tamaño con el widget multimedia nativo (glifo ~12 px, control ~20 px, texto vía `Theme.barTextSize(barThickness, fontScale, maximizeText)`). Cuando no hay pista, el bar DEBE (MUST) mostrar el estado (`Subsonic`/`Offline`) sin controles, carátula ni visualizador.

#### Scenario: Con pista en curso

- **Given** una pista actual con título y autor
- **Then** el bar muestra la carátula, el visualizador junto a ella, el título (con elipsis) y el autor (con elipsis) apilados, con los iconos y el texto al tamaño del widget nativo

#### Scenario: Sin pista

- **Given** que no hay pista actual
- **Then** el bar no muestra controles, carátula ni visualizador, y muestra el texto `Subsonic` o `Offline`

## ADDED Requirements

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
