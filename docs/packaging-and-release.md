# Empaquetado y publicación

Cómo se distribuye **dankSubsonic** (plugin QML de DMS + daemon Rust) y cómo se genera una release.

## Ficheros implicados

| Fichero | Rol |
|---|---|
| `packaging/install.sh` | instalador por usuario (build-or-download), `--uninstall`/`--purge` |
| `packaging/PKGBUILD` | receta Arch/AUR `dank-subsonic-git` |
| `packaging/dank-subsonic-git.install` | mensaje post_install (symlink del plugin, config) |
| `packaging/dank-subsonic-daemon.service` | unidad systemd **de usuario** (sin UID hardcodeado) |
| `.github/workflows/ci.yml` | CI: fmt + clippy + tests Rust y qmllint + tests QML |
| `.github/workflows/release.yml` | release al empujar un tag `v*` |
| `cliff.toml` | generación del changelog desde Conventional Commits + gitmoji |

## Instalación (resumen de los 3 canales)

1. **`install.sh`** (usuario, sin root) — compila si hay fuentes o descarga el binario de la última
   release; coloca binario en `~/.local/bin`, unidad de usuario, symlink del plugin en
   `~/.config/dms/plugins/` y arranca el daemon.
2. **Arch (AUR)** — `dank-subsonic-git`: binario en `/usr/bin`,
   unidad en `/usr/lib/systemd/user/`, plugin en `/usr/share/dank-subsonic/plugin`.
3. **Manual** — ver `README.md`.

## Notas de empaquetado (trampas)

- **`options=('!lto')` en el PKGBUILD.** Con `-flto=auto` en `CFLAGS` (opción `lto` de makepkg),
  el C de `ring` 0.17 se compila como bitcode LTO y el enlace con `rust-lld`/`--gc-sections`
  elimina los símbolos `ring_core_*`, rompiendo el link del daemon
  (`undefined symbol: ring_core_0_17_14__...`). El paquete desactiva LTO del sistema.
- **`native-tls`/OpenSSL.** El daemon enlaza `libssl`/`libcrypto` (por `native-tls`), de ahí
  la dependencia de runtime `openssl`.
- **Unidad de usuario, no de sistema.** El servicio debe correr en la sesión del usuario para
  heredar `DBUS_SESSION_BUS_ADDRESS` y registrar MPRIS. El binario se resuelve por ruta
  (`%h/.local/bin/...` en usuario, `/usr/bin/...` en el paquete, ajustado con `sed`).

## Publicar una release

```bash
git checkout main && git pull
git tag -a v0.1.0 -m "dankSubsonic v0.1.0"
git push origin v0.1.0
```

`release.yml` compila `dank-subsonic-daemon-x86_64-unknown-linux-gnu`, genera el changelog con
`cliff.toml` y publica la release con el asset. `install.sh --download` lo descarga desde
`https://github.com/atareao/dankSubsonic/releases/latest/download/<asset>`.

## Decisiones

- El **nombre del asset** (`dank-subsonic-daemon-<triple>-unknown-linux-gnu`) es un contrato entre
  `release.yml` (lo publica) e `install.sh` (lo descarga). Cambiarlo en un sitio obliga a cambiarlo
  en el otro.
- El PKGBUILD es `-git` (build desde `HEAD`); `pkgver()` deriva la versión de `git describe`.

## Follow-ups

- Publicar en AUR (pendiente).
- Firma de release / binario con el binario `aarch64` en CI (hoy solo x86_64).
