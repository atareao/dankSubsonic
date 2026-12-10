# daemon-followups

## Qué es

Follow-ups de auditoría del daemon `dankSubsonic/daemon` (post `daemon-persist` / `playback-status-consistency`): corrige la semántica de `position` al persistir la cola Subsonic, hace que el restore respete `current`/`position` sin auto-reproducir, hace visible el fallo de persistencia best-effort y elimina valores stale de volumen/shuffle/loop en `/api/status`.

Change OpenSpec: `openspec/changes/archive/2026-12-08-daemon-followups/` (archivado 2026-12-08).
Specs fusionadas:
- `openspec/specs/subsonic-queue-persistence/spec.md`
- `openspec/specs/daemon-status/spec.md`

## Ficheros implicados

- `dankSubsonic/daemon/src/queue/sync.rs` — persistencia/restore de cola, helpers puros (`position_ms_from_seconds`, `resolve_current_index`, `resolve_refresh_index`, `update_plan`, `should_seek_restore`), espera acotada de mpv.
- `dankSubsonic/daemon/src/subsonic/client.rs` — semántica de `position` en `add_to_play_queue`/`save_play_queue` (ms, no índice); `add_to_play_queue` conservada como API (`#[allow(dead_code)]`).
- `dankSubsonic/daemon/src/http/state.rs` — `merge_status` fusiona `volume`/`shuffle`/`loop_mode` desde `MpvState`.

## Cómo funciona

- **Posición en ms (no índice de cola):** OpenSubsonic define `position` como "milisegundos dentro de la pista actual". `QueueSync::save_play_queue` lee `mpv.get_state().position` (segundos) y envía `position_ms_from_seconds` (ms). `SubsonicClient::add_to_play_queue` nunca deriva `position` como índice: `to_play=true` → `Some(0)` ms (inicio de pista nueva); append (`to_play=false`) → `None` (omite, no envía índice).
- **Restore vs refresh (`update_plan`):** `update_plan(QueueUpdateMode, position_ms)` decide el comportamiento (puro, testeable):
  - `Restore` (arranque, `initialize()`): pausa antes de cargar, reconstruye playlist mpv, selecciona el índice resuelto, espera acotada a que mpv conozca la duración (`wait_for_mpv_track`, 1500 ms / poll 50 ms) y hace `seek_to_seconds` best-effort (`warn!` y no aborta si falla), deja pausa al final. Sin auto-play.
  - `Refresh` (`refresh_from_subsonic`): no fuerza pausa, no rebuild de playlist mpv, no seek; preserva el índice actual por id (`resolve_refresh_index`, fallback clamp).
- **Resolución de índice:** `resolve_current_index(entry_ids, current)` resuelve por `queue.current` (fallback 0). `resolve_refresh_index` preserva el track previo por id.
- **Estado fusionado:** `merge_status` copia posición/duración/is_playing (regla única `derive_is_playing`) y además `volume`, `shuffle` y `loop_mode` (`loop_playlist == true` → `"Playlist"`, `false` → `"None"`).
- **Logging:** `save_play_queue_best_effort` registra fallos con `warn!` (visible por defecto) y no propaga el error.

## Variables / config

Ninguna nueva. Usa la config/mpv existente (`MPV_BINARY`, socket `/tmp/mpv-dank-subsonic.sock`, settings del plugin).

## Cómo verificar

```bash
cd /home/lorenzo/sandbox/desk/dankSubsonic/daemon
cargo fmt -- --check
cargo check
cargo test        # 80 passed, 0 failed
```

Validación de la spec: `openspec validate --all` (el change archivado queda en `openspec/changes/archive/2026-12-08-daemon-followups/`).

## Decisiones

- **No auto-play al restaurar:** la cola restaurada queda en PAUSA (decisión de producto).
- **`add_to_play_queue` se conserva** como API (`#[allow(dead_code)]`) con semántica de posición corregida.
- **Refresh conservador:** no reconstruye la playlist mpv para no reiniciar reproducción (ver follow-ups).

## Follow-ups

- Deuda de `cargo clippy -- -D warnings` preexistente (~75 warnings) → change aparte.
- `refresh_from_subsonic` (Refresh) no reconstruye playlist mpv (limita reconciliación hot); una reconciliación completa sin reiniciar reproducción requeriría un diff de playlist más complejo.
- Tests de wiring async real (espera/seek/pausa sobre mpv vivo) requieren un proceso mpv real; la lógica de decisión está cubierta por helpers puros.
- Decisión operativa pendiente: limpiar la cola guardada en el servidor si no se quiere restaurar.
