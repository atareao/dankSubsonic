# cover-content-type

## Qué es
Corrección del `Content-Type` de la portada servida por el daemon en `GET /api/cover`. Antes se
enviaba siempre `image/jpeg` de forma fija, aunque el CDN devolviera otro formato (p. ej. WebP). Ahora
el tipo se deriva del formato real de los bytes.

## Ficheros implicados
- `daemon/src/http/mime.rs` (nuevo): `pub fn sniff_image_mime(bytes: &[u8]) -> &'static str`.
- `daemon/src/http/mod.rs`: declara `pub mod mime;`.
- `daemon/src/http/routes.rs`: handler `cover`; ambas ramas (hit de caché y tras descarga) usan
  `HeaderValue::from_static(sniff_image_mime(&data))`.

## Cómo funciona
`sniff_image_mime` inspecciona los magic bytes (firma) y devuelve:
- JPEG (`FF D8 FF`) → `image/jpeg`
- PNG (`89 50 4E 47 0D 0A 1A 0A`) → `image/png`
- WebP (`RIFF` + `WEBP`) → `image/webp`
- GIF (`GIF87a`/`GIF89a`) → `image/gif`
- AVIF (`ftyp` + `avif`/`avis`) → `image/avif`
- cualquier otro caso (vacío, arbitrario, firma truncada) → `application/octet-stream`

La detección se hace sobre los bytes servidos, así que es correcta tanto en descarga fresca como en
portadas ya en caché de disco (todas nombradas `key.jpg`). No se persiste MIME ni se captura la
cabecera del CDN. `Cache-Control: public, max-age=86400`, ruta, parámetros y códigos de estado se
mantienen sin cambios.

## Variables / configuración
Ninguna nueva. Sin dependencias nuevas.

## Cómo verificar
- Unit: `cargo test sniff_image_mime` (formatos conocidos y desconocidos).
- E2E: `curl -sI "http://127.0.0.1:47821/api/cover?id=<coverArtId>&size=600"` → el `content-type`
  coincide con el formato real (p. ej. `image/webp` si el CDN sirve WebP).

## Decisiones
- Detección por **magic bytes** en lugar de capturar/persistir el `Content-Type` del CDN: cubre
  también las entradas ya cacheadas y evita metadatos por fichero.
- Test de endpoint no añadido: montar `AppState` completo (MpvController/MPRIS/QueueSync) es
  desproporcionado; se cubre con unit tests + verificación manual e2e documentada.

## Follow-ups
- Cosmético/menor: la caché de disco sigue usando extensión `.jpg` para todos los formatos (no
  afecta al `Content-Type` servido, que ahora es correcto).
