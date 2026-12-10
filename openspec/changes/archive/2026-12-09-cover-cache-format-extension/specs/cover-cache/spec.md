# Spec Delta

## ADDED Requirements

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