# PLAN-011 — Extensión de fichero en caché según formato (cover-cache-format-extension)

- **Issue GitHub:** n/a (el directorio NO es repo git; gitflow/PR no aplican).
- **Change OpenSpec:** `openspec/changes/cover-cache-format-extension/`.
- **Fecha:** 2026-12-09.

## Objetivo

Que la caché de portadas nombre cada fichero con la extensión de su formato real (`.webp`, `.png`,
etc.) en lugar de `.jpg` fijo, manteniendo la resolución en caché independiente de la extensión y la
compatibilidad con entradas `.jpg` existentes.

## Alcance

- Mover `sniff_image_mime` a `src/image_mime.rs` (compartido) + añadir `mime_to_extension`.
- `cover_cache.rs`: nombre `key.<ext>`, sondeo de extensiones conocidas en `get_cached`/`get_cover`,
  `load_from_disk`/`clear` multi-extensión, sin duplicados de clave.
- `http/routes.rs` usa `crate::image_mime::sniff_image_mime`; se elimina `http/mime.rs`.

## Fuera de alcance

- Renombrar retroactivamente ficheros `.jpg` heredados; capturar la cabecera del CDN; cambios de
  API, de la clave lógica, o de la política de tamaño/TTL.

## Tareas (TDD)

1. RED: tests de `mime_to_extension`, escritura por extensión, sondeo multi-extensión,
   compatibilidad `.jpg`, carga inicial multi-extensión, `clear` multi-extensión, sin duplicados.
2. GREEN: módulo compartido + `mime_to_extension`; sondeo; escritura por extensión; load/clear.
3. REFACTOR: clippy `-D warnings`, `cargo fmt --check`.
4. E2E: `cargo test`, `build --release`, reinstalar con servicio detenido, comprobar extensión en
   disco y `curl -sI`; auditoría `@rust-reviewer`.
5. Cierre: `openspec archive`; `docs/cover-cache-format-extension.md`; `HANDOFF.md`; archivar plan.

## Criterios de aceptación

- Ficheros en caché con extensión acorde al formato real (`.webp` para WebP, `.bin` para desconocido).
- `get_cached` encuentra `.webp` nuevos y `.jpg` heredados; `load_from_disk`/`clear` multi-extensión.
- Sin ficheros duplicados por clave; `cargo test` verde; clippy `-D warnings` y fmt limpios.

## Riesgos

- Sondeo de extensiones (≤6 `exists()`) por acceso → aceptable; se prioriza `jpg` para la caché
  heredada (ver `design.md` D4).