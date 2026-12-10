# Design

## Context

Ver `proposal.md - Why`. Estado real observado (mpv 0.42):
- `set_property loop-playlist false` → `get_property` = `false` (bool).
- `set_property loop-playlist true`/`"inf"`/`"force"` → `get_property` = `"inf"`/`"force"` (string).
- Con valores string, `controller.rs::update_state_from_event` (arm `loop-playlist`, `data.as_bool()`)
  no actualiza `MpvState.loop_playlist` y `merge_status` deja `loop_mode = "None"`.
- `handle_mpv_event` (`main.rs`) tampoco tenía brazo para `loop-playlist`/`shuffle`.

## Goals / Non-Goals

**Goals:**
- Que MPRIS y `/api/status` reflejen correctamente shuffle/loop de mpv, interpretando el dominio
  real de `loop-playlist`.

**Non-Goals:**
- No se añade observación de `loop-file` (`LoopStatus = "Track"` fuera de alcance).
- No se cambia `MpvState.loop_playlist: bool` (el modelo "bucle on/off" basta para estado/MPRIS).
- No se toca `player.rs`, la API/HTTP ni QML.

## Decisions

- **D1 — Helper puro compartido** en `src/mpv/events.rs`:
  `pub fn loop_playlist_enabled(data: &serde_json::Value) -> Option<bool>` que mapea
  `Bool(b)` → `Some(b)`, `"no"`/`""` → `Some(false)`, `"inf"`/`"force"`/`"yes"` → `Some(true)`,
  cualquier otro valor → `None`. Compartido por controller y `main.rs`.
- **D2 — Función pura de mapeo MPRIS** en `main.rs`:
  `enum MprisUpdate { Shuffle(bool), LoopStatus(&'static str) }` y
  `fn mpris_update_for_mpv_event(name, data) -> Option<MprisUpdate>`, usando `loop_playlist_enabled`
  para `loop-playlist`. Testeable sin mpv ni bus.
- **D3 — `handle_mpv_event`** aplica el mapeo llamando a `set_shuffle_value`/`set_loop_status_value`.
- **D4 — Fix del controller**: el arm `loop-playlist` usa `loop_playlist_enabled(data)` en lugar de
  `data.as_bool()` → corrige `loop_mode` stale en `/api/status`.
- **D5 — No emitir `volume` por esta vía** (tiene su brazo propio); el mapeo devuelve `None`.

## Risks / Trade-offs

- [Valores futuros de mpv] → helper centralizado; añadir un valor nuevo es un cambio de una línea.
- [Round-trip MPRIS↔mpv] → permitido por MPRIS; mismo patrón ya aceptado para `volume`.
- [Cambiar el modelo a enum] → descartado por alcance; el bool "on/off" cubre estado y MPRIS.

## Migration Plan

TDD en `events.rs` (helper), `main.rs` (mapeo+wiring) y `controller.rs` (arm). Sin migración.
Despliegue = rebuild/reinstala daemon.

## Open Questions

- Ninguna bloqueante.
