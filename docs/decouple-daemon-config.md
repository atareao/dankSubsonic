# Desacoplar la configuración del daemon

## Qué es

El daemon de Rust (`dank-subsonic-daemon`) leía su configuración desde dentro del directorio
del plugin de DMS (`~/.config/dms/plugins/dankSubsonic/settings.json`). Esto ataba el binario al
layout del plugin e impedía distribuirlo como symlink/paquete de solo lectura.

Ahora la configuración vive en una ruta propia y estable:

```
$XDG_CONFIG_HOME/dank-subsonic/settings.json    # ~/.config/dank-subsonic/settings.json
```

## Ficheros implicados

- `daemon/src/config.rs` — resolución de ruta, carga y migración legacy.
- `daemon/src/main.rs` — parseo de `--config <path>`.
- `daemon/settings.example.json` — ejemplo del esquema (claves **snake_case**).
- `daemon/README.md` — documentación de la configuración.
- `openspec/specs/daemon-config/spec.md` — especificación viva.

## Cómo funciona

Prioridad de resolución (de mayor a menor):

1. Argumento CLI `--config <path>` (o `--config=<path>`).
2. Variable de entorno `DANK_SUBSONIC_CONFIG`.
3. Por defecto: `$XDG_CONFIG_HOME/dank-subsonic/settings.json`.

Funciones puras y testeables:

- `resolve_config_path(explicit, env_override, xdg_config_dir) -> PathBuf`
- `legacy_config_path(xdg_config_dir) -> PathBuf` → `<xdg>/dms/plugins/dankSubsonic/settings.json`
- `parse_config_arg(args) -> Option<PathBuf>`
- `Config::load()`, `Config::load_with(Option<PathBuf>)`, `Config::load_from_path(&Path)`
- `load_from_dirs(explicit, env_override, xdg_config_dir)` — núcleo testeable (migración incluida).

**Migración:** si la ruta nueva no existe pero sí la legacy, se carga la legacy con un `tracing::warn!`.
La ruta legacy **nunca** se escribe. El daemon solo lee la config (no la persiste).

## Variables / configuración

| Clave (snake_case) | Por defecto | Descripción |
|---|---|---|
| `server_url` | — | URL de Navidrome/Subsonic |
| `username` | — | Usuario |
| `password` | — | Password en **claro** (o API key) |
| `use_api_key` | `false` | Usar `api_key` en vez de password |
| `api_key` | — | API key |
| `mpv_socket` | `/tmp/mpv-dank-subsonic.sock` | Socket de mpv |
| `cache_dir` | `~/.cache/dank-subsonic/covers` | Caché de carátulas |
| `preferred_quality` | `high` | low/medium/high/lossless |
| `port` | `47821` | Puerto del API HTTP |
| `debug` | `false` | Log de depuración |

> ⚠️ El fichero contiene el password en claro → está en `.gitignore` y no debe versionarse.

## Cómo habilitar / desplegar

```bash
# Arranque con ruta por defecto:
dank-subsonic-daemon

# O con override explícito:
dank-subsonic-daemon --config /etc/dank-subsonic/settings.json

# O por entorno:
DANK_SUBSONIC_CONFIG=/tmp/x.json dank-subsonic-daemon
```

Migración manual del usuario existente:

```bash
mkdir -p ~/.config/dank-subsonic
mv ~/.config/dms/plugins/dankSubsonic/settings.json ~/.config/dank-subsonic/settings.json
chmod 600 ~/.config/dank-subsonic/settings.json
systemctl --user restart dank-subsonic-daemon
```

## Decisiones

- **Sin `clap`**: parseo manual de `--config` sobre `std::env::args()` para no añadir dependencias.
- **`load_from_dirs` separada de `load_with`**: permite tests deterministas con un `xdg_config_dir` temporal.
- **Legacy de solo lectura**: garantiza que un usuario nuevo nunca genere configuración en el directorio del plugin.

## Follow-ups

- El password en claro en `settings.json` debería migrarse a `crypta`/keyring (ver `PLAN-014`).
- El plugin QML debería leer/escribir esta misma ruta (hoy la config se edita a mano).
