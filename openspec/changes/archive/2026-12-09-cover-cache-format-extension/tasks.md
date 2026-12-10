# Tasks

## 1. RED — Tests que fallan

- [x] 1.1 Tests de `mime_to_extension`: `image/jpeg`→`jpg`, `image/png`→`png`, `image/webp`→`webp`, `image/gif`→`gif`, `image/avif`→`avif`, y desconocido→`bin`. Verificación: FALLA (RED) si no existe.
- [x] 1.2 Test `download_webp_writes_webp_extension`: servidor mock que devuelve bytes WebP → `get_cover` → el fichero creado termina en `.webp`. Verificación: FALLA (RED) con `.jpg` fijo.
- [x] 1.3 Test `get_cached_finds_file_by_any_known_extension`: sembrar en disco `cover_<id>_<size>.webp` → `get_cached` lo encuentra. Verificación: FALLA (RED).
- [x] 1.4 Test `get_cached_still_finds_legacy_jpg`: sembrar `.jpg` → `get_cached` lo encuentra (compatibilidad). Verificación: pasa hoy; debe seguir en VERDE.
- [x] 1.5 Test `load_from_disk_loads_multiple_extensions`: directorio con `.jpg`, `.webp`, `.png` → la carga inicial deja las 3 entradas en memoria con sus claves (`file_stem`). Verificación: FALLA (RED) si solo reconoce `.jpg`.
- [x] 1.6 Test `clear_removes_all_known_extensions`: `.jpg`, `.webp`, `.bin` → tras `clear()` no quedan. Verificación: FALLA (RED).
- [x] 1.7 Test `rewrite_format_removes_sibling`: `.jpg` existente + reescritura en WebP → solo queda `.webp`. Verificación: FALLA (RED).
- [x] 1.8 Test `load_from_disk_dedupes_same_key`: crear en disco `cover_<id>_<size>.jpg` y `cover_<id>_<size>.webp` → la carga inicial deja una sola entrada en memoria y un solo fichero en disco (el de mayor prioridad: jpg). Verificación: FALLA (RED) con código actual.

## 2. GREEN — Implementación mínima

- [x] 2.1 Crear `daemon/src/image_mime.rs` moviendo `sniff_image_mime` (con sus tests) desde `http/mime.rs`; añadir `mime_to_extension` y tests. Declarar `mod image_mime;` en `src/main.rs`. Verificación: tests 1.1 + existentes de sniff VERDE.
- [x] 2.2 `http/routes.rs`: usar `crate::image_mime::sniff_image_mime`. Eliminar `daemon/src/http/mime.rs` y `pub mod mime;`. Verificación: `cargo test` compila; sin regresiones.
- [x] 2.3 `cover_cache.rs`: constante `CANDIDATE_EXTENSIONS = ["jpg","png","webp","gif","avif","bin"]`; `get_cached` (rama disco) y `get_cover` resuelven por sondeo. Verificación: tests 1.3–1.4 VERDE.
- [x] 2.4 `download_cover` escribe `key.<ext>` con la extensión derivada del formato de los bytes; devuelve/expone la extensión a `get_cover`. Verificación: test 1.2 VERDE.
- [x] 2.5 `load_from_disk` reconoce todas las extensiones conocidas y deriva la clave con `Path::file_stem`; `clear` borra todas. Verificación: tests 1.5–1.6 VERDE.
- [x] 2.6 Al escribir, eliminar hermana de la misma clave con otra extensión. Verificación: test 1.7 VERDE.
- [x] 2.7 `load_from_disk` deduplica claves con varias extensiones: al cargar, si ya existe una entrada para esa clave, elimina el fichero de menor prioridad (según `CANDIDATE_EXTENSIONS`). Verificación: test 1.8 VERDE.
- [x] 2.8 `download_cover`: añadir comentario documentando la invariante de que solo se invoca cuando la clave NO está viva en memoria (garantizada por `get_cover` → `get_cached` falla primero). No cambia la lógica; solo documentación.

## 3. REFACTOR / CALIDAD

- [x] 3.1 `cargo clippy --all-targets -- -D warnings` limpio y `cargo fmt -- --check` limpio. Verificación: ambos OK.
- [x] 3.2 Sin dependencias nuevas; `sniff_image_mime`/`mime_to_extension` puras. Verificación: clippy limpio.

## 4. Verificación e2e y despliegue

- [x] 4.1 `cargo test` completo en VERDE (sin regresiones; 148 previos). Verificación: 0 fallos.
- [x] 4.2 `cargo build --release`; reinstalar binario con el servicio DETENIDO (evitar ETXTBSY) y reiniciar. Verificación: servicio `active`; tras pedir una portada, el directorio de caché muestra el fichero con la extensión del formato real; `curl -sI` sigue dando el `Content-Type` correcto.
- [x] 4.3 Auditoría `@rust-reviewer` del diff. Verificación: PASS o hallazgos aplicados.

## 5. Cierre

- [x] 5.1 `openspec validate cover-cache-format-extension` y `openspec archive cover-cache-format-extension --yes`.
- [x] 5.2 Crear `docs/cover-cache-format-extension.md`; actualizar `HANDOFF.md` y renombrar el plan a `plans/PLAN-011-ARCHIVED.md`.