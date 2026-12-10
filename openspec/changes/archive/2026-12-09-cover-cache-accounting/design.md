# Design

## Context

Ver `proposal.md - Why`. Estado actual de `CoverCache` (`src/cache/cover_cache.rs`):

- `add_to_memory_cache` NO incrementa `current_size`; solo lo decrementa al expulsar durante la
  comprobación de límite. Los incrementos viven fuera: `download_cover` (`+= bytes.len()`) y
  `load_from_disk` (`+= metadata.len()` tras llamar a `add_to_memory_cache`).
- El hit de disco (`get_cached` → `add_to_memory_cache`) no incrementa nada → subcontaje.
- La expiración TTL en `get_cached` hace `cache.pop(&key)` sin decrementar.
- `enforce_size_limit` reconstruye la ruta como `format!("{}.jpg", evicted.file_path.file_name()…)`
  → `…​.jpg.jpg`; `remove_file` falla siempre.
- `new(config)` fija `max_size_bytes = 200 MB` hardcoded; los tests no pueden forzar un límite pequeño.

## Goals / Non-Goals

**Goals:**
- `current_size` coherente con el contenido real; borrado en disco efectivo en la expulsión; disco
  acotado por `max_size_bytes`.
- Tests deterministas con límites pequeños.

**Non-Goals:**
- No se cambia la API pública, el contrato HTTP ni el formato de nombres de fichero (`key.jpg`).
- No se añaden métricas nuevas ni persistencia.

## Decisions

- **D1 — Centralizar la contabilidad en `add_to_memory_cache`.** Es el único punto de inserción en
  la caché de memoria; incrementa `current_size` por `entry.size_bytes` y decrementa por cada
  entrada expulsada. Se ELIMINAN los incrementos externos de `download_cover` y `load_from_disk`
  (evita doble conteo). Alternativa descartada: parchear cada llamador (frágil, ya causó el bug).
- **D2 — Decrementar en toda baja.** `get_cached` (expiración TTL), `enforce_size_limit` y
  `add_to_memory_cache` (expulsión LRU) decrementan por `size_bytes`; `clear` ya resetea a 0.
- **D3 — Expulsión en disco por ruta real.** Usar `evicted.file_path` (clonado antes de soltar el
  `CacheEntry`) en `fs::remove_file`, eliminando la reconstrucción `.jpg` duplicada.
- **D4 — Constructor de test con límites.** Añadir un constructor auxiliar (crate-privado,
  `#[cfg(test)]`) que fije `max_size_bytes`/`ttl_seconds` pequeños para tests de expulsión y TTL.
  Alternativa descartada: añadir campos a `Config` (toca configuración de producción por algo de test).

## Risks / Trade-offs

- [Cambiar la contabilidad altera `stats()`] → es intencional (hoy miente); los tests nuevos fijan
  el valor esperado.
- [Borrar en disco mientras otra tarea lee] → `remove_file` es best-effort (`let _ =`), igual que
  hoy; mantener el patrón.
- [Lock ordering] → `add_to_memory_cache`/`enforce_size_limit` mantienen el orden
  `memory_cache` → `current_size` ya existente; no se introducen nuevos cruces.
- [Tests usan `fs::metadata().created()`] → algunos FS no soportan `created()`; los tests TTL
  existentes ya lidian con ello; usar `set`/comprobaciones tolerantes.

## Migration Plan

TDD RED→GREEN→REFACTOR en `cover_cache.rs`. Sin migración de datos. Despliegue = rebuild/reinstala
el binario del daemon (servicio detenido para evitar ETXTBSY).

## Open Questions

- Ninguna bloqueante. El nombre/visibilidad final del constructor de test se decide en implementación.
