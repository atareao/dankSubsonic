# Handoff — dankSubsonic — 2026-12-10

## Objetivo de la sesión
Convertir el plugin DMS `dankSubsonic` (QML + daemon Rust) en un repositorio **público**
estructurado, con instalación reproducible y empaquetado. Plan maestro: `plans/PLAN-014-ARCHIVED.md`.

## Estado: **COMPLETADO** (Fases 1–6; AUR queda como follow-up opcional)

### Hecho
- **Fase 1–2** — repo en `/data/rust/dankSubsonic`, layout `plugin/ + daemon/ + packaging/`,
  `docs/ plans/ openspec/`; symlink DMS → `plugin/`.
- **Fase 3** — config del daemon desacoplada a `~/.config/dank-subsonic/settings.json`
  (override `--config` / `DANK_SUBSONIC_CONFIG`, migración desde la ruta legacy).
- **Fase 4** — `packaging/install.sh` (build-or-download, `--uninstall`/`--purge`) y unidad
  systemd de usuario portable (sin UID hardcodeado).
- **Fase 5** — `packaging/PKGBUILD` (`dank-subsonic-git`, build verificado con `makepkg -f`),
  `.github/workflows/{ci.yml,release.yml}`, `cliff.toml`, `CHANGELOG.md`, `README.md`,
  `AGENTS.md`, `GIT_FLOW.md`, `docs/packaging-and-release.md`.
- **Fase 6** — tag `v0.1.0` → release publicada con el binario
  `dank-subsonic-daemon-x86_64-unknown-linux-gnu`; descarga vía `install.sh --download` verificada.
- **CI verde** en GitHub Actions (jobs Rust y QML).

### Commits relevantes (main, pusheados)
- `b044e42` PKGBUILD AUR · `c2009bb` fix CI QML · `0ddb188` fix cliff (gitmoji)
- (previos) `427b11c` reestructurar · `b5065cf` desacoplar config · `6f7ef1c` install.sh + unit

## Trampas verificadas (importantes)
- **PKGBUILD necesita `options=('!lto')`.** Con `-flto=auto` (opción `lto` de makepkg) el C de
  `ring` 0.17 se compila como bitcode LTO y `rust-lld --gc-sections` elimina los símbolos
  `ring_core_*` → link roto. Sin LTO el link es correcto.
- **CI QML**: `qmltestrunner`/`qmllint` están en `/usr/lib/qt6/bin` (no en PATH); el test requiere
  `QT_QPA_PLATFORM=offscreen` y los módulos `qml6-module-qtqml`/`qml6-module-qttest`.
- **cliff.toml**: los commits usan gitmoji; sin el `commit_preprocessors` que lo elimina,
  `filter_unconventional` descarta todo y el changelog sale vacío.
- **`pkgver()`**: usar `[ -n "$base" ] || base=0.0.0` (el `|| echo` encadenado al `sed` no protege).

## Follow-ups / pendientes
- (Opcional) Publicar en AUR.
- Password de Navidrome **en claro** en `settings.json` → migrar a keyring/`crypta`.
- El plugin QML aún no lee/escribe la config (se edita a mano).
- Release solo x86_64; falta asset `aarch64-unknown-linux-gnu` para `install.sh` en esa arch.
- Dependabot: 1 vulnerabilidad baja abierta (repo recién creado).
- Aviso benigno: `actions/checkout@v4` (Node 20 deprecado; GitHub lo fuerza a Node 24).

## Comandos
```bash
# Backend
cd daemon && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test
# Frontend QML
cd plugin && QML_IMPORT_PATH=. /usr/lib/qt6/bin/qmltestrunner -input tests/tst_PlaybackOptimism.qml
# Paquete
cd packaging && makepkg -f          # build; makepkg -si requiere sudo
# Release
git tag -a vX.Y.Z -m "..." && git push origin vX.Y.Z
```
