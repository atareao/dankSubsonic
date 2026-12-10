# Delta: frontend-bar

## MODIFIED Requirements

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
