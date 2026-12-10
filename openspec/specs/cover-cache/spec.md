# cover-cache Specification

## Purpose
TBD - created by archiving change widget-bar-controls. Update Purpose after archive.

## Requirements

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

### Requirement: El `Content-Type` de la portada refleja el formato real de la imagen

El endpoint `GET /api/cover` DEBE (MUST) servir la portada con una cabecera `Content-Type` que
corresponda al formato real de los bytes devueltos, en lugar de asumir siempre `image/jpeg`. La
detección DEBE basarse en los magic bytes (firma) de la imagen, de modo que sea correcta tanto para
portadas recién descargadas del CDN como para portadas servidas desde la caché de disco.

- Formatos reconocidos como mínimo: JPEG (`image/jpeg`), PNG (`image/png`), WebP (`image/webp`),
  GIF (`image/gif`) y AVIF (`image/avif`).
- Si la firma no coincide con ningún formato conocido, DEBE servirse `application/octet-stream`
  (NUNCA `image/jpeg` por defecto).
- La detección NO DEBE depender de la extensión del fichero en caché (todos se nombran `key.jpg`).
- La cabecera `Cache-Control: public, max-age=86400` DEBE mantenerse.
- No cambian la ruta, los parámetros (`id`, `size`) ni los códigos de estado (200/400/404).

#### Scenario: El CDN devuelve WebP

- **Given** que el CDN devuelve bytes de imagen WebP para una portada no cacheada
- **When** el cliente solicita `GET /api/cover?id=<id>&size=<n>`
- **Then** la respuesta tiene `Content-Type: image/webp`

#### Scenario: El CDN devuelve JPEG

- **Given** que el CDN devuelve bytes de imagen JPEG
- **When** el cliente solicita `GET /api/cover?id=<id>&size=<n>`
- **Then** la respuesta tiene `Content-Type: image/jpeg`

#### Scenario: Portada servida desde la caché de disco

- **Given** una portada ya presente en la caché de disco cuyos bytes corresponden a PNG
- **When** el cliente la solicita y se sirve sin descargar
- **Then** la respuesta tiene `Content-Type: image/png`

#### Scenario: Formato no reconocido

- **Given** que los bytes servidos no coinciden con ninguna firma de imagen conocida
- **When** el cliente solicita la portada
- **Then** la respuesta tiene `Content-Type: application/octet-stream` (y NUNCA `image/jpeg`)

#### Scenario: Detección de firma por formato (función pura)

- **Given** buffers con las firmas de JPEG, PNG, WebP, GIF y AVIF, y un buffer arbitrario
- **When** se invoca `sniff_image_mime`
- **Then** devuelve respectivamente `image/jpeg`, `image/png`, `image/webp`, `image/gif`,
  `image/avif` y `application/octet-stream`

### Requirement: El nombre del fichero en caché refleja el formato real de la portada

Al almacenar una portada descargada, `CoverCache` DEBE (MUST) nombrar el fichero con una extensión
acorde al formato real de los bytes (detectado por magic bytes), no con `.jpg` fijo. La extensión se
obtiene de la función pura de mapeo MIME→extensión.

- JPEG → `.jpg`, PNG → `.png`, WebP → `.webp`, GIF → `.gif`, AVIF → `.avif`.
- Cualquier formato no reconocido → `.bin`.
- La clave lógica de caché (`cover_{id}_{size}`) NO cambia; solo varía la extensión del fichero.

#### Scenario: Descarga WebP se guarda como .webp

- **Given** que el CDN devuelve bytes WebP para una portada no cacheada
- **When** se resuelve `get_cover`
- **Then** el fichero creado en el directorio de caché termina en `.webp` (y no en `.jpg`)

#### Scenario: Descarga JPEG se guarda como .jpg

- **Given** que el CDN devuelve bytes JPEG
- **When** se resuelve `get_cover`
- **Then** el fichero creado termina en `.jpg`

#### Scenario: Formato no reconocido se guarda como .bin

- **Given** bytes que no coinciden con ninguna firma de imagen conocida
- **When** se resuelve `get_cover`
- **Then** el fichero creado termina en `.bin`

### Requirement: La resolución en caché no depende de la extensión del fichero

`get_cached` DEBE (MUST) localizar una portada en disco y en memoria con independencia de la
extensión del fichero, para no romper la compatibilidad con entradas `.jpg` ya existentes ni con
formatos futuros conocidos.

- La búsqueda DEBE sondear un conjunto acotado de extensiones conocidas y usar el primer fichero
  existente.
- Un fichero heredado con extensión `.jpg` DEBE seguir encontrándose y sirviéndose.
- `load_from_disk` DEBE cargar entradas con cualquier extensión conocida, derivando la clave del
  nombre sin extensión.
- `clear` DEBE eliminar los ficheros con cualquiera de las extensiones conocidas.

#### Scenario: Se encuentra una portada cacheada como .webp

- **Given** una portada en disco cuyo fichero es `cover_<id>_<size>.webp`
- **When** se resuelve `get_cached(id, size)`
- **Then** devuelve la ruta del fichero `.webp` existente sin descargar

#### Scenario: Compatibilidad con entradas .jpg heredadas

- **Given** una portada en disco cuyo fichero es `cover_<id>_<size>.jpg` (formato heredado)
- **When** se resuelve `get_cached(id, size)`
- **Then** devuelve la ruta del fichero `.jpg` existente sin descargar

#### Scenario: Carga inicial reconoce varias extensiones

- **Given** un directorio de caché con ficheros `.jpg`, `.webp` y `.png`
- **When** se ejecuta la carga inicial desde disco
- **Then** las tres entradas quedan en la caché de memoria con sus claves correctas

#### Scenario: `clear` borra todas las extensiones conocidas

- **Given** un directorio de caché con ficheros `.jpg`, `.webp` y `.bin`
- **When** se invoca `clear()`
- **Then** el directorio queda sin ficheros de esas extensiones y la memoria vacía

### Requirement: No se acumulan ficheros duplicados para una misma clave

`CoverCache` DEBE (MUST) garantizar que una clave lógica (`cover_{id}_{size}`) tenga un único fichero
en disco, eliminando ficheros hermanos con otra extensión. Esto aplica tanto al escribir una portada
con un formato nuevo como al cargar desde disco al arrancar.

- Al escribir `key.<newext>` y existir `key.<otherext>`, DEBE eliminarse el hermano.
- Al cargar desde disco, si aparecen dos ficheros con la misma clave y distinta extensión, DEBE
  conservarse una sola entrada en memoria y eliminarse el fichero hermano de disco.

#### Scenario: Reescritura cambia de formato y no duplica

- **Given** una portada cacheada como `cover_<id>_<size>.jpg`
- **When** se escribe de nuevo la misma clave con formato WebP
- **Then** solo queda `cover_<id>_<size>.webp` (el `.jpg` hermano desaparece)

#### Scenario: Arranque con dos extensiones para la misma clave

- **Given** un directorio de caché que contiene `cover_<id>_<size>.jpg` y `cover_<id>_<size>.webp` para la misma clave
- **When** se ejecuta la carga inicial desde disco
- **Then** queda una única entrada en la caché de memoria para esa clave y en disco queda un único fichero (el hermano sobrante se elimina)
