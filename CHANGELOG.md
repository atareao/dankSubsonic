# Changelog

Todos los cambios relevantes de este proyecto se documentan en este fichero.
El formato sigue [Keep a Changelog](https://keepachangelog.com/es/1.1.0/)
y el versionado [SemVer](https://semver.org/lang/es/).

## [Unreleased]

### Añadido
- `daemon/`: ruta de configuración propia `$XDG_CONFIG_HOME/dank-subsonic/settings.json`,
  override por `--config <path>` y `DANK_SUBSONIC_CONFIG`, y migración transparente desde la
  ruta legacy del plugin.
- `packaging/install.sh`: instalador por usuario (build-or-download) con `--uninstall`/`--purge`.
- `packaging/PKGBUILD`: receta `dank-subsonic-git`.
- CI (`.github/workflows/ci.yml`) y release (`release.yml`) en GitHub Actions.

### Cambiado
- Reestructuración del repositorio a `plugin/` + `daemon/` + `packaging/`.
- Unidad systemd de usuario portable (sin UID hardcodeado).
- `daemon/settings.example.json` y README corregidos a claves `snake_case`.

### Notas
- La contraseña de Navidrome/Subsonic queda en claro en `settings.json` (ver *Follow-ups*).
