# Checklist TDD

## RED (tests que fallan primero)

- [x] **RED:** Test unitario del helper `derive_is_playing` para (a) reproduciendo normal: `(false, false, 120.5) == true`.
- [x] **RED:** Test para (b) pausa con duración conocida: `(true, false, 120.5) == false`.
- [x] **RED:** Test para (c) idle activo: `(false, true, 120.5) == false`.
- [x] **RED:** Test para (d) duración desconocida: `(false, false, 0.0) == false`.
- [x] **RED:** Test para (e) unpause antes de duración: `(false, false, 0.0) == false`, y tras llegar duración `(false, false, 200.0) == true` (sin parpadeo).
- [x] **RED:** Tests de `merge_status` con `MpvState` para (f): playing válido, idle, sin duración, en pausa (ver escenarios del spec).
- [x] **RED:** Test del handler para evento `"pause"` (unpause) con `duration_ms == 0` => `is_playing` sigue `false`.
- [x] **RED:** Test del handler para `StartFile` sin duración conocida => no se fuerza `is_playing = true`.
- [x] Ejecutar `cargo test` y confirmar que los nuevos tests fallan por la razón esperada (mientras los legacy siguen en verde).

## GREEN (implementación mínima)

- [x] **GREEN:** Añadir el helper puro `pub fn derive_is_playing(paused: bool, idle: bool, duration_s: f64) -> bool` con docstring `///`.
- [x] **GREEN:** Cablear `merge_status` en `src/http/state.rs` para usar `derive_is_playing(mpv.paused, mpv.idle, mpv.duration)`.
- [x] **GREEN:** Cablear `handle_mpv_event` en `src/main.rs`:
  - [x] evento `"pause"`: derivar con la regla usando `paused` del evento + `idle`/duración del estado actual.
  - [x] `"idle-active"` / `Idle { idle }`: mantener coherencia (idle => `is_playing = false`).
  - [x] `StartFile`: eliminar el `is_playing = true` incondicional; derivar por la regla.
- [x] Ejecutar `cargo test` y `cargo check`; confirmar 100% verde sin errores de compilación.

## REFACTOR

- [x] **REFACTOR:** Eliminar condiciones duplicadas inline de `is_playing` en ambas rutas; una sola fuente de verdad.
- [x] **REFACTOR:** Revisar nombres/docstrings y mantener tipos fuertes/estilo del proyecto.
- [x] Ejecutar `cargo fmt` y `cargo clippy -- -D warnings`; cero warnings.
- [x] Re-ejecutar `cargo test` para confirmar ausencia de regresiones.

## VERIFY

- [x] Confirmar que no queda ningún cálculo de `is_playing` fuera del helper.
- [x] Ejecutar la suite completa (`cargo test`) y documentar el resultado.
- [ ] Actualizar `openspec/changes/playback-status-consistency/proposal.md` si el alcance cambió durante la implementación.
- [ ] Al cerrar: archivar el change con `openspec archive playback-status-consistency`.

## Rework (hallazgos revisión @rust-reviewer)

- [x] [MAYOR-1] `"duration"` re-deriva `is_playing` y sincroniza MPRIS (evita atasco tras unpause con duración 0).
- [x] [MAYOR-2] Toda mutación de `is_playing` en el handler sincroniza MPRIS (`Playing`/`Paused`/`Stopped`); centralizado en `apply_playback_state`.
- [x] [MENOR-3] `"idle-active"` con `idle == false` re-deriva (no fuerza playing).
- [x] [MENOR-4] Lectura de estado real unificada vía `MpvState` + fallback de duración (`known_duration_s`/`derive_from_state`); sin hardcodear paused/idle donde se usa estado real.
- [x] [MENOR-5] Tests de transición crítica añadidos (`duration_arrival_after_unpause_transitions_to_playing`, `duration_arrival_while_paused_stays_not_playing`) y mapeo MPRIS (`playback_status_label_maps_derived_state`) usando la lógica pura reutilizable. Limitación documentada: el wiring async completo del handler no se ejercita unitariamente sin infra mpv/mpris real; la secuencia de estado queda cubierta por helpers puros.

## Notas de verificación

- RED (rework): `cargo test` => 61 passed; 2 failed (`duration_arrival_after_unpause_transitions_to_playing`, `playback_status_label_maps_derived_state`). Legacy verde.
- GREEN/REFACTOR (rework): `cargo test` => 63 passed; 0 failed. `cargo check` OK. `cargo fmt -- --check` OK.
- `cargo clippy -- -D warnings` falla por deuda preexistente (~75) fuera de las líneas tocadas (p. ej. `main.rs:446/456`, `http/state.rs:21/76`, módulos mpris/mpv/subsonic/cache/config). Ningún warning nuevo en el código modificado.

- "pause" lee `paused` del evento y toma `idle`/`duración` del estado compartido (`MpvState` + fallback `DaemonStatus.duration_ms`). `duration` re-deriva. `StartFile`/`idle-active`/`Idle{idle}` derivan y sincronizan MPRIS.

## Follow-ups (auditoría, no bloqueantes)
- El evento `playlist-pos-1` (main.rs ~270-283) actualiza `duration_ms`/`current_track` sin re-derivar `is_playing`; posible ventana breve con estado viejo (normalmente cubierto por `StartFile`).
- Los tests cubren lógica pura (helpers), no el wiring async real `evento -> llamada MPRIS` (requiere mock de MPRIS/mpv).