# Design

## Context

Estado actual (mpv 0.42):
- `loop-file`: choice `no`/`inf` (`false`/`"no"` off; `"inf"`/`true` on). `"force"` → error.
- `loop-playlist`: choice `no`/`inf`/`force`.
- `controller.rs::observe_properties` observa `loop-playlist` (id 6) pero **no** `loop-file`.
- `MpvState` tiene `loop_playlist: bool` pero no `loop_file`.
- `merge_status` (http/state.rs) deriva `loop_mode` solo de `loop_playlist`.
- `main.rs::handle_mpv_event` mapea `loop-playlist` → `set_loop_status_value("Playlist"|"None")`.
- `set_loop_status_callback` mapea `"Track"|"Playlist"` → `set_loop(true)` (loop-playlist).
- Flujo de eventos: `controller.rs::event_loop` actualiza `MpvState` y **luego** reenvía el evento
  por mpsc; `main.rs::handle_mpv_event` lo consume. Por tanto, al manejar un evento de bucle el
  `MpvState` ya está actualizado → el handler puede leerlo con `mpv.get_state().await`.

## Goals / Non-Goals

**Goals:**
- Soportar `LoopStatus = "Track"` en ambos sentidos, derivando de `loop-file` + `loop-playlist`.
- Mantener la lógica pura y testeable (sin mpv ni bus).

**Non-Goals:**
- No cambiar el contrato `loop_mode: String` de `/api/status` (ya admite "None"/"Track"/"Playlist").
- No tocar QML ni la API/HTTP expuesta.

## Decisions

- **D1 — Helper genérico** en `mpv/events.rs`: renombrar `loop_playlist_enabled` →
  `loop_property_enabled` (bool o `"inf"`/`"force"`/`"yes"` on; `"no"`/`""` off; resto `None`). Se
  reutiliza para `loop-file` y `loop-playlist` (ambos aceptan el subconjunto relevante).
- **D2 — Estado** `MpvState` gana `loop_file: bool`; `controller.rs` observa `loop-file` (id 9) y su
  arm en `update_state_from_event` usa `loop_property_enabled`.
- **D3 — Derivación pura** `derive_loop_status(loop_file: bool, loop_playlist: bool) -> &'static str`
  en `mpv/events.rs`: `loop_file`→`"Track"`, si no `loop_playlist`→`"Playlist"`, si no `"None"`.
  Usada por MPRIS (forward) y `merge_status`.
- **D4 — Forward MPRIS** en `main.rs`: `enum MprisUpdate { Shuffle(bool), RecomputeLoopStatus }`.
  `mpris_update_for_mpv_event(name, data)`: `"shuffle"`+bool → `Shuffle(b)`; `"loop-file"`/`"loop-playlist"`
  con valor reconocido (`loop_property_enabled` devuelve `Some`) → `RecomputeLoopStatus`; resto `None`.
  En `handle_mpv_event`: `RecomputeLoopStatus` lee `mpv.get_state().await` y llama a
  `set_loop_status_value(derive_loop_status(st.loop_file, st.loop_playlist))`.
- **D5 — Reverse MPRIS**: `set_loop_status_callback` mapea `"None"|"Track"|"Playlist"` a los dos
  `set_loop_file`/`set_loop_playlist` correspondientes. Añadir `MpvCommand::set_loop_file(bool)`.
- **D6 — `merge_status`** usa `derive_loop_status(mpv.loop_file, mpv.loop_playlist)`.

## Risks / Trade-offs

- [Precedencia] Dos toggles mpv → un valor MPRIS → se define `loop_file` > `loop_playlist`
  (`"Track"` gana). Documentado en el proposal.
- [Round-trip] Reverse escribe ambos toggles; forward recomputa idempotente. Sin bucles infinitos de
  señales (valores estables). Mismo patrón aceptado para volume/shuffle.
- [Renombrar helper] Churn mecánico en tests existentes; mejora de claridad.

## Migration Plan

TDD en `events.rs` (helper + `derive_loop_status` + comandos), `controller.rs` (observación/estado/arm),
`main.rs` (mapeo + callback) y `http/state.rs` (`merge_status`). Sin migración. Despliegue = rebuild.

## Open Questions

- Ninguna bloqueante.
