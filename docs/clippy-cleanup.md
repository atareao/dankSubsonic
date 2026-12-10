# clippy-cleanup

## Qué es

Refactor puro de lints en `dankSubsonic/daemon` (deuda de ~65 warnings → 0), sin cambios de comportamiento ni de API pública observable.

## Ficheros implicados

- `dankSubsonic/daemon/src/mpris/player.rs`, `tracklist.rs`, `playlists.rs`, `media_player2.rs`
- `dankSubsonic/daemon/src/mpv/controller.rs`, `events.rs`
- `dankSubsonic/daemon/src/subsonic/client.rs`, `auth.rs`, `models.rs`
- `dankSubsonic/daemon/src/queue/sync.rs`, `http/state.rs`, `http/routes.rs`, `config.rs`, `cache/cover_cache.rs`
- `openspec/changes/archive/2026-12-08-clippy-cleanup/`

## Cómo funciona

- **Alias zbus deprecados (31):** en mpris, reemplazado `zbus::zvariant::OwnedValue`→`zbus::OwnedVariant`, `zbus::zvariant::Value`→`zbus::Variant`, `OwnedObjectPath` importado desde `zbus::OwnedObjectPath`.
- **dead_code — política mixta (aprobada):**
  - **Conservar con `#[allow(dead_code)]` + comentario** (API plausible): setters MPRIS (`set_raise_callback`, `set_loop_status_value`, `set_shuffle_value`, `set_open_uri_callback`), cache (`cache_key_with_quality`, `stats`, `clear`, `CacheStats`), `config::save`, `queue/sync.rs` (`get_queue`, `get_current_index`, `len`), `subsonic/auth.rs` (`new_with_token`, `to_headers`), `subsonic/models.rs` (`into_album`, `into_artist`, `into_now_playing`, `into_cover_art`), campos `mpris_*` de `AppState` (retención D-Bus), y métodos de conveniencia no cableados dentro de `impl MpvController`, `impl MpvCommand`, `impl SubsonicClient` (permitido a nivel impl; ver follow-up).
  - **Eliminar:** `http/routes.rs` campo `search_type` de `SearchQuery`; `mpv/events.rs` (`is_success`, `data_as`, `ObservedProperty`, `parse_mpv_response`); `parse_mpv_line` (limitado a `#[cfg(test)]`, solo usos en tests); `mpv/controller.rs::MpvEventHandler` y campo `MpvState.playlist_count` (+ inicializadores); `subsonic/models.rs::SimpleResponse`.
- **Misceláneos:** imports/variables sin usar; `SubsonicClient::search3` reempaquetado con `Search3Params<'_>` (fix `too_many_arguments`, 8→2); `config.rs::expand_path` usa `strip_prefix`; inicializadores movidos al initializar (sin field-reassign-after-default).
- `add_to_play_queue`/`merge_queue`/`add_to_play_queue_position_ms` conservados (ya tenían allow).

## Criterio de aceptación

- `cargo clippy --all-targets -- -D warnings` → 0 warnings.
- `cargo test` → 80 passed, 0 failed.
- `cargo fmt -- --check` limpio.
- `openspec validate clippy-cleanup --strict` válido (`skip_specs: true`, sin deltas, sin spec nueva).

## Decisiones

- Política mixta: conservar-API vs eliminar-obsoleto (lista en tasks.md).
- `search3` → `search3(&self, query, Search3Params<'_>)`.
- `parse_mpv_line` → `#[cfg(test)]`.
- Deuda de `clippy -D warnings` cerrada (0 warnings).

## Follow-ups

(a) [MEDIO] Reducir los `#[allow(dead_code)]` a nivel impl (`MpvController`, `SubsonicClient`, `MpvCommand`) a allow por-ítem y podar API realmente muerta (pase de poda posterior sugerido por `@rust-reviewer`).
(b) Comentario de `save_play_queue`/`op_lock` (ya corregido: documenta que los read-locks se toman bajo `op_lock` de los callers).
(c) `refresh_from_subsonic` (Refresh) no reconstruye playlist mpv (limitación conocida; tests de wiring async requieren mpv real).

Spec archivada: `openspec/changes/archive/2026-12-08-clippy-cleanup/` (sin spec nueva en `openspec/specs/`).
