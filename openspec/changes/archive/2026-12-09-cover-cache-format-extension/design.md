# Design

## Context

Estado actual (`daemon/src/cache/cover_cache.rs`), tras `cover-content-type`:

- `download_cover` (`:194-229`) lee `response.bytes()` y escribe en `file_path` (nombre `.jpg` fijo),
  descartando el formato.
- `get_cover` (`:162-191`) y `get_cached` (`:110-159`) construyen la ruta como
  `cache_dir.join(format!("{}.jpg", key))` (`:135`, `:176`).
- `load_from_disk` (`:289-328`) filtra por extensión `.jpg` (`:294`) y deriva la clave recortando
  `.jpg` (`:302-304`).
- `clear` (`:347-360`) borra solo ficheros con extensión `.jpg` (`:354`).
- `sniff_image_mime(bytes) -> &'static str` vive en `src/http/mime.rs` (declarado `pub mod mime;` en
  `src/http/mod.rs`). El crate es binario (solo `src/main.rs`, con las `mod` declaradas allí).

## Goals / Non-Goals

**Goals:**
- Nombre de fichero en caché coherente con el formato real (`key.<ext>`).
- Resolución en caché independiente de la extensión; compatibilidad con `.jpg` existentes.
- Sin cambio del contrato HTTP (`/api/cover`), del `Content-Type` servido ni del etiquetado MIME.

**Non-Goals:**
- No se captura ni persiste la cabecera `Content-Type` del CDN (se sigue detectando por bytes).
- No se cambia la clave lógica de caché (`cover_{id}_{size}`), ni la política de tamaño/TTL, ni la
  API pública de `CoverCache`, ni el endpoint.
- No se renombran retroactivamente los ficheros `.jpg` ya en disco (se sirven tal cual).

## Decisions

- **D1 — Módulo compartido `src/image_mime.rs`.** `sniff_image_mime` se mueve aquí (junto a sus
  tests) porque ahora lo usan dos capas (`http` y `cache`); `http` no debe ser dependencia de
  `cache`. `http/routes.rs` pasa a `crate::image_mime::sniff_image_mime`; se elimina `http/mime.rs`
  y `pub mod mime;`. Se añade `mod image_mime;` en `src/main.rs`.
- **D2 — `mime_to_extension(mime) -> &'static str`.** Mapa: `image/jpeg`→`"jpg"`, `image/png`→
  `"png"`, `image/webp`→`"webp"`, `image/gif`→`"gif"`, `image/avif`→`"avif"`, cualquier otro→
  `"bin"`. Función pura y testeable.
- **D3 — Nombre `key.<ext>`.** `download_cover` devuelve la extensión elegida (o el `PathBuf`), y
  `get_cover` construye `file_path` con ella. El nombre se decide **después** de leer los bytes.
- **D4 — Resolución por sondeo de extensiones.** `get_cached` (rama disco) y `get_cover` prueban en
  orden una constante `CANDIDATE_EXTENSIONS = ["jpg","png","webp","gif","avif","bin"]` y usan el
  primer fichero existente. Evita escanear el directorio por petición y da compatibilidad con `.jpg`
  antiguos. Alternativa descartada: `read_dir` por petición (coste O(n) por acceso).
- **D5 — `load_from_disk`/`clear` multi-extensión.** Aceptan cualquier extensión de
  `CANDIDATE_EXTENSIONS`; la clave de memoria se deriva con `Path::file_stem()`.
- **D6 — Sin duplicados de clave.** Si al escribir `key.<newext>` ya existe `key.<otherext>`, se
  elimina el hermano antes/junto a la escritura.

## Risks / Trade-offs

- [Entradas `.jpg` heredadas con bytes WebP] → se siguen encontrando (sondeo) y sirviendo bien (el
  `Content-Type` se sniffa al servir); solo el nombre queda desactualizado, que es lo esperado.
- [Colisión de clave con dos extensiones] → mitigado por D6 (se borra el hermano).
- [Sondeo = varios `exists()` por acceso] → máximo 6 comprobaciones baratas; aceptable frente a
  `read_dir`. Se prioriza `jpg` para maximizar hits de la caché heredada.
- [Cambio de módulo de `sniff_image_mime`] → tests existentes se reubican con la función; clippy/fmt
  deben quedar limpios.

## Contracts

- `daemon/src/image_mime.rs`: `pub fn sniff_image_mime(bytes: &[u8]) -> &'static str`,
  `pub fn mime_to_extension(mime: &str) -> &'static str`.
- `daemon/src/main.rs`: `mod image_mime;`.
- `daemon/src/http/routes.rs`: usa `crate::image_mime::sniff_image_mime`. Se elimina
  `daemon/src/http/mime.rs` y `pub mod mime;` de `src/http/mod.rs`.
- `CoverCache` (sin cambio de firma pública):
  - fichero `format!("{}.{}", key, ext)`.
  - `CANDIDATE_EXTENSIONS: &[&str]` constante interna.
  - `get_cached`/`get_cover`: resuelven por sondeo; `load_from_disk`/`clear`: multi-extensión.