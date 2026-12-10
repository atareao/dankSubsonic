# cover-cache-accounting

## Qué es
Arreglo de la caché de portadas del daemon (`CoverCache`): la expulsión por límite de tamaño ahora
borra realmente el fichero de disco, y `current_size` refleja fielmente el contenido de la caché.

## Ficheros implicados
- `dankSubsonic/daemon/src/cache/cover_cache.rs` — `add_to_memory_cache`, `enforce_size_limit`,
  `get_cached`, `load_from_disk`, constructor de test `new_with_limits`.
- Spec: `openspec/specs/cover-cache/spec.md` (+3 requisitos). Change archivado:
  `openspec/changes/archive/2026-12-09-cover-cache-accounting/`.
- Plan: `plans/PLAN-007-ARCHIVED.md`.

## Cómo funciona
- **Contabilidad centralizada:** `add_to_memory_cache` es el único punto que incrementa
  `current_size` (una vez por inserción, con reemplazo de clave correctamente restado) y lo
  decrementa en cada expulsión LRU. `download_cover` y `load_from_disk` ya NO suman por su cuenta.
- **Bajas decrementan:** expiración TTL en `get_cached`, expulsión LRU en `add_to_memory_cache` y
  `enforce_size_limit`, y `clear` (reset a 0).
- **Borrado en disco:** las expulsiones recolectan las rutas reales (`CacheEntry.file_path`) y se
  borran DESPUÉS de soltar los locks (no se hace I/O bajo `RwLock`). Elimina el bug previo que
  reconstruía `….jpg.jpg` y nunca borraba.
- **`load_from_disk`** llama a `enforce_size_limit` al final de la carga inicial.
- Constructor crate-privado `new_with_limits(config, max_size_bytes, ttl_seconds)` (solo `#[cfg(test)]`)
  para tests deterministas; `new` mantiene 200 MB y el TTL previo.

## Variables / configuración
Ninguna nueva. `max_size_bytes` sigue en 200 MB hardcoded; TTL sin cambios.

## Cómo habilitar / desplegar
```
cd dankSubsonic/daemon
cargo build --release
systemctl --user stop dank-subsonic-daemon            # evitar ETXTBSY
install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon
systemctl --user start dank-subsonic-daemon
curl -s -o /tmp/cover.jpg -w '%{http_code} %{content_type}\n' "http://127.0.0.1:47821/api/cover?id=<id>&size=250"
```

## Decisiones
- Contabilidad en `add_to_memory_cache` (no en cada llamador): evita dobles conteos como el que
  causó el bug original.
- Borrado de disco fuera de la sección crítica (paths recolectados y borrados tras soltar locks).
- Constructor de test en vez de añadir campos a `Config` (no contaminar producción).

## Follow-ups
- `get_cached` sirve siempre `image/jpeg` aunque el CDN devuelva WebP (cosmético, preexistente).
- `max_size_bytes` hardcoded en 200 MB (sin entrada en `Config`); valorar configurarlo.
