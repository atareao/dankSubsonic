# Delta: cover-cache

## ADDED Requirements

### Requirement: La caché de portadas no debe bloquearse

El sistema DEBE (MUST) servir la portada de cualquier `id` en un tiempo acotado, aunque no esté en caché, sin que la caché quede en deadlock.

#### Scenario: Portada no cacheada responde en tiempo acotado

- **Given** una portada cuyo `id` no está ni en la caché de memoria ni en disco
- **When** el cliente solicita `GET /api/cover?id=<id>&size=<n>`
- **Then** la respuesta llega dentro del timeout del cliente (p. ej. < 30 s), con la imagen (HTTP 200) o un error controlado (HTTP 404), nunca un cuelgue indefinido

#### Scenario: Portada cacheada se sirve sin descargar

- **Given** una portada ya presente en disco
- **When** el cliente solicita `GET /api/cover?id=<id>&size=<n>`
- **Then** se sirve desde disco y no se intenta ninguna descarga de red

#### Scenario: El deadlock no contamina peticiones posteriores

- **Given** que ya se han servido varias portadas (cacheadas y no cacheadas)
- **When** el cliente solicita una portada nueva
- **Then** la petición también se completa (no hay bloqueo global de la caché)

### Requirement: `download_cover` no retiene el lock de `current_size` al aplicar la política de tamaño

Al actualizar el tamaño de la caché, `CoverCache` DEBE (MUST) liberar el lock de `current_size` antes de invocar `enforce_size_limit` (o no volver a adquirirlo), de modo que no se produzca autobloqueo.

#### Scenario: Descarga seguida de enforce

- **Given** una descarga de portada que incrementa `current_size`
- **When** se aplica `enforce_size_limit`
- **Then** la función retorna sin bloquearse
