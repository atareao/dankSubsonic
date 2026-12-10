# Plan — PLAN-002: Pipeline de reproducción (dankSubsonic daemon)

## Objetivo
Hacer que "seleccionar y reproducir" funcione end-to-end: el daemon Rust lanza mpv, `/api/play` reproduce, la cola local (QueueSync) es la fuente de verdad y se sincroniza best-effort con Navidrome.

## Alcance
- Backend Rust en `dankSubsonic/daemon`.
- Spawn de mpv desde el daemon + conexión IPC.
- Canal de eventos de mpv real (antes devolvía un canal muerto).
- Cableado de `/api/play` y `/api/queue/add|remove|reorder` → QueueSync → mpv.
- Fallback `savePlayQueue` (Navidrome 0.58 devuelve 404 en `addToPlayQueue`).
- Metadatos de canción vía `getSong`.
- Fix `search3`/`nowPlaying` (rename en el enum untagged).
- Endurecimiento post-auditoría (coherencia de índice, MPRIS µs, sin unwrap, mpv idempotente).

## Tareas (TDD Red→Green→Refactor)
- [x] rename `searchResult3`/`nowPlaying` en el enum untagged.
- [x] `getSong` deserializa y devuelve `Child`; usado para metadatos.
- [x] `add_to_play_queue` usa `savePlayQueue` (fallback), no `addToPlayQueue`.
- [x] spawn de mpv + espera de socket + connect idempotente (`tokio::process`).
- [x] canal de eventos real (`events()` entrega los eventos del event_loop).
- [x] `/api/play` carga y reproduce vía QueueSync→mpv; el status refleja la reproducción.
- [x] `/api/queue/add|remove|reorder` usan QueueSync.
- [x] romper el bucle de eventos (StartFile/EndFile) + `is_playing` en idle.
- [x] `next`/`prev` deterministas (`playlist-play-index`) + fix off-by-one `playlist-pos-1`.
- [x] `move_track` sincroniza mpv + índice; `remove_tracks` sin TOCTOU (op_lock).
- [x] posición MPRIS en µs; sin `unwrap()` en URLs; sin peticiones duplicadas.
- [x] REFACTOR: `cargo fmt`, `cargo check`, `cargo test` verdes (45 tests).
- [x] VERIFY E2E: reproducción real, cola, next/prev, seek, volumen, reorder, remove.

## Riesgos / follow-ups
- mpv ausente: el daemon degrada con warning (no rompe).
- Doble fuente de verdad: la local manda; el servidor best-effort.
- Follow-ups menores de la auditoría (ver HANDOFF.md): regla única de `is_playing`, log de persistencia, `merge_status` incompleto, deuda clippy, auto-play al arrancar.

## Referencias
- HANDOFF.md, plans/PLAN-001 (daemon-persist), openspec/changes/daemon-persist/.
