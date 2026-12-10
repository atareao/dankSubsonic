# Tasks: daemon-followups

## 1. Logging best-effort (subsonic-queue-persistence)

- [x] 1.1 RED: añadir test que confirme que `save_play_queue_best_effort` no propaga error (comportamiento best-effort) y ajustar el nivel de log a `warn!` (verificable por inspección/código; el test de no-propagación cubre la semántica).
- [x] 1.2 GREEN: cambiar `debug!` a `warn!` en `QueueSync::save_play_queue_best_effort` (`src/queue/sync.rs`) incluyendo el error.
- [x] 1.3 REFACTOR/VERIFY: `cargo test` verde.

## 2. Semántica de `position` (ms) en savePlayQueue (subsonic-queue-persistence)

- [x] 2.1 RED: test en `client.rs` para `add_to_play_queue`/construcción de params: `to_play=true` envía `position=0` (ms), no índice; `to_play=false` no envía índice como posición.
- [x] 2.2 RED: test en `queue/sync` (o unitario de la lógica de cálculo) que la posición persistida se deriva de segundos de mpv → ms (no del índice de cola).
- [x] 2.3 GREEN: en `QueueSync::save_play_queue` leer posición de mpv (`get_state().position`) y pasar `Some((pos_s * 1000.0).max(0.0) as u32)`.
- [x] 2.4 GREEN: en `SubsonicClient::add_to_play_queue` eliminar el cálculo de posición por índice; usar `0` ms cuando `to_play` selecciona nueva pista actual; no enviar índice cuando es append (None o valor ms coherente según firma).
- [x] 2.5 REFACTOR: actualizar docstrings/firmas para dejar explícita la semántica "ms dentro de la pista".
- [x] 2.6 VERIFY: `cargo test` verde.

## 3. Restore de current/position en pausa (subsonic-queue-persistence)

- [x] 3.1 RED: test de restore: `queue.current` apunta a pista no-primera → índice actual resuelto a esa pista y metadatos de esa pista.
- [x] 3.2 RED: test de restore: `queue.position > 0` provoca seek a esa posición (ms) y permanece en pausa. (lógica pura + wiring; seek via `seek_to_seconds`)
- [x] 3.3 RED: test de restore: `current` ausente/no encontrado → fallback índice 0; cola vacía → sin seek, sin panic.
- [x] 3.4 GREEN: en `update_from_subsonic_locked` resolver índice por `queue.current` (fallback 0), setear metadatos del índice resuelto, hacer seek a `queue.position` ms si > 0, mantener pausa (`set_pause(true)`/no auto-play).
- [x] 3.5 REFACTOR: extraer helper puro para resolver índice por `current` id (testeable) si simplifica.
- [x] 3.6 VERIFY: `cargo test` verde; confirmar que no hay auto-play.

## 4. merge_status fusiona volume/shuffle/loop_mode (daemon-status)

- [x] 4.1 RED: tests de `merge_status` que afirman `volume`, `shuffle`, `loop_mode` ("Playlist"/"None") se fusionan desde `MpvState` (incluido caso sin duración/idle).
- [x] 4.2 GREEN: en `merge_status` asignar `merged.volume = mpv.volume`, `merged.shuffle = mpv.shuffle`, `merged.loop_mode` derivado de `mpv.loop_playlist`.
- [x] 4.3 REFACTOR: helper pequeño para mapear `loop_playlist -> loop_mode` si conviene; mantener `derive_is_playing` intacto.
- [x] 4.4 VERIFY: `cargo test` verde.

## 5. Verificación final

- [x] 5.1 `cargo fmt -- --check` limpio en archivos tocados.
- [x] 5.2 `cargo check` pasa.
- [x] 5.3 `cargo clippy -- -D warnings` revisado: no introducir warnings nuevos en líneas tocadas (deuda preexistente documentada, fuera de alcance).
- [x] 5.4 `cargo test` suite completa verde.
- [x] 5.5 `openspec validate daemon-followups --strict` pasa.

## 6. Rework (auditoría @rust-reviewer)

- [x] 6.1 [MAYOR-1] Restore sin blip: `initialize()` hace `set_pause(true)` antes de cargar y refuerzo al final; `sync_to_mpv(..., start_paused=true)` pausa antes/después de `load_file`.
- [x] 6.2 [MAYOR-2] Seek acotado: `wait_for_mpv_track` espera duración conocida (hasta 1500ms, poll 50ms); si timeout hace seek best-effort y loguea `warn!`.
- [x] 6.3 [MENOR-3] `position_ms_from_seconds` rechaza no-finitos/negativos y clampea; tests NaN/-1/+inf/huge.
- [x] 6.4 [MENOR-4] `save_play_queue` toma snapshot (clona queue + current_id) y suelta locks antes de awaits IO.
- [x] 6.5 [MENOR-7] `#[allow(dead_code)]` en `add_to_play_queue` / `add_to_play_queue_position_ms` / `merge_queue` (API conservada).

Notas rework: wiring async real (espera+seek+pausa sobre mpv vivo) no testeable sin mpv real; cubierto por helpers puros (`should_seek_restore`, `position_ms_from_seconds`) y por inspección del orden de pausa. `cargo test` 73 passed, 0 failed.

## 7. Rework (regresión refresh del reviewer)

- [x] 7.1 [MAYOR] Modo explícito `QueueUpdateMode { Restore, Refresh }` con plan puro `update_plan(mode, position_ms)` (`start_paused`, `final_paused`, `seek_position_ms`, `select_current_index`, `sync_mpv_playlist`).
- [x] 7.2 [MAYOR] `initialize()` pasa `Restore` (pausa antes/de después, play_index al índice resuelto, wait+seek best-effort); `refresh_from_subsonic()` pasa `Refresh` (sin forzar pausa, sin rebuild de playlist mpv, sin seek, índice preservado vía `resolve_refresh_index`).
- [x] 7.3 [MEDIO] El seek en restore es best-effort: `seek_to_seconds` en `if let Err` + `warn!`; no propaga el error.
- [x] 7.4 [MINOR] `wait_for_mpv_track` firma `()` (sin retorno no usado).
- [x] 7.5 [MINOR] Snapshot de `save_play_queue`: comentario aclara que la serialización depende de callers que mantienen `op_lock` (la fn no lo adquiere).
- Tests: `test_update_plan_restore_*`, `test_update_plan_refresh_has_no_pause_no_seek`, `test_resolve_refresh_index_preserves_current_track`, `test_resolve_refresh_index_falls_back_when_missing`.