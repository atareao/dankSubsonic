# Tasks

## 1. RED — Tests que fallan

- [x] 1.1 Añadir constructor de test con límites pequeños (p. ej. `CoverCache::new_with_limits(config, max_size_bytes, ttl_seconds)`, crate-privado/`#[cfg(test)]`). Verificación: `cargo test cover_cache` compila.
- [x] 1.2 Test `enforce_size_limit_removes_disk_file`: cachear una entrada con fichero real en disco y forzar expulsión (límite mínimo); tras `enforce_size_limit` el fichero DEBE haber desaparecido del disco. Verificación: FALLA (RED) con el bug actual (`….jpg.jpg`).
- [x] 1.3 Test `disk_hit_counts_size_once`: entrada solo en disco → `get_cached` → `stats().size_bytes` incluye su tamaño una vez (no 0, no doble). Verificación: FALLA (RED).
- [x] 1.4 Test `ttl_expiry_decrements_size`: entrada en memoria con TTL forzado a 0/vencido → re-`get_cached` → `current_size` decrementa por su `size_bytes`. Verificación: FALLA (RED).
- [x] 1.5 Test `clear_resets_size`: tras cachear, `clear()` → `stats().size_bytes == 0` y memoria vacía. Verificación: FALLA (RED) si la contabilidad previa está desviada; en su defecto, cubre regresión.
- [x] 1.6 Test `oversize_entry_terminates`: entrada mayor que el límite → `enforce_size_limit` termina sin bucle infinito ni pánico. Verificación: FALLA/garantiza terminación.

## 2. GREEN — Implementación mínima

- [x] 2.1 `add_to_memory_cache`: incrementar `current_size` por `entry.size_bytes` al insertar y decrementar por cada expulsión LRU. Verificación: tests 1.3–1.4 en VERDE.
- [x] 2.2 Eliminar los incrementos externos de `download_cover` y `load_from_disk` (ahora centralizados). Verificación: tests 1.3–1.4 siguen VERDE sin doble conteo.
- [x] 2.3 `get_cached`: al expirar en memoria, decrementar `current_size` antes/junto al `pop`. Verificación: test 1.4 VERDE.
- [x] 2.4 `enforce_size_limit`: borrar usando `evicted.file_path` (clonado) en `fs::remove_file`, sin reconstrucción `.jpg`. Verificación: test 1.2 VERDE.
- [x] 2.5 `load_from_disk`: no volver a sumar (lo hace `add_to_memory_cache`); `clear` mantiene reset a 0. Verificación: tests VERDE.

## 3. REFACTOR / CALIDAD

- [x] 3.1 `cargo clippy --all-targets -- -D warnings` limpio y `cargo fmt -- --check` limpio. Verificación: ambos terminan OK.
- [x] 3.2 Revisar `#[allow(dead_code)]` de `stats`/`clear` si dejan de estar muertos. Verificación: clippy limpio.

## 4. Verificación e2e y despliegue

- [x] 4.1 `cargo test` completo en VERDE (sin regresiones; 89+ previos). Verificación: 0 fallos.
- [x] 4.2 `cargo build --release`; reinstalar binario con el servicio detenido y reiniciar. Verificación: servicio `active`; `/api/status` OK; `GET /api/cover` sirve portada.
- [x] 4.3 Auditoría `@rust-reviewer` del diff. Verificación: PASS o hallazgos aplicados.

## 5. Cierre

- [x] 5.1 `openspec archive cover-cache-accounting --yes`.
- [x] 5.2 Crear `docs/cover-cache-accounting.md`; actualizar `plans/` y `HANDOFF.md`.
