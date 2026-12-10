# Checklist TDD
- [x] **RED:** Test puro de `resolve_config_path` (default XDG, override env, prioridad CLI > env).
- [x] **RED:** Test de `legacy_config_path` y de la migración (carga legacy si falta la nueva).
- [x] **RED:** Test de `parse_config_arg` (`--config <path>` y `--config=<path>`).
- [x] **GREEN:** Implementar `resolve_config_path`, `legacy_config_path`, `load_from_dirs`, `load_with`, `load_from_path` y parseo CLI `--config`.
- [x] **REFACTOR:** Limpiar, `cargo fmt` y `cargo clippy -- -D warnings`.
- [x] **VERIFY:** `cargo test` verde (171); arranque del daemon leyendo la config nueva; `/api/status` OK.
- [x] **DOC:** Corregir `settings.example.json`/README (snake_case + ruta nueva); `docs/decouple-daemon-config.md`.
