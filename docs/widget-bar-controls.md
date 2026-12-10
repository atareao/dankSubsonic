# widget-bar-controls

## Qué es

Añade al **widget del bar** del plugin DankSubsonic controles de reproducción (anterior / play-pausa / siguiente), la **carátula** de la pista en curso y los **metadatos en dos líneas** (título con elipsis / artista con elipsis). Además corrige la **carátula del popup**, que salía en blanco por un bug del daemon (no del frontend).

## Ficheros implicados

- `dankSubsonic/DankSubsonicWidget.qml` — bloque `horizontalBarPill` (widget del bar) y cabecera del `popoutContent` (popup).
- `dankSubsonic/daemon/src/cache/cover_cache.rs` — corrección del deadlock + nuevo `get_cached`.
- `dankSubsonic/daemon/src/http/routes.rs` — el handler `cover` usa `get_cached` para el chequeo previo.
- OpenSpec: `openspec/changes/widget-bar-controls/` (specs `cover-cache` y `frontend-bar`).

## Cómo funciona

### Causa raíz del popup en blanco (backend)

`CoverCache::download_cover` tomaba el write-guard de `current_size` y, **sin soltarlo**, llamaba a `enforce_size_limit()`, que vuelve a pedir el mismo `RwLock`. El `RwLock` de tokio **no es reentrante** → deadlock. La primera descarga de una portada no cacheada dejaba la caché de portadas **atascada para siempre**: toda petición posterior a `GET /api/cover` colgaba (incluso portadas ya cacheadas).

Síntoma: el popup declaraba la carátula pero nunca cargaba; `/api/status` seguía respondiendo (no toca la caché).

**Fix:** la actualización de `current_size` se encierra en un bloque `{ ... }` que libera el guard **antes** de `enforce_size_limit()`. Sin cambios en la política de tamaño.

### Bar (`horizontalBarPill`)

- **Con pista** (`root.hasMedia`): `CoverArtCache` (carátula, `size: 64`, cuadrada) + 3 `DIconButton size:"s"` (prev / play-pausa / next) + `Column` de dos líneas (título y artista, ambos `elide: Text.ElideRight`, ancho fijo 180).
  - Botones → `SubsonicService.controlPrev()`, `controlPause()`/`controlPlay()` según `root.playing`, `controlNext()`.
- **Sin pista**: icono `music_note` + texto `Subsonic`/`Offline` (comportamiento previo), sin controles ni carátula.

El contenido del pill va por encima de la capa que captura el clic, así que los botones reciben su clic y las zonas vacías siguen abriendo el popup (mismo patrón que el widget nativo `Modules/DBar/Widgets/Media.qml`).

### Popup

Cabecera con `CoverArtCache` (`coverId: root.currentTrack?.coverArtId`, `size: 192`). Queda operativa con el fix del daemon.

## API / contrato

- `GET /api/cover?id=<coverId>&size=<n>` → `200 image/jpeg` (o `404` controlado). Cacheado en `~/.cache/dms/dank-subsonic/covers/`.
- `/api/status` → `currentTrack.coverArtId` (camelCase) es la fuente del `coverId`.

## Cómo desplegar

```bash
cd dankSubsonic/daemon
cargo build --release
install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon
systemctl --user daemon-reload && systemctl --user restart dank-subsonic-daemon
curl -s http://127.0.0.1:47821/api/status
```

El plugin QML se recarga desde `~/.config/DankMaterialShell/plugins/dankSubsonic` (symlink al repo).

## Decisiones

- El fix se hace en el backend (es donde está el fallo); el frontend del popup ya era correcto.
- `get_cached` (solo memoria+disco, sin red) evita el intento de descarga con URL vacía del pre-chequeo anterior; resultado observable de `/api/cover` idéntico.
- Bar en **dos líneas apiladas** (título/artista), cada una con `elide` a la derecha; carátula dimensionada a `barThickness - 12`.

## Verificación

- `cargo test` → 82 passed / 0 failed (2 tests nuevos reproducen el deadlock y el hit en disco).
- `cargo clippy --all-targets -- -D warnings` → 0; `cargo fmt -- --check` limpio.
- E2E: `curl /api/cover` de la portada antes colgante → **200 en ~13 ms** (2ª vez ~0,2 ms, cacheada).
- Auditoría: `@rust-reviewer` PASS; `@react-reviewer` PASS.

## Follow-ups (preexistentes, NO introducidos por este cambio)

- **Contabilidad de `current_size` incoherente** en `cover_cache.rs`: el `pop` por expiración en memoria no decrementa; el hit de disco inserta sin incrementar; la expulsión en `add_to_memory_cache` no borra el fichero.
- **Borrado de disco inoperante en `enforce_size_limit`**: construye `…​.jpg.jpg` (usa `file_name()` + `".jpg"`), así que la caché en disco puede crecer sin límite pese a `max_size_bytes`.
- **Feedback optimista** de play/pausa en el bar: el icono se actualiza al siguiente `onStatusChanged` (hasta ~2 s de polling).
- **Content-Type**: el handler sirve siempre `image/jpeg` aunque el CDN devuelva WebP (Qt lo renderiza igual; cosmético).
