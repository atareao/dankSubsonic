# Delta: frontend-bar

## ADDED Requirements

### Requirement: Controles de reproducción en el bar

El widget del bar DEBE (MUST) mostrar botones de anterior, play/pausa y siguiente cuando el daemon está conectado y hay una pista actual, y cada botón DEBE invocar el control correspondiente (`controlPrev()`, `controlPlay()`/`controlPause()`, `controlNext()`).

#### Scenario: Pausar mientras suena

- **Given** el daemon conectado y una pista reproduciéndose
- **When** el usuario pulsa el botón de pausa
- **Then** se llama `controlPause()` y el icono pasa a play

#### Scenario: Reanudar en pausa

- **Given** el daemon conectado y la reproducción en pausa
- **When** el usuario pulsa el botón de play
- **Then** se llama `controlPlay()` y el icono pasa a pausa

#### Scenario: Siguiente y anterior

- **When** el usuario pulsa el botón de siguiente o el de anterior
- **Then** se llama `controlNext()` o `controlPrev()` respectivamente

### Requirement: Metadatos de la pista en el bar (dos líneas)

Cuando hay pista, el bar DEBE (MUST) mostrar la carátula y dos líneas apiladas: el título en la superior y el autor en la inferior, AMBOS con elipsis a la derecha (`elide: Text.ElideRight`). Cuando no hay pista, DEBE mostrar el estado (`Subsonic`/`Offline`) sin controles ni carátula.

#### Scenario: Con pista en curso

- **Given** una pista actual con título y autor
- **Then** el bar muestra la carátula, el título (con elipsis) y el autor (con elipsis) apilados

#### Scenario: Sin pista

- **Given** que no hay pista actual
- **Then** el bar no muestra controles ni carátula y muestra el texto `Subsonic` o `Offline`

### Requirement: Carátula en el popup

El popup DEBE (MUST) mostrar la carátula de la pista actual en su cabecera, resolviéndola vía `/api/cover`.

#### Scenario: Pista en curso con carátula

- **Given** una pista actual con `coverArtId` no vacío
- **Then** la cabecera del popup muestra la imagen de la carátula
