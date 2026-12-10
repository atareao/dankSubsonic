# Propuesta: Consistencia de `is_playing` (daemon Subsonic)

## Why

El daemon reporta `is_playing` desde dos fuentes de verdad que no aplican la misma regla, lo que provoca "parpadeos" (transiciones transitorias a estado incorrecto) en clientes (MPRIS/HTTP):

- El handler de eventos mpv (`handle_mpv_event` en `src/main.rs`, evento `"pause"`) calcula `is_playing = !paused && status_guard.duration_ms > 0`, pero **ignora** `idle`.
- `merge_status` (`src/http/state.rs`) calcula `is_playing = !mpv.paused` cuando `mpv.duration > 0.0` (y `false` en caso contrario), pero **ignora** `mpv.idle`.
- Además, `StartFile` fuerza `is_playing = true` incondicionalmente, lo que puede marcar "reproduciendo" antes de conocer duración/estado real (p. ej. un "unpause"/inicio llega antes que la duración).

Resultado: un mismo instante puede observarse como reproduciendo/pausado de forma inconsistente según la ruta (evento vs merge de estado), y pueden aparecer pulsos falsos de "playing".

## What Changes

- Introducir una **única regla de verdad** para derivar reproducción, encapsulada en un helper puro:
  - `is_playing = true` **si y solo si** `(NOT paused) AND (NOT idle) AND (duration > 0)`.
- Usar ese helper en **ambas** rutas:
  - `handle_mpv_event` (eventos `"pause"`, `"duration"`, `"idle-active"`, `StartFile` e `Idle { idle }`) para actualizar `DaemonStatus.is_playing` de forma consistente.
  - `merge_status` para derivar `is_playing` a partir de `MpvState` (incluyendo `idle`).
- Ajustar `StartFile` para que **no fuerce** `is_playing = true`; el estado se deriva por la regla (evita parpadeo cuando aún no hay duración conocida).
- Re-derivar `is_playing` cuando llega `"duration"` (cierra el atasco unpause→duration desconocida).
- Sincronizar MPRIS en **toda** mutación de `is_playing` (`Playing` / `Paused` / `Stopped` según idle), soltando el lock de status antes del await.
- Añadir tests unitarios que cubran la regla, la transición de duración y el mapeo MPRIS (TDD).

## Impact

- **Código afectado (producción, en fase GREEN):** `dankSubsonic/daemon/src/http/state.rs` (helper + `merge_status`) y `dankSubsonic/daemon/src/main.rs` (`handle_mpv_event`).
- **Contratos:** nuevo helper público de módulo (puro, sin IO) para derivar `is_playing`; `merge_status` mantiene su firma pero cambia su semántica interna para incluir `idle`.
- **Riesgo:** bajo. Cambio localizado a la derivación de un booleano; sin cambios de esquema JSON ni de endpoints.
- **Compatibilidad:** el campo wire `is_playing` se mantiene (mismo nombre/tipo). Solo se corrige su valor para ser coherente y estable.
- **No-goals / fuera de alcance:** no se reestructura el modelo de eventos mpv, no se cambia el protocolo HTTP/MPRIS, no se toca la cola/reproducción más allá del cálculo de `is_playing`, no se persiste estado nuevo.

## Notas de implementación (verificación)

- `derive_is_playing(paused, idle, duration_s)` es la única fuente de verdad; `merge_status` y `handle_mpv_event` la usan.
- Evento `"pause"`: `paused` viene del evento; `idle` y la duración conocida se leen del estado compartido (`MpvState` vía `mpv.get_state()` y `DaemonStatus.duration_ms`, con fallback a `MpvState.duration`).
- Evento `"duration"`: actualiza `duration_ms` y re-deriva `is_playing` + MPRIS (resuelve el atasco unpause→duration).
- `StartFile`: ya no fuerza `is_playing=true`; deriva con `MpvState` real y sincroniza MPRIS.
- `"idle-active"` / `Idle { idle }`: re-derivan con estado real (idle false no fuerza playing) y sincronizan MPRIS (`Stopped` cuando idle).
- Centralización: `apply_playback_state` aplica derivación + limpieza de `current_track` (si idle) + `set_playback_status` soltando el lock antes del await MPRIS.
- Baseline: `cargo clippy -- -D warnings` falla por deuda preexistente (~75) ajena a este change; no se introdujeron warnings nuevos en las líneas tocadas. `cargo test` (63 passed, 0 failed), `cargo check` y `cargo fmt -- --check` OK.
