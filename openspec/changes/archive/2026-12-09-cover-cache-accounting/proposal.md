# Proposal

## Why

La caché de portadas (`daemon/src/cache/cover_cache.rs`) tiene dos defectos que la vuelven inútil
como límite de recursos: (1) `enforce_size_limit` intenta borrar el fichero de disco con una ruta
mal construida (`format!("{}.jpg", file_name())` → `…​.jpg.jpg`), así que `remove_file` siempre falla
y **el disco crece sin límite** pese a `max_size_bytes` (200 MB); (2) `current_size` está
desincronizado: solo se incrementa en `download_cover` y `load_from_disk`, nunca en el hit de disco,
y no se decrementa al expirar/expulsar en memoria. El contador deja de ser fiable y `stats()` miente.

## What Changes

- Corregir el borrado de disco en la expulsión LRU para que use la ruta real del `CacheEntry`
  (`evicted.file_path`), no una reconstruida con `.jpg` duplicado.
- Hacer coherente la contabilidad de `current_size`: incrementar en **toda** inserción en la caché
  de memoria (incluido el hit de disco) y decrementar en **toda** baja (expiración TTL, expulsión
  LRU, `clear`, borrado en disco).
- Garantizar que el total en disco no supera `max_size_bytes` cuando la política aplica.
- Sin cambios en la API pública ni en el contrato HTTP `GET /api/cover`.

## Capabilities

### New Capabilities
(none)

### Modified Capabilities
- `cover-cache`: se añaden requisitos sobre contabilidad de tamaño y borrado efectivo en disco
  durante la expulsión; se mantienen los requisitos existentes de no-bloqueo.

## Impact

- Código: `dankSubsonic/daemon/src/cache/cover_cache.rs` (`enforce_size_limit`,
  `add_to_memory_cache`, `get_cached`, `load_from_disk`, `clear`, `stats`).
- Sin dependencias nuevas, sin migración de datos, sin cambios en QML/HTTP.
