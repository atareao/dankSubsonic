# Consistencia de Estado de Reproducción (playback-status-consistency)

## Qué es
Este cambio unifica la lógica de determinación de `is_playing` en el daemon Rust `dankSubsonic/daemon`, reemplazando reglas dispersas por un helper puro: `derive_is_playing(paused, idle, duration_s) -> bool`. Esto elimina el riesgo de estados inconsistentes (ej. parpadeo de `is_playing`) y centraliza la fuente de verdad.

## Ficheros Implicados
- `src/http/state.rs`: Implementación del helper `derive_is_playing` y uso en `merge_status`.
- `src/main.rs`: Centralización del wiring del handler de eventos mpv mediante `apply_playback_state(...)` y helpers asociados (`known_duration_s`, `playback_status_label`, `derive_from_state`).

## Cómo Funciona
La regla única es: `!paused && !idle && duration_s > 0.0`.
El estado de reproducción se deriva de esta regla y se sincroniza con MPRIS (`Playing`/`Paused`/`Stopped`) a través de `apply_playback_state` en `src/main.rs`.

## Variables/Config
No se introdujeron nuevas variables o configuraciones.

## Cómo Verificar
- `cargo test`: 63 tests pasados (incluyendo transiciones críticas).
- `cargo check`: Sin errores de compilación o tipos.
- `cargo clippy -- -D warnings`: Sin nuevos warnings en el código modificado.

## Decisiones Clave
1. **Helper Puro:** La lógica de `is_playing` es ahora un helper puro, desacoplado del wiring asíncrono.
2. **Sincronización MPRIS:** La notificación MPRIS se realiza tras soltar el lock de `status` o al cambiar a `Stopped` en estado `idle`.
3. **Estado Idle:** El estado `Stopped` en `idle` se maneja correctamente, evitando falsos positivos de `is_playing`.

## Follow-ups (Auditoría, no bloqueantes)
- El evento `playlist-pos-1` (main.rs ~270-283) actualiza `duration_ms`/`current_track` sin re-derivar `is_playing`; posible ventana breve con estado viejo (normalmente cubierto por `StartFile`).
- Los tests cubren lógica pura (helpers), no el wiring async real `evento -> llamada MPRIS` (requiere mock de MPRIS/mpv).

## Related
[Consistencia de Estado de Reproducción](openspec/changes/playback-status-consistency/)

## Archivo de Spec
La especificación ha sido archivada en `openspec/specs/playback-status-consistency/`.
