---
# PLAN-014 — Organizar y distribuir dankSubsonic

## Objetivo
Convertir el plugin DMS `dankSubsonic` (QML + daemon Rust) en un repositorio git público, con estructura coherente, instalación reproducible (`install.sh`) y empaquetado (PKGBUILD AUR + GitHub Releases), desacoplando la configuración del daemon del directorio del plugin.

## Alcance
- Mover el proyecto de `/home/lorenzo/sandbox/desk` a `/data/rust/dankSubsonic`.
- Inicializar git y publicar en GitHub (`atareao/dankSubsonic`).
- Reestructurar a `plugin/` + `daemon/` + `packaging/` + `docs/` + `plans/` + `openspec/`.
- Desacoplar la config del daemon a `~/.config/dank-subsonic/settings.json` (con migración).
- Portabilidad del servicio systemd (sin UID hardcodeado).
- `install.sh` (build-or-download, instalación por usuario, `--uninstall`).
- `packaging/PKGBUILD` (`dank-subsonic-git`).
- CI + release en GitHub Actions.
- `cliff.toml`, `README.md`, `LICENSE`, `CHANGELOG.md`, `.gitignore`, `AGENTS.md`, `GIT_FLOW.md`.

## No-objetivos
- No cambiar la lógica de reproducción ni la UI.
- No publicar en AUR todavía (solo preparar el PKGBUILD).
- No cifrar el password de la config (se documenta como follow-up).

## Arquitectura objetivo
```
/data/rust/dankSubsonic/          (repo git, raíz = proyecto)
├── plugin/              # QML: widget, popout, settings, PlaybackOptimism/, assets/, tests/
├── daemon/              # Rust: src/, mpris/, systemd/
├── packaging/
│   ├── install.sh
│   ├── PKGBUILD
│   └── dank-subsonic-daemon.service
├── .github/workflows/{ci.yml,release.yml}
├── docs/  plans/  openspec/
├── README.md  LICENSE  CHANGELOG.md  .gitignore
├── AGENTS.md  GIT_FLOW.md  cliff.toml
```
Symlink DMS: `~/.config/dms/plugins/dankSubsonic` -> `/data/rust/dankSubsonic/plugin`

## Contexto técnico verificado
- Paquete que provee `dms`: `dux-shell`. DMS solo descubre plugins en `~/.config/dms/plugins/` (no hay ruta de sistema).
- La config real del daemon es `~/.config/dms/plugins/dankSubsonic/settings.json` (server_url, username, password EN CLARO, escritos a mano). `~/.config/dms/plugin_settings.json` solo guarda `{"dankSubsonic":{"enabled":true}}`.
- El daemon solo LEE la config (`Config::save` es dead_code).
- El servicio systemd hardcodea `DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus` (UID 1000).

## Fases y tareas

### Fase 1 — Reubicación y git
- [x] Mover `/home/lorenzo/sandbox/desk` -> `/data/rust/dankSubsonic` (preservando todo).
- [x] Actualizar symlink `~/.config/dms/plugins/dankSubsonic` -> nueva ruta.
- [x] `.gitignore`: `target/`, `*.bak`, `settings.json`, `*.meta`, `*.log`, caches.
- [x] `LICENSE` (MIT OR Apache-2.0).
- [x] `git init` + commit inicial + `gh repo create atareao/dankSubsonic --public --source . --push`.

### Fase 2 — Reestructuración
- [x] `plugin/`: mover plugin.json, *.qml, qmldir, PlaybackOptimism/, assets/, tests/.
- [x] `daemon/`: mover daemon/ (ya existe).
- [x] `packaging/`: crear; mover `daemon/systemd/dank-subsonic-daemon.service`.
- [x] Eliminar `daemon/build.rs.bak`.
- [x] Actualizar referencias (rutas, `QML_IMPORT_PATH=plugin`, tests).
- [x] Verificar: qmltestrunner 8/8; cargo test (160); qmllint.

### Fase 3 — Desacoplar config del daemon
- [x] openspec change `decouple-daemon-config`.
- [x] RED: test Rust que verifica que la config se resuelve a `$XDG_CONFIG_HOME/dank-subsonic/settings.json` y soporta override `--config`/`DANK_SUBSONIC_CONFIG`.
- [x] GREEN: `config.rs` -> nueva ruta + migración desde la ruta vieja + override.
- [x] REFACTOR: clippy/fmt.
- [x] Verificar: daemon arranca, lee la config nueva, `/api/status` OK.

### Fase 4 — install.sh + unit portable
- [x] `packaging/dank-subsonic-daemon.service`: quitar `DBUS_SESSION_BUS_ADDRESS` hardcodeado (UID 1000); verificar MPRIS.
- [x] `packaging/install.sh`: build-or-download; instalar binario en `~/.local/bin`; unit de usuario; symlink del plugin; `dms restart`; `--uninstall`.
- [x] Verificar en local: instalar, comprobar, desinstalar.

### Fase 5 — PKGBUILD + CI + release
- [x] `packaging/PKGBUILD` (`dank-subsonic-git`): makedepends cargo/git; depends dux-shell/mpv; instala binario `/usr/bin`, unit de usuario `/usr/lib/systemd/user/`, plugin `/usr/share/dank-subsonic/plugin`; `.install` post_install. Build verificado con `makepkg -f` (necesita `options=('!lto')` por el bug de ring+LTO).
- [x] `.github/workflows/ci.yml`: cargo fmt/clippy/test + qmllint/qmltestrunner.
- [x] `.github/workflows/release.yml`: tag `v*` -> build x86_64 -> release (changelog con git-cliff).
- [x] `cliff.toml`, `CHANGELOG.md`, `README.md`, `AGENTS.md`, `GIT_FLOW.md`, `docs/packaging-and-release.md`.

### Fase 6 — Publicación
- [x] Tag `v0.1.0` -> release con binario (`gh release view v0.1.0` OK).
- [x] Verificar descarga del binario vía install.sh (HTTP 200, ELF válido, arranca).
- [ ] (Opcional, follow-up) Publicar en AUR.

## Verificación
- qmltestrunner 8/8; cargo test verde; clippy sin warnings; qmllint limpio.
- DMS carga el plugin desde la nueva ruta sin errores.
- Daemon arranca con la config nueva; MPRIS registrado (playerctl).
- `install.sh` instala/desinstala limpiamente.
- `makepkg -si` construye el paquete. ✔ (`makepkg -f` OK con `options=('!lto')`)
- `gh release view` muestra el binario. ✔ (asset x86_64, 15.8 MB)
- CI en verde en GitHub Actions (Rust + QML). ✔

## Riesgos
- Mover rompe symlink y servicio: se rehace en Fase 1.
- `settings.json` con password en claro: NO versionar (gitignore) + documentar.
- `DBUS_SESSION_BUS_ADDRESS`: verificar MPRIS tras quitar el hardcode.

## Referencias
- HANDOFF.md.
- DMS: paquete `dux-shell`; plugins en `~/.config/dms/plugins/`; ajustes en `~/.config/dms/plugin_settings.json`.