# PLAN-010 — Content-Type correcto para portadas (cover-content-type)

- **Issue GitHub:** n/a (el directorio NO es repo git; gitflow/PR no aplican).
- **Change OpenSpec:** `openspec/changes/cover-content-type/`.
- **Fecha:** 2026-12-09.

## Objetivo

Que `GET /api/cover` sirva la portada con el `Content-Type` real del formato (JPEG/PNG/WebP/GIF/
AVIF) en lugar del `image/jpeg` fijo, detectándolo por magic bytes tanto en descarga fresca como en
hit de caché de disco.

## Alcance

- Nuevo `daemon/src/http/mime.rs` con `sniff_image_mime(bytes: &[u8]) -> &'static str`.
- `daemon/src/http/routes.rs`: handler `cover` usa la función en sus dos ramas.
- Sin cambios de API, de esquema de caché, de nombres de fichero ni de dependencias.

## Fuera de alcance

- Persistir el MIME en disco; capturar la cabecera del CDN; reescribir la política de caché;
  feedback optimista de play/pausa; deuda clippy de `#[allow(dead_code)]`; tests de wiring async.

## Tareas (TDD)

1. RED: stub de `sniff_image_mime` + tests unitarios (formatos conocidos, formato desconocido) +
   test de endpoint (o verificación manual documentada).
2. GREEN: implementar detección por firma; aplicar en ambas ramas de `cover`.
3. REFACTOR: clippy `-D warnings`, `cargo fmt --check`.
4. E2E: `cargo test`, `build --release`, reinstalar con servicio detenido, `curl -sI` del endpoint;
   auditoría `@rust-reviewer`.
5. Cierre: `openspec archive`; `docs/cover-content-type.md`; `HANDOFF.md`; archivar este plan.

## Criterios de aceptación

- `sniff_image_mime` devuelve el MIME correcto para JPEG/PNG/WebP/GIF/AVIF y
  `application/octet-stream` para cualquier otra cosa.
- El endpoint sirve WebP como `image/webp` y nunca miente con `image/jpeg`.
- `cargo test` en verde, clippy `-D warnings` y fmt limpios, daemon reiniciado OK.

## Riesgos

- Tests de endpoint costosos (AppState pesado) → se acotan a unit tests del helper + verificación
  manual e2e (ver `design.md` D4).