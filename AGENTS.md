# AGENTS.md — Contexto para asistentes/IA

Repo: **dankSubsonic** — plugin de DMS (Dank Material Shell) + daemon Rust para Subsonic/Navidrome.

## Mapa del repositorio

```
plugin/        # QML: plugin de DMS (widget, popout, settings, PlaybackOptimism/, assets/, tests/)
daemon/        # Rust: src/ (config, http, mpris, mpv, queue, subsonic, cache), Cargo.toml
packaging/     # install.sh, PKGBUILD, unidad systemd de usuario
.github/       # workflows (ci.yml, release.yml)
docs/          # documentación por feature
plans/         # planes (PLAN-NNN.md; al cerrar -> -ARCHIVED)
openspec/      # specs SDD (changes/ y specs/)
```

## Comandos

```bash
# Backend
cd daemon
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend QML (usa los binarios Qt6 reales; los de /usr/bin pueden ser stubs)
cd plugin
QML_IMPORT_PATH=. /usr/lib/qt6/bin/qmltestrunner -input tests/tst_PlaybackOptimism.qml
qmllint DankSubsonicWidget.qml
```

Tras editar QML: **`dms restart`** (hot-reload desactivado).

## Metodología

- **SDD + TDD**: primero un *change* de OpenSpec (`openspec new change <name>` → validar `--strict`),
  luego tests que fallan (RED), implementación mínima (GREEN) y limpieza (REFACTOR).
- **Delegación**: no editar código directamente; usar subagentes (`@rust-writer`/`@backend-dev`,
  `@frontend-dev`) y auditar con `@rust-reviewer`/`@react-reviewer`.
- **Git**: Git Flow + gitmoji (ver `GIT_FLOW.md`). Nada de commits directos a `main`/`development`.

## Hechos del dominio (trampas conocidas)

- **Config del daemon**: `~/.config/dank-subsonic/settings.json` (claves **snake_case**).
  Prioridad: `--config` > `DANK_SUBSONIC_CONFIG` > ruta por defecto. Contiene el password **en claro**.
- **API HTTP** en `127.0.0.1:47821` (`/api/status`, `/api/cover`). MPRIS vía `playerctl -l` → `danksubsonic`.
- **mpv**: `loop-file` = `no`/`inf`; `loop-playlist` = `no`/`inf`/`force` (¡choice, no bool!).
  Usar `crate::mpv::events::loop_property_enabled`.
- **`playback-status`**: `is_playing = !paused && !idle && duration > 0`; toda mutación sincroniza MPRIS.
- **zbus 6** auto-emite `PropertiesChanged` en propiedades `#[zbus(property)]`; no emitir a mano en setters de interfaz.
- **Portadas**: Content-Type por *magic bytes* (`image_mime::sniff_image_mime`); caché `cover_<id>_<size>.<ext>`.
- **plugin QML**: el tipo `PlaybackOptimism` se declara en el `qmldir` raíz; **nunca** `import dankSubsonic 1.0` dentro de `SubsonicService.qml`.

## Al cerrar una tarea

Actualizar `HANDOFF.md`; archivar el plan (`plans/PLAN-NNN-ARCHIVED.md`), crear `docs/<feature>.md`
y archivar el change de OpenSpec.
