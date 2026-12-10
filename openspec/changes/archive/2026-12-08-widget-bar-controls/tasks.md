# Checklist TDD — widget-bar-controls

## Fase 0 — Diagnóstico (caracterización)

- [x] Confirmar deadlock: `curl -m 5 "http://127.0.0.1:47821/api/cover?id=<id-no-cacheada>&size=300"` → timeout; `/api/status` → 200.
- [x] Baseline: `cd dankSubsonic/daemon && cargo test` (80 passed) en verde.

## RED — Backend

- [x] Test de integración que reproduce el deadlock: `CoverCache::get_cover` contra un servidor HTTP local (axum) que sirve bytes debe devolver `Ok` dentro de un `tokio::time::timeout`. Falla (timeout) antes del fix.
- [x] Test: portada ya en disco se sirve sin descargar (sin red).

## GREEN — Backend

- [x] Soltar el guard de `current_size` antes de `enforce_size_limit()` en `download_cover` (bloque `{ ... }`).
- [x] (Opcional) Añadir `get_cached` y usarlo en el handler `cover` para el chequeo previo sin descarga.
- [x] `cargo fmt && cargo test && cargo clippy --all-targets -- -D warnings`.

## RED/GREEN — Frontend

- [x] `horizontalBarPill`: controles prev/play-pausa/next (`controlPrev`/`controlPause`/`controlPlay`/`controlNext`), miniatura `CoverArtCache` (coverId = `currentTrack.coverArtId`) y dos `StyledText` apiladas (título con `elide: Text.ElideRight`, autor con `elide: Text.ElideRight`).
- [x] Estado sin pista: icono + `Subsonic`/`Offline`, sin controles.
- [x] Verificar la carátula del popup en la cabecera.

## REFACTOR

- [x] `cargo fmt`; `qmlformat`/`qmllint` sobre el QML modificado.
- [x] Re-ejecutar tests.

## VERIFY

- [x] `cargo test` 100% verde; `cargo clippy --all-targets -- -D warnings` = 0.
- [x] Build+install+restart: `cargo build --release && install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon && systemctl --user daemon-reload && systemctl --user restart dank-subsonic-daemon`.
- [x] `curl -m 10 "http://127.0.0.1:47821/api/cover?id=<id-nueva>&size=192"` → 200 image/jpeg.
- [x] Verificación visual: bar con controles + carátula + dos líneas; popup con carátula.

## Cierre

- [x] `docs/widget-bar-controls.md`.
- [x] `openspec archive widget-bar-controls`.
