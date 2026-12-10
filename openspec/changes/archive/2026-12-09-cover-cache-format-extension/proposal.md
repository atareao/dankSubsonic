# Proposal

## Why

La caché de portadas nombra **todos** los ficheros con extensión `.jpg`
(`daemon/src/cache/cover_cache.rs:135,176,294,304,354`), aunque el CDN de Subsonic/Navidrome puede
devolver WebP u otro formato. Tras el change `cover-content-type`, el `Content-Type` servido ya es
correcto (se deriva de los bytes por magic bytes), pero el nombre en disco sigue siendo engañoso:
un fichero WebP guardado como `…​.jpg`. Esto confunde la inspección manual del directorio de caché y
dificulta herramientas externas que infieran el formato por la extensión (aunque el daemon no lo
haga). El objetivo es que el nombre del fichero en caché sea coherente con el formato real, sin
romper la compatibilidad con las entradas `.jpg` ya existentes ni cambiar el contrato HTTP.

## What Changes

- Mover `sniff_image_mime` desde `daemon/src/http/mime.rs` a un módulo compartido
  `daemon/src/image_mime.rs` (la caché no debe depender de `http`), y añadir
  `pub fn mime_to_extension(mime: &str) -> &'static str` (jpg/png/webp/gif/avif/bin).
- La caché escribe el fichero como `key.<ext>` según el formato real de los bytes descargados
  (extensión derivada de `sniff_image_mime` + `mime_to_extension`), en lugar de `key.jpg` fijo.
- La **búsqueda** en caché (`get_cached`) resuelve el fichero independientemente de su extensión:
  sondea una lista de extensiones conocidas. Esto mantiene compatibilidad total con entradas `.jpg`
  antiguas y con cualquier extensión conocida.
- `load_from_disk` y `clear` reconocen **todas** las extensiones conocidas (no solo `.jpg`), y la
  clave de memoria se obtiene del nombre sin extensión.
- Al escribir un formato nuevo, se eliminan hermanos de la misma clave con extensión distinta
  (evita duplicados durante la transición).
- `daemon/src/http/routes.rs` pasa a usar `crate::image_mime::sniff_image_mime`; se elimina
  `daemon/src/http/mime.rs` y su `pub mod mime;`.

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `cover-cache`: requisito nuevo sobre el nombre de fichero en disco acorde al formato real, y sobre
  que la resolución en caché no dependa de la extensión (compatibilidad con `.jpg` existentes).

---