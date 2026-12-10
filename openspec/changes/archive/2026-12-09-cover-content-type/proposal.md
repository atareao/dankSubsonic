# Proposal

## Why

El endpoint `GET /api/cover` del daemon sirve la portada con `Content-Type` **fijo `image/jpeg`**
(`src/http/routes.rs:471` y `src/http/routes.rs:499`), sin mirar el formato real de la imagen. El
CDN de Subsonic/Navidrome puede devolver WebP (u otro formato) según el cliente/transcodificación,
de modo que el daemon reenvía bytes WebP declarando `image/jpeg`. Consecuencias: navegadores y el
componente QML pueden fallar al decodificar o degradar la imagen, y cabeceras `Content-Type`
incorrectas rompen cualquier consumidor que valide el MIME. Además, la caché de disco nombra todos
los ficheros como `key.jpg` (`cover_cache.rs:135,176,294,354`), así que la extensión tampoco es una
fuente fiable del formato.

## What Changes

- Añadir una función pura de detección de formato por **magic bytes**: `sniff_image_mime(bytes:
  &[u8]) -> &'static str`, en un módulo nuevo `daemon/src/http/mime.rs`.
- En el handler `cover` (`src/http/routes.rs`), derivar la cabecera `Content-Type` del contenido
  real leído (`sniff_image_mime(&data)`) en **ambos** caminos (hit de caché y tras descarga), en
  lugar de `HeaderValue::from_static("image/jpeg")`.
- Mantener `Cache-Control: public, max-age=86400`, la ruta, los parámetros (`id`, `size`) y los
  códigos de estado (200/404/400) sin cambios.
- No se cambia el esquema de `CacheEntry`, el nombre de los ficheros en disco (`key.jpg`) ni la
  política de tamaño de la caché.

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `cover-cache`: se añade un requisito sobre el `Content-Type` de la portada servida, que DEBE
  reflejar el formato real de los bytes (detección por firma), independientemente del origen (CDN
  recién descargado o caché de disco). Se mantienen los requisitos existentes de no-bloqueo y
  contabilidad de tamaño.