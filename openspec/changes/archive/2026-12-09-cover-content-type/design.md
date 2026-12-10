# Design

## Context

`GET /api/cover` se implementa en `daemon/src/http/routes.rs` (handler `cover`, ~líneas 461-515).
Lee los bytes de la portada (`tokio::fs::read`) y construye la respuesta insertando
`Content-Type: image/jpeg` de forma estática en dos ramas:

- Rama cache-hit (`get_cached` devuelve `path`): `routes.rs:471`.
- Rama descarga (`get_cover` devuelve `path`): `routes.rs:499`.

La descarga (`CoverCache::download_cover`, `cover_cache.rs:194-229`) lee `response.bytes()` y
descarta la cabecera `Content-Type` del CDN. Los ficheros en caché se nombran siempre `…​.jpg`
(`cover_cache.rs:135,176,294,354`), de modo que la extensión no identifica el formato. `CacheEntry`
(`cover_cache.rs:29`) no guarda MIME. Framework HTTP: axum/tokio (`Body`, `HeaderMap`,
`HeaderValue`, `Response`, `IntoResponse`).

Nota: `cover_cache.rs:413` es la respuesta de un servidor de test mock, no producción; no se toca
salvo para reflejar el nuevo comportamiento si procede.

## Goals / Non-Goals

**Goals:**
- El `Content-Type` servido corresponde al formato real de los bytes, tanto en descarga fresca como
  en hit de disco.
- Detección robusta sin depender de la extensión ni de persistir metadatos nuevos.

**Non-Goals:**
- No se cambia la API pública ni los parámetros del endpoint.
- No se altera el esquema de caché (`CacheEntry`, nombres `key.jpg`, política de tamaño/TTL).
- No se añaden dependencias nuevas (detección manual por firma; sin crates de sniffing).
- No se persiste el MIME en disco ni se añaden metadatos por fichero.

## Decisions

- **D1 — Detección por magic bytes, no por cabecera del CDN.** El requisito consiste en etiquetar
  correctamente lo que se sirve. Sniffear los bytes cubre el caso clave que la cabecera upstream no
  cubriría: portadas ya en caché de disco (sin descarga) y entradas cacheadas antes del cambio.
  Alternativa descartada: capturar el `Content-Type` del CDN y persistirlo — no ayuda a las
  entradas ya cacheadas y exige metadatos por fichero o renombrar.
- **D2 — Módulo `http/mime.rs` con función pura.** `pub fn sniff_image_mime(bytes: &[u8]) ->
  &'static str`. Pura y sin I/O → testeable sin montar `AppState`. Firmas reconocidas, en este
  orden: JPEG `FF D8 FF` → `image/jpeg`; PNG `89 50 4E 47 0D 0A 1A 0A` → `image/png`; WebP
  `RIFF` en 0..4 y `WEBP` en 8..12 → `image/webp`; GIF `GIF87a`/`GIF89a` → `image/gif`; AVIF
  `ftyp` en 4..8 y `avif`/`avis` en 8..12 → `image/avif`; por defecto `application/octet-stream`.
- **D3 — Aplicar en ambas ramas del handler.** Sustituir los dos `from_static("image/jpeg")` por
  `HeaderValue::from_static(sniff_image_mime(&data))` (el retorno es `&'static str`, así que
  `from_static` es válido y no hay rama de error).
- **D4 — Test del endpoint.** Montar `AppState` completo en un test es caro (MpvController, MPRIS,
  QueueSync, SubsonicClient). El comportamiento del endpoint se cubre con (a) tests unitarios de
  `sniff_image_mime` y (b) un test de integración del handler si el montaje resulta asequible;
  en su defecto, verificación manual e2e documentada (curl -I). Se decide NO refactorizar por
  completo el handler solo para testear; si se extrae un helper trivial para el header, no debe
  alterar el comportamiento.

## Risks / Trade-offs

- [Bytes truncados o no-imagen] → firma por prefijo; si no coincide ninguna conocida, se sirve
  `application/octet-stream`, que es honesto (nunca se miente con `image/jpeg`).
- [Falsos positivos de firma] → las firmas elegidas son específicas (prefijos largos para PNG/WebP/
  GIF/AVIF); el coste es despreciable.
- [Doble mantenimiento de la lista de formatos] → única función en un solo módulo; sin duplicación
  en el handler.
- [Test del endpoint costoso] → acotado a unit tests + prueba manual; documentado en `tasks.md`.

## Contracts

- `daemon/src/http/mime.rs`:
  `pub fn sniff_image_mime(bytes: &[u8]) -> &'static str`
- `daemon/src/http/mod.rs`: declarar `pub mod mime;`
- Handler `cover` (`daemon/src/http/routes.rs`): usa `sniff_image_mime(&data)` para la cabecera
  `Content-Type` en las dos ramas; `Cache-Control` sin cambios.