# Tasks for cover-content-type

- [x] **Tarea 1: Crear módulo `mime.rs` con `sniff_image_mime`**
  - [x] Crear `daemon/src/http/mime.rs` con la función `pub fn sniff_image_mime(bytes: &[u8]) -> &'static str`
  - [x] Implementar detección por magic bytes: JPEG, PNG, WebP, GIF, AVIF
  - [x] Fallback `application/octet-stream` para casos desconocidos/vacíos/truncados
  - [x] Unit tests en el mismo archivo (`#[cfg(test)]`) cubriendo formatos conocidos + desconocidos

- [x] **Tarea 2: Exponer módulo `mime` en `http/mod.rs`**
  - [x] Añadir `pub mod mime;`

- [x] **Tarea 3: Actualizar handler `cover` en `routes.rs`**
  - [x] Importar `sniff_image_mime` y `HeaderValue::from_static`
  - [x] Rama hit de caché: `Content-Type: HeaderValue::from_static(sniff_image_mime(&data))`
  - [x] Rama descarga fresca: `Content-Type: HeaderValue::from_static(sniff_image_mime(&data))`
  - [x] Verificar que `Cache-Control`, ruta, parámetros y códigos de estado no cambian

- [x] **Tarea 4: Verificación completa**
  - [x] `cargo test` (148/148 pass)
  - [x] `cargo clippy --all-targets -- -D warnings` (limpio)
  - [x] `cargo fmt -- --check` (limpio)
  - [x] Build release e instalación (servicio detenido → install → servicio start → `active`)
  - [x] e2e manual: `curl -sI "http://127.0.0.1:47821/api/cover?id=<coverArtId>&size=600"` → `content-type: image/webp` (CDN sirve WebP, confirmado con `file`), tanto descarga fresca como hit de caché
  - [x] Specs actualizadas: `openspec/specs/cover-cache/spec.md` (nuevo requisito Content-Type)
  - [x] Docs: `docs/cover-content-type.md`
  - [x] Plan archivado: `plans/PLAN-010-ARCHIVED.md`

- [x] **Tarea 5: Archive change**
  - [x] `openspec archive cover-content-type --yes`