# Spec Delta

## ADDED Requirements

### Requirement: El tamaño contabilizado refleja el contenido real de la caché

`CoverCache` DEBE (MUST) mantener `current_size` igual a la suma de los `size_bytes` de las entradas
presentes en la caché de memoria: incrementarlo en toda inserción y decrementarlo en toda baja.

- La inserción en la caché de memoria DEBE incrementar `current_size` exactamente una vez por
  entrada, en cualquier camino (descarga nueva, hit de disco, carga inicial desde disco).
- La baja de una entrada DEBE decrementar `current_size` por su `size_bytes`: expiración TTL en
  `get_cached`, expulsión LRU (`add_to_memory_cache`/`enforce_size_limit`) y `clear`.
- `stats()` DEBE reportar el `current_size` contabilizado sin desviarse del contenido real.

#### Scenario: Hit de disco contabiliza el tamaño una sola vez

- **Given** una portada presente en disco pero no en memoria
- **When** se resuelve `get_cached` desde disco
- **Then** `stats().size_bytes` incluye el tamaño de esa entrada exactamente una vez

#### Scenario: La expiración TTL decrementa el tamaño

- **Given** una entrada en memoria cuyo TTL ha expirado
- **When** se vuelve a solicitar su `cover_id`
- **Then** la entrada se descarta y `current_size` disminuye en su `size_bytes`

#### Scenario: `clear` resetea el tamaño

- **Given** una caché con entradas y `current_size > 0`
- **When** se invoca `clear()`
- **Then** `current_size` queda en `0` y no hay entradas en memoria

### Requirement: La expulsión LRU borra el fichero del disco correcto

Al expulsar una entrada por límite de tamaño, `CoverCache` DEBE (MUST) borrar del disco el fichero
correspondiente a esa entrada usando su ruta real (`CacheEntry.file_path`), de modo que el borrado
tenga efecto.

- DEBE eliminarse la reconstrucción de ruta basada en `file_name()` + `".jpg"` (genera `…​.jpg.jpg`).
- Si el borrado falla, la entrada DEBE descartarse igualmente de la caché de memoria y la deuda de
  tamaño NO DEBE arrastrarse.

#### Scenario: Expulsión LRU elimina el fichero de disco

- **Given** una entrada cacheada con su fichero en disco
- **When** `enforce_size_limit` la expulsa por exceder `max_size_bytes`
- **Then** el fichero de esa entrada deja de existir en disco

### Requirement: La caché de disco no crece por encima del límite

Cuando el total contabilizado supera `max_size_bytes` tras una descarga, el sistema DEBE (MUST)
reducir la caché —memoria y disco— hasta quedar por debajo (o igual) del límite, siempre que haya
entradas expulsables.

#### Scenario: Tras exceder el límite la caché se poda

- **Given** una caché cerca del límite `max_size_bytes`
- **When** una descarga nueva hace que el total supere el límite
- **Then** se expulsan entradas LRU (memoria y disco) hasta que `current_size <= max_size_bytes`

#### Scenario: Sin entradas expulsables no hay bucle infinito

- **Given** que la única entrada pesa más que `max_size_bytes` y `enforce_size_limit` la examina
- **When** no quedan más entradas que expulsar
- **Then** la función termina sin bucle infinito ni pánico
