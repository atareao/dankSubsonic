# Tasks: clippy-cleanup

Refactor puro de lints (`skip_specs: true`). Criterio de aceptación: `cargo clippy --all-targets -- -D warnings` en VERDE (0 warnings), `cargo test` 80 passed/0 failed, `cargo fmt --check` limpio. No se cambia comportamiento ni API pública observable.

## 1. Alias deprecados de zbus (31)

- [x] 1.1 RED: baseline `cargo clippy --all-targets --message-format=short` (65 warnings).
- [x] 1.2 GREEN: `src/mpris/player.rs`, `src/mpris/tracklist.rs`, `src/mpris/playlists.rs`: `zbus::zvariant::OwnedValue`→`zbus::zvariant::OwnedValue` (raíz/OwnedVariant según export de zbus 6), `zbus::zvariant::Value`→`Variant`, `OwnedObjectPath` importado desde `zbus::OwnedObjectPath`. Aplicado con `cargo clippy --fix` + ajuste manual.
- [x] 1.3 REFACTOR/VERIFY: clippy 0 en categoría, `cargo test` verde, `cargo fmt -- --check`.

## 2. dead_code (~30) — decisiones aplicadas (política mixta aprobada)

- [x] 2.1 CONSERVAR `#[allow(dead_code)]` + comentario: `cache/cover_cache.rs` (`cache_key_with_quality`, `stats`, `clear`, `CacheStats`).
- [x] 2.2 CONSERVAR `#[allow(dead_code)]`: `config.rs::save`.
- [x] 2.3 ELIMINAR: `http/routes.rs` campo `search_type` (no leído).
- [x] 2.4 CONSERVAR `#[allow(dead_code)]`: `http/state.rs` campos `mpris_media_player2/mpris_player/mpris_tracklist/mpris_playlists` (retenidos para mantener objeto D-Bus vivo).
- [x] 2.5 CONSERVAR `#[allow(dead_code)]`: `mpris/media_player2.rs::set_raise_callback`.
- [x] 2.6 CONSERVAR `#[allow(dead_code)]`: `mpris/player.rs` (`set_loop_status_value`, `set_shuffle_value`, `set_open_uri_callback`).
- [x] 2.7 ELIMINAR: `mpv/controller.rs::MpvEventHandler` (alias) y campo `MpvState.playlist_count` (nunca leído; inicializadores en main/state eliminados). Resto de métodos no cableados del controller marcados `#[allow(dead_code)]` a nivel impl (API de conveniencia conservada).
- [x] 2.8 ELIMINAR: `mpv/events.rs` `MpvResponse::is_success`/`data_as`, `ObservedProperty`, `parse_mpv_response`. `parse_mpv_line` limitado a `#[cfg(test)]` (solo usado por tests). `impl MpvCommand` marcado `#[allow(dead_code)]` (builders API conservada).
- [x] 2.9 CONSERVAR `#[allow(dead_code)]`: `queue/sync.rs` (`get_queue`, `get_current_index`, `len`).
- [x] 2.10 CONSERVAR `#[allow(dead_code)]`: `subsonic/auth.rs` (`new_with_token`, `to_headers`).
- [x] 2.11 CONSERVAR (ambigüedad): `subsonic/client.rs` `impl SubsonicClient` marcado `#[allow(dead_code)]` (API conservada; algunos métodos no cableados por el daemon). `add_to_play_queue`/`merge_queue`/`add_to_play_queue_position_ms` ya tenían allow.
- [x] 2.12 ELIMINAR: `subsonic/models.rs::SimpleResponse`. CONSERVAR `#[allow(dead_code)]`: `into_album`, `into_artist`, `into_now_playing`, `into_cover_art`.
- [x] 2.13 GREEN: aplicadas decisiones.
- [x] 2.14 REFACTOR/VERIFY: clippy 0, test verde, fmt limpio.

## 3. Misceláneos

- [x] 3.1 Eliminar imports sin usar (`Value` en tracklist, `anyhow::Result` en mpv/events).
- [x] 3.2 Variables sin usar (`token`/`salt` en client.rs, `mpv` en main.rs) — prefijadas `_` por clippy --fix.
- [x] 3.3 `impl Default` derivable: no pendiente (ya no reportado tras fixes; `PlayerCallbacks`/otros ya derivados).
- [x] 3.4 `too_many_arguments`: `SubsonicClient::search3` reempaquetado en `Search3Params<'_>` (8→2 args); caller actualizado.
- [x] 3.5 `strip_prefix` manual: `config.rs::expand_path` usa `strip_prefix("~/")`.
- [x] 3.6 Field assignment fuera de initializer: `config.rs` test y `main.rs` test reestructurados con inicializador.
- [x] 3.7 VERIFY: clippy/test/fmt verdes.

## 4. Verificación final

- [x] 4.1 `cargo clippy --all-targets -- -D warnings` en VERDE (0 warnings).
- [x] 4.2 `cargo test` suite completa verde (80 passed, 0 failed).
- [x] 4.3 `cargo fmt -- --check` limpio.
- [x] 4.4 `openspec validate clippy-cleanup --strict` válido (con `skip_specs`).
