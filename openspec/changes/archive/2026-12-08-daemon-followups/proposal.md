## Why

Auditoría del daemon Subsonic detectó follow-ups pequeños pero reales: un fallo de persistencia de cola se oculta a nivel `debug`, la semántica de `position` en `savePlayQueue` no coincide con OpenSubsonic (se envía índice de cola en vez de milisegundos dentro de la pista), el restore ignora `current`/`position` y siempre reinicia en el índice 0 sin seek, y `merge_status` no fusiona volumen/shuffle/loop (stale en `/api/status`).

## What Changes

- **subsonic-queue-persistence**:
  - Subir a `warn!` el log de fallo best-effort en `QueueSync::save_play_queue_best_effort` (persistencia fallida visible).
  - Corregir la semántica de `position` enviada a `savePlayQueue`: MUST ser la posición de reproducción en milisegundos dentro de la pista actual (OpenSubsonic: "position in milliseconds within the currently playing song"), no el índice de la cola. Aplicar en `QueueSync::save_play_queue` y en `SubsonicClient::add_to_play_queue`.
  - En restore (`update_from_subsonic_locked`): resolver el índice actual por `queue.current` (id de pista; fallback 0 si ausente/no encontrado); restaurar la posición en ms (`queue.position`) haciendo seek; mantener el estado en PAUSA (no auto-play al arrancar). Decisión de producto: no auto-play al restaurar.
- **daemon-status**:
  - `merge_status` MUST fusionar también `volume`, `shuffle` y `loop_mode` desde `MpvState` (`volume`, `shuffle`, `loop_playlist`), evitando valores stale en `/api/status`. Mapeo de `loop_mode`: `loop_playlist == true` => `"Playlist"`, `false` => `"None"` (consistente con el uso actual del código).

## Impact

- Código afectado (fase GREEN): `dankSubsonic/daemon/src/queue/sync.rs`, `dankSubsonic/daemon/src/subsonic/client.rs`, `dankSubsonic/daemon/src/http/state.rs` (y sus tests).
- Contratos: semántica del parámetro `position` de savePlayQueue (ms, no índice); restore usa `current`/`position` de la respuesta; `merge_status` cubre volumen/shuffle/loop.
- Riesgo bajo/medio: cambio de semántica de persistencia (compatible con servidor OpenSubsonic; mejora interoperabilidad). Restore añade seek + selección de índice.
- No-goals: NO se aborda la deuda de `cargo clippy -- -D warnings` preexistente (~75 warnings) — se tratará en un change aparte. No se cambia el modelo de auto-play (sigue en pausa). No se toca frontend QML.