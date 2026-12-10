# Propuesta: Controles en el bar + carátula del popup (widget-bar-controls)

## Why

1. El widget del bar (`horizontalBarPill` en `dankSubsonic/DankSubsonicWidget.qml`) solo muestra un icono y un título. No ofrece controles de reproducción, ni autor, ni carátula.
2. El popup ya declara una carátula en la cabecera (`CoverArtCache`, `coverId: currentTrack.coverArtId`), pero **no se ve**. Causa raíz verificada: `GET /api/cover` se cuelga.
   - El handler `cover` (`dankSubsonic/daemon/src/http/routes.rs`) hace una primera llamada `get_cover(id, size, "")` (solo caché) y, si falla, una segunda con la URL real.
   - `CoverCache::download_cover` (`dankSubsonic/daemon/src/cache/cover_cache.rs`) toma `self.current_size.write()` (~línea 189) y, **sin soltarlo**, llama a `self.enforce_size_limit()`, que vuelve a pedir `self.current_size.write()` (~línea 221). El `RwLock` de tokio no es reentrante → **deadlock**.
   - La primera descarga de una portada no cacheada atasca la caché: al retener `memory_cache` + `current_size`, toda petición posterior de portada (incluso ya cacheada) queda encolada.
   - Evidencia: `curl -m 5 "http://127.0.0.1:47821/api/cover?id=...&size=300"` → timeout; `/api/status` responde 200; en `~/.cache/dms/dank-subsonic/covers/` solo hay portadas antiguas.

## What Changes

- **Backend (fix):** romper el deadlock soltando el guard de `current_size` antes de llamar a `enforce_size_limit()`. Opcional: extraer un método `get_cached` para que el handler no intente descargar con URL vacía.
- **Frontend (QML):**
  - `horizontalBarPill`: añadir controles prev/play-pausa/next, miniatura de carátula y **dos líneas apiladas** (título con elipsis / autor con elipsis) cuando hay pista; sin pista, mostrar el estado (`Subsonic`/`Offline`) sin controles.
  - Popup: confirmar la carátula en la cabecera (queda operativa con el fix backend).

## Impact

- **Backend:** `dankSubsonic/daemon/src/cache/cover_cache.rs`, `dankSubsonic/daemon/src/http/routes.rs`.
- **Frontend:** `dankSubsonic/DankSubsonicWidget.qml`; posiblemente `dankSubsonic/CoverArtCache.qml`.
- **Contratos:** `/api/cover` sin cambios de esquema; se garantiza respuesta acotada.
- **Riesgo:** bajo (fix backend puntual y UI QML aislada).

## No-goals

- No se reescribe la UI de biblioteca/cola; no cambian los endpoints; no se añade persistencia.
