# Handoff — dankSubsonic (sandbox/desk) — 2026-12-10

## Objetivo
Plugin DMS (Dank Material Shell) para Subsonic/Navidrome: frontend QML (bar widget + popout) + daemon Rust (MPRIS, control de mpv por IPC, HTTP API en localhost:47821, cola local). Última sesión: **frontend-optimistic-playpause** (feedback optimista play/pausa en el bar — **COMPLETADO y AUDITADO**).

## Estado
- **Hecho (esta sesión):**
  - Change `frontend-optimistic-playpause` **completado y archivado** (SDD+TDD):
    - RED: `tests/tst_PlaybackOptimism.qml` (6 escenarios) → fallo por módulo inexistente.
    - GREEN: `PlaybackOptimism/PlaybackOptimism.qml` (QtObject puro) + wiring `SubsonicService.qml` + `DankSubsonicWidget.qml` → 8/8 tests verdes (`qmltestrunner`).
    - REFACTOR: `qmllint` limpio (solo warnings de imports Quickshell); `qmlformat` sin cambios.
    - Spec delta validada (`openspec validate --strict`), archivada (`openspec archive`).
  - **Auditoría `@react-reviewer`: PASS sin hallazgos** (3 nits menores, no bloqueantes).
  - **Fix de runtime resuelto:** DMS no resuelve `import PlaybackOptimism 1.0` desde subdirectorio → el tipo se declara en el `qmldir` raíz (`PlaybackOptimism 1.0 PlaybackOptimism/PlaybackOptimism.qml`) y `SubsonicService.qml` lo usa sin import. **NUNCA** `import dankSubsonic 1.0` dentro de `SubsonicService.qml` (auto-import → falla).
  - **Regresión corregida:** al reescribir `SubsonicService.qml` completo se perdieron `browse`, `playTracks`, `moveInQueue` y se renombró `coverUrl`→`getCoverUrl`. Restaurados. Lección: editar QML con cambios **quirúrgicos**, no reescrituras completas.
  - E2E: `dms restart` sin errores de módulo; plugin `dankSubsonic` carga; daemon `active`; `/api/status` OK.
  - Docs: `docs/frontend-optimistic-playpause.md`. Plan: `plans/PLAN-013-ARCHIVED.md`.
- **En curso:** nada.
- Rama actual: n/a — el directorio **NO es repo git**.
- Working tree: n/a (sin versionado).

## Pendiente inmediato
- **E2E visual** (usuario): pulsar play/pausa en el bar → icono cambia al instante. Parar daemon → reversión a ~3s + error. Arrancar daemon de nuevo.
- `docs/frontend-optimistic-playpause.md` **no** está versionado (no hay git).

## Candidatos siguientes (no iniciados)
- Deuda clippy: `#[allow(dead_code)]` a nivel `impl` (`MpvController`/`SubsonicClient`/`MpvCommand`).
- Tests de wiring async real (`evento → MPRIS`, mpv vivo) — endurecer cobertura del handler.

## Punto de partida
```
cd /home/lorenzo/sandbox/desk
# Tests unitarios QML:
cd dankSubsonic && QML_IMPORT_PATH=. /usr/lib/qt6/bin/qmltestrunner -input tests/tst_PlaybackOptimism.qml

# Backend (sin cambios esta sesión):
cd dankSubsonic/daemon && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt -- --check
cargo build --release && systemctl --user stop dank-subsonic-daemon && \
  install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon && \
  systemctl --user start dank-subsonic-daemon
curl -s http://127.0.0.1:47821/api/status

# Portada (Content-Type y extensión según formato real):
#   curl -sI "http://127.0.0.1:47821/api/cover?id=<coverArtId>&size=<n>"
#   ls -la ~/.cache/dms/dank-subsonic/covers/    # ficheros cover_<id>_<size>.<ext>

# E2E mpv por IPC (socket /tmp/mpv-dank-subsonic.sock; helper python en /tmp/opencode/mpvcmd.py):
#   set_property pause false|true
#   playlist-play-index <0-based>     # cambio de pista -> re-deriva is_playing + MPRIS
#   set_property loop-file inf|no ; set_property loop-playlist inf|no|force
#   dbus-monitor --session "type='signal',path='/org/mpris/MediaPlayer2',member='PropertiesChanged'" -> PlaybackStatus/Shuffle/LoopStatus

# QML: /usr/lib/qt6/bin/qmllint ./dankSubsonic/DankSubsonicWidget.qml
# tras editar QML: hot-reload DESACTIVADO → dms restart
```
OpenSpec: `openspec new change <name>` → validar → aprobación → RED/GREEN/REFACTOR → `openspec archive <name> --yes`.

## Metodología / reglas
SDD+TDD. No editar código directamente: delegar en subagentes (`@backend-dev`/`@rust-writer`, `@frontend-dev`); auditar con `@rust-reviewer`/`@react-reviewer`. Tests primero (RED), luego fix mínimo. **No es repo git**: gitflow/PR no aplican. QML con binarios Qt6 reales `/usr/lib/qt6/bin/{qmlformat,qmllint}` (los de `/usr/bin` son stubs rotos).

## Riesgos y notas
- **No es repo git** → sin versionado ni commits.
- **`zbus` auto-emite `PropertiesChanged`** en propiedades `#[zbus(property)]` de lectura/escritura; NO añadir emisión manual en setters de interfaz (duplicaría). Los setters internos (fuera de `#[interface]`) sí emiten manualmente.
- **`loop-file` y `loop-playlist` de mpv son *choice*, no bool**: `loop-file` = `no`/`inf` (`force` NO válido); `loop-playlist` = `no`/`inf`/`force`. Usar siempre `crate::mpv::events::loop_property_enabled(data, allow_force)`; NUNCA `as_bool()`. `LoopStatus` combinado con `derive_loop_status` (precedencia Track > Playlist).
- **`playback-status`:** regla única `derive_is_playing = !paused && !idle && duración>0`; toda mutación de `is_playing` sincroniza MPRIS. El evento `playlist-pos-1` (pos `>=1`) re-deriva vía `MprisUpdate::RecomputePlaybackStatus` + `apply_playback_state`. No mantener el lock de `status` durante el await MPRIS.
- **Portadas — Content-Type:** por magic bytes (`crate::image_mime::sniff_image_mime`); NO fijar `image/jpeg` en `routes.rs`.
- **Portadas — caché:** ficheros `cover_<id>_<size>.<ext>`; búsqueda por sondeo de `CANDIDATE_EXTENSIONS` (jpg primero); `load_from_disk` deduplica por clave. `current_size` == suma de `size_bytes` en memoria; borrado en disco por `CacheEntry.file_path`.
- **`DMS_DISABLE_HOT_RELOAD=1`**: los cambios QML requieren `dms restart`.
- Plugin por **symlink**: `~/.config/dms/plugins/dankSubsonic → /home/lorenzo/sandbox/desk/dankSubsonic`.
- Tests MPRIS crean un jugador `…danksubsonic.test.*` efímero en el bus (ruido esperado en logs).
- Ajeno: change `daemon-persist` en formato no-delta → `openspec validate --all` falla por él.
- Secretos vía crypta (`navidrome_dux`); daemon lee `~/.config/dms/plugins/dankSubsonic/settings.json`; mpv por override `MPV_BINARY`, socket `/tmp/mpv-dank-subsonic.sock`. zbus 6.6, mpv 0.42, PipeWire.
