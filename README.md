# dankSubsonic

Plugin de [DMS (Dank Material Shell)](https://github.com/AvengeMedia/DankMaterialShell) para
**Subsonic/Navidrome**: un widget de barra en QML emparejado con un daemon en Rust que reproduce
música de forma nativa (mpv), expone control **MPRIS** y sirve una pequeña **API HTTP** local.

- **Frontend** (`plugin/`): widget de barra, popout de reproducción, ajustes, modelo de biblioteca
  y cola, con *feedback* optimista play/pausa.
- **Backend** (`daemon/`): controla `mpv` por IPC, registra MPRIS (`org.mpris.MediaPlayer2`),
  habla con la API de Subsonic/Navidrome y cachea carátulas.

## Requisitos

| Componente | Necesario para |
|---|---|
| [DMS](https://github.com/AvengeMedia/DankMaterialShell) (`dux-shell`) | el shell anfitrión del plugin |
| `mpv` | reproducción de audio |
| Rust + Cargo (≥1.75) | compilar el daemon desde fuentes |
| `openssl` | TLS del cliente HTTP (dependencia de `native-tls`) |

## Instalación

### Opción A — `install.sh` (usuario, sin root)

```bash
git clone https://github.com/atareao/dankSubsonic.git
cd dankSubsonic
./packaging/install.sh            # compila si hay fuentes; si no, descarga el binario
```

El instalador coloca el binario en `~/.local/bin`, la unidad systemd de usuario, crea el enlace
del plugin en `~/.config/dms/plugins/` y arranca el daemon.

```bash
./packaging/install.sh --uninstall   # desinstala (conserva la config)
./packaging/install.sh --purge       # desinstala y borra la config
```

### Opción B — Arch (AUR)

```bash
# pendiente de publicación en AUR
yay -S dank-subsonic-git
# tras instalar, enlaza el plugin y crea tu config (ver mensaje post_install)
ln -sfn /usr/share/dank-subsonic/plugin ~/.config/dms/plugins/dankSubsonic
```

### Opción C — manual

```bash
cargo build --release --manifest-path daemon/Cargo.toml
install -Dm755 daemon/target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon
install -Dm644 packaging/dank-subsonic-daemon.service ~/.config/systemd/user/dank-subsonic-daemon.service
ln -sfn "$PWD/plugin" ~/.config/dms/plugins/dankSubsonic
systemctl --user daemon-reload && systemctl --user enable --now dank-subsonic-daemon
```

## Configuración

El daemon lee su configuración de:

```
~/.config/dank-subsonic/settings.json
```

con esta prioridad: `--config <path>` > `$DANK_SUBSONIC_CONFIG` > ruta por defecto.
Copia el ejemplo y edítalo:

```bash
mkdir -p ~/.config/dank-subsonic
cp daemon/settings.example.json ~/.config/dank-subsonic/settings.json
chmod 600 ~/.config/dank-subsonic/settings.json
```

> Los usuarios que venían de la ubicación antigua del plugin (`~/.config/dms/plugins/dankSubsonic/settings.json`)
> siguen funcionando: el daemon la carga y avisa de la migración.

## API HTTP

El daemon escucha en `127.0.0.1:47821`:

| Endpoint | Descripción |
|---|---|
| `GET /api/status` | estado de reproducción (pista, `is_playing`, loop/shuffle/volumen) |
| `GET /api/cover?id=<coverArtId>&size=<n>` | carátula cacheada |

MPRIS: `playerctl -l` debe mostrar `danksubsonic`.

## Desarrollo

```bash
# Backend
cd daemon
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend QML (binarios Qt6 reales)
cd plugin
QML_IMPORT_PATH=. /usr/lib/qt6/bin/qmltestrunner -input tests/tst_PlaybackOptimism.qml
/usr/lib/qt6/bin/qmllint DankSubsonicWidget.qml
```

Tras editar QML, **reinicia DMS** (`dms restart`): el hot-reload está desactivado
(`DMS_DISABLE_HOT_RELOAD=1`).

## Licencia

Dual `MIT OR Apache-2.0` (ver `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`).

## Follow-ups

- La contraseña de Navidrome/Subsonic se guarda **en claro** en `settings.json`; se prevé migrarla
  a un gestor de secretos (keyring/`crypta`).
- El plugin QML aún no lee/escribe esta configuración (hoy se edita a mano).
