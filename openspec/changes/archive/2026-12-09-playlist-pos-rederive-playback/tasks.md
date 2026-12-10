# Tasks

## 1. RED — Tests que fallan

- [x] 1.1 Test puro `mpris_update_for_mpv_event_playlist_pos_recompute`: `("playlist-pos-1", 1)` → `Some(MprisUpdate::RecomputePlaybackStatus)`; `("playlist-pos-1", 0)` → `None`; `("playlist-pos-1", -1)` → `None`. Verificación: FALLA (RED) — hoy devuelve `None` para valor 1.
- [x] 1.2 Test puro `mpris_update_for_mpv_event_playlist_pos_non_integer`: valor no entero (p. ej. string/null) → `None`. Verificación: pasa hoy; evita regresión.

## 2. GREEN — Implementación mínima

- [x] 2.1 Añadir variante `RecomputePlaybackStatus` a `enum MprisUpdate` (`main.rs`). Verificación: compila.
- [x] 2.2 `mpris_update_for_mpv_event`: `"playlist-pos-1"` con `data.as_i64().filter(|p| *p >= 1)` → `Some(RecomputePlaybackStatus)`. Verificación: test 1.1–1.2 VERDE.
- [x] 2.3 Rama `"playlist-pos-1"` de `handle_mpv_event`: conservar el comportamiento actual (índice de cola, `current_track`, `duration_ms`) y, si el mapeo devuelve `RecomputePlaybackStatus`, obtener `mpv.get_state().await` y llamar `apply_playback_state(status, mpris_player, &mpv_state, false).await`. Verificación: sin regresiones.
- [x] 2.4 Confirmar que no se mantiene el lock de `status` durante el await de MPRIS. Verificación: lectura del diff.

## 3. REFACTOR / CALIDAD

- [x] 3.1 `cargo clippy --all-targets -- -D warnings` limpio y `cargo fmt -- --check` limpio. Verificación: ambos OK.
- [x] 3.2 Sin dependencias nuevas. Verificación: clippy limpio.

## 4. Verificación e2e y despliegue

- [x] 4.1 `cargo test` completo en VERDE (sin regresiones; 158 previos). Verificación: 0 fallos.
- [x] 4.2 `cargo build --release`; reinstalar binario con el servicio DETENIDO (evitar ETXTBSY) y reiniciar. Verificación: servicio `active`.
- [x] 4.3 e2e con mpv vivo: cambiar de pista (playlist-pos) y comprobar que `/api/status` `isPlaying` y `dbus-monitor` (`PlaybackStatus` en `/org/mpris/MediaPlayer2`) reflejan el estado real sin esperar a otro evento. Verificación: coherente.
- [x] 4.4 Auditoría `@rust-reviewer` del diff. Verificación: PASS o hallazgos aplicados.

## 5. Cierre

- [x] 5.1 `openspec validate playlist-pos-rederive-playback` y `openspec archive playlist-pos-rederive-playback --yes`.
- [x] 5.2 Crear `docs/playlist-pos-rederive-playback.md`; actualizar `HANDOFF.md` y renombrar el plan a `plans/PLAN-012-ARCHIVED.md`.