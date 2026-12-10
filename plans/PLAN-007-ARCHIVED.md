# PLAN-007 (ARCHIVED) — Contabilidad y poda de la caché de portadas (cover_cache)

- Issue: n/a — el directorio no es repo git (gitflow/PR no aplican).
- OpenSpec change: `cover-cache-accounting` (capability `cover-cache`).
- Doc (al cerrar): `docs/cover-cache-accounting.md`.

## Objetivo
Arreglar dos defectos de `dankSubsonic/daemon/src/cache/cover_cache.rs`:
1. `enforce_size_limit` no borra en disco (ruta `….jpg.jpg`) → disco sin límite.
2. `current_size` desincronizado (no incrementa en hit de disco; no decrementa al expirar/expulsar).

## Tareas
- [x] RED: tests de expulsión en disco, contabilidad en hit de disco, expiración TTL, `clear`, entrada sobredimensionada; constructor de test con límites pequeños.
- [x] GREEN: centralizar contabilidad en `add_to_memory_cache`; quitar incrementos externos; decrementar en bajas; borrar por `evicted.file_path`.
- [x] REFACTOR: clippy `-D warnings` + fmt limpios.
- [x] e2e: `cargo test` completo; build release; reinstalar daemon; `/api/cover` OK.
- [x] AUDIT: `@rust-reviewer`.
- [x] Docs + archivo del change + HANDOFF.

## Referencias
- Follow-ups origen: `docs/widget-bar-controls.md` (sección Follow-ups), HANDOFF.md.
- Spec existente: `openspec/specs/cover-cache/spec.md`.
