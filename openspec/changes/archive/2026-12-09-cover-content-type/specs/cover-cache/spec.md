# Spec Delta

## ADDED Requirements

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