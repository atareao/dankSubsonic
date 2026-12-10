# Plan — widget-bar-controls (dankSubsonic)

## Objetivo

- Bar widget: controles prev/play-pausa/next + carátula + dos líneas (título con elipsis / autor con elipsis).
- Popup: mostrar la carátula (arreglar causa raíz para que deje de estar en blanco).

## Diagnóstico (hallazgo)

- El popup ya declara la carátula, pero `/api/cover` se cuelga por un deadlock en `CoverCache::download_cover` (retiene el lock de `current_size` y lo vuelve a pedir en `enforce_size_limit`; el `RwLock` de tokio no es reentrante). La caché de portadas queda atascada globalmente.
- Evidencia: `curl -m 5 /api/cover?id=...` = timeout; `/api/status` = 200; la caché solo tiene portadas antiguas.

## Alcance

- Backend: `dankSubsonic/daemon/src/cache/cover_cache.rs`, `dankSubsonic/daemon/src/http/routes.rs`.
- Frontend: `dankSubsonic/DankSubsonicWidget.qml`; posiblemente `dankSubsonic/CoverArtCache.qml`.

## Tareas

Ver `openspec/changes/widget-bar-controls/tasks.md` (RED → GREEN → REFACTOR → VERIFY). Resumen:

1. Backend fix: liberar el lock de `current_size` antes de `enforce_size_limit()`; opcional `get_cached` en el handler.
2. Frontend: `horizontalBarPill` con controles + carátula + dos líneas; popup con carátula.
3. Verificación: `cargo test` + `cargo clippy -D warnings`; build/install/restart; `curl /api/cover` 200; verificación visual.

## Verificación

- `cd dankSubsonic/daemon && cargo test && cargo clippy --all-targets -- -D warnings`.
- `curl -m 10 "http://127.0.0.1:47821/api/cover?id=<id-nueva>&size=192"` → 200 image/jpeg.
- Visual en el shell DMS: bar (controles/portada/dos líneas) y popup (carátula).

## Referencias

- `openspec/changes/widget-bar-controls/` (proposal.md, tasks.md, specs/cover-cache, specs/frontend-bar).
- `HANDOFF.md`, AGENTS.md (SDD+TDD).
- Nota: el directorio NO es repo git → no aplica gitflow/PR ni issue de GitHub.
