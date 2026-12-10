# cover-cache-format-extension

## Qué es
La caché de portadas nombraba todos los ficheros `.jpg` con independencia del formato real. Ahora
cada fichero usa la extensión de su formato (`.webp`, `.png`, …) y la búsqueda en caché no depende
de la extensión, manteniendo compatibilidad con los `.jpg` existentes.

## Ficheros implicados
- `daemon/src/image_mime.rs` (nuevo): `sniff_image_mime(bytes) -> &'static str` (movida desde
  `http/mime.rs`) y `pub fn mime_to_extension(mime) -> &'static str`.
- `daemon/src/main.rs`: declara `mod image_mime;`.
- `daemon/src/http/routes.rs`: usa `crate::image_mime::sniff_image_mime`. Se eliminó
  `http/mime.rs` (`pub mod mime;` retirado de `http/mod.rs`).
- `daemon/src/cache/cover_cache.rs`: nombre `key.<ext>`, sondeo de `CANDIDATE_EXTENSIONS`,
  `load_from_disk`/`clear` multi-extensión, dedupe de claves.

## Cómo funciona
- Al descargar, se detecta el MIME por magic bytes y se mapea a extensión (`jpeg→jpg`, `png→png`,
  `webp→webp`, `gif→gif`, `avif→avif`, otro→`bin`); el fichero se escribe como `cover_<id>_<size>.<ext>`.
- La búsqueda (`get_cached`, rama disco; `get_cover`) sondea `CANDIDATE_EXTENSIONS =
  ["jpg","png","webp","gif","avif","bin"]` y usa el primer fichero existente (`jpg` primero →
  compatibilidad con la caché heredada).
- `load_from_disk` agrupa por clave y conserva el de mayor prioridad, borrando hermanos sobrantes;
  `clear` elimina todas las extensiones conocidas.
- Al reescribir una clave con formato nuevo, se elimina el fichero hermano (sin duplicados).
- No cambian la clave lógica (`cover_{id}_{size}`), la política de tamaño/TTL, la API ni el
  `Content-Type` servido (que sigue derivándose por magic bytes).

## Variables / configuración
Ninguna nueva. Sin dependencias nuevas. Directorio de caché:
`~/.cache/dms/dank-subsonic/covers/`.

## Cómo verificar
- Unit: `cargo test cover_cache` (sondeo, dedupe, carga multi-extensión, `clear`).
- E2E: pedir una portada con un `size` no cacheado y comprobar que el fichero nuevo en disco tiene
  la extensión de su formato real (p. ej. `cover_<id>_1024.webp`) y que `curl -sI` da el
  `Content-Type` correcto; los `.jpg` heredados siguen sirviéndose.

## Decisiones
- Módulo compartido `image_mime` para que `cache` no dependa de `http`.
- Sondeo de extensiones (≤6 `exists()`) en lugar de `read_dir` por acceso; `jpg` primero por
  compatibilidad.
- No se renombran retroactivamente los `.jpg` heredados; se sirven correctamente y se sustituyen al
  expirar el TTL o reescribirse.

## Follow-ups
- `load_from_disk` deduplica claves (conserva la de mayor prioridad) para evitar ficheros huérfanos.
- Invariante documentada: `download_cover` solo se invoca cuando la clave no está viva en memoria.