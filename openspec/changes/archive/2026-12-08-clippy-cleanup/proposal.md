## Why

El daemon `dankSubsonic/daemon` arrastra ~65 warnings de `cargo clippy --all-targets` (deuda preexistente, no abordada en `daemon-followups`). Ruido de lints que oculta señal real: alias deprecados de zbus, dead_code de APIs conservadas o realmente muertas, imports/variables sin usar, `Default` derivable, `too_many_arguments`, `strip_prefix` manual, assignments fuera de initializer. Objetivo: `cargo clippy --all-targets -- -D warnings` en VERDE sin cambiar comportamiento.

## What Changes

- **Alias zbus deprecados (31):** `zbus::zvariant::OwnedValue` → `zbus::OwnedVariant`, `zbus::zvariant::Value` → `zbus::Variant` (mayoría en `src/mpris/player.rs` y resto de `src/mpris/`).
- **dead_code (~30):** por cada item, decidir entre **eliminar** (código realmente muerto) o **`#[allow(dead_code)]`** (API intencional/conservada), con comentario justificando. Lista inicial:
  - `cache/cover_cache.rs`: `cache_key_with_quality`, `stats`, `clear`, `CacheStats`.
  - `config.rs::save`.
  - `http/routes.rs`: campo `search_type`.
  - `http/state.rs`: campos `mpris_*` no leídos.
  - `mpris/media_player2.rs::set_raise_callback`.
  - `mpris/player.rs`: `set_loop_status_value`, `set_shuffle_value`, `set_open_uri_callback`.
  - `mpv/controller.rs`: `MpvEventHandler`, campo `playlist_count` e items asociados.
  - `mpv/events.rs`: `is_success`, `data_as`, `ObservedProperty`, `parse_mpv_line`, `parse_mpv_response`.
  - `queue/sync.rs`: `get_queue`, `get_current_index`.
  - `subsonic/auth.rs`: `new_with_token`, `to_headers`.
  - `subsonic/client.rs` (items dead_code restantes).
  - `subsonic/models.rs`: `SimpleResponse`, `into_album`, `into_artist`, `into_now_playing`, `into_cover_art`.
- **Misceláneos:** imports sin usar, variables sin usar, `impl Default` derivable, `too_many_arguments` (8/7), `strip_prefix` manual, field assignment fuera de initializer.
- Sin cambios en `openspec/specs/`: refactor puro (`.openspec.yaml` con `skip_specs: true`).

## Impact

- Código afectado: `dankSubsonic/daemon/src/**` (mpris, mpv, subsonic, queue, cache, http, config) y sus tests.
- Sin cambios de comportamiento ni de API pública observable; no se toca la lógica de reproducción.
- Verificación: `cargo clippy --all-targets -- -D warnings` (0 warnings), `cargo test` (80 tests actuales verdes), `cargo fmt -- --check`.

## No-goals

- NO se cambia comportamiento ni API pública observable.
- NO se toca la lógica de reproducción (mpv/MPRIS/cola más allá de anotaciones/limpieza).
- NO se abordan otros findings de auditoría funcional (solo lints).
- NO se añaden specs nuevas (refactor puro, `skip_specs: true`).
