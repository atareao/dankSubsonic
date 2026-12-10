# Delta: frontend-bar

## ADDED Requirements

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
