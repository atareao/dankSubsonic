# daemon-config Specification

## Purpose
TBD - created by archiving change decouple-daemon-config. Update Purpose after archive.

## Requirements

### Requirement: Resolución de la ruta de configuración del daemon

El daemon DEBE (MUST) resolver la ruta de su fichero de configuración con esta prioridad (de mayor a menor):
1. Argumento de línea de comandos `--config <path>`.
2. Variable de entorno `DANK_SUBSONIC_CONFIG`.
3. Por defecto: `$XDG_CONFIG_HOME/dank-subsonic/settings.json` (o `~/.config/dank-subsonic/settings.json`).

La resolución DEBE implementarse mediante una función pura y testeable:
`resolve_config_path(explicit: Option<&Path>, env_override: Option<&Path>, xdg_config_dir: &Path) -> PathBuf`.

#### Scenario: ruta por defecto sin overrides

- **Given** no hay `--config` ni `DANK_SUBSONIC_CONFIG` y `xdg_config_dir = "/home/u/.config"`
- **When** se llama a `resolve_config_path(None, None, Path::new("/home/u/.config"))`
- **Then** devuelve `/home/u/.config/dank-subsonic/settings.json`

#### Scenario: override por variable de entorno

- **Given** `env_override = "/tmp/x.json"`
- **When** se llama a `resolve_config_path(None, Some(Path::new("/tmp/x.json")), Path::new("/home/u/.config"))`
- **Then** devuelve `/tmp/x.json`

#### Scenario: el argumento CLI gana al entorno

- **Given** `explicit = "/etc/c.json"` y `env_override = "/tmp/x.json"`
- **When** se llama a `resolve_config_path(Some(Path::new("/etc/c.json")), Some(Path::new("/tmp/x.json")), Path::new("/home/u/.config"))`
- **Then** devuelve `/etc/c.json`

### Requirement: Migración transparente desde la ruta legacy

El daemon DEBE (MUST) seguir funcionando con usuarios que ya tenían su configuración en la ruta antigua
`$XDG_CONFIG_HOME/dms/plugins/dankSubsonic/settings.json`. Si la ruta nueva no existe pero sí la legacy,
la configuración DEBE cargarse desde la legacy emitiendo un `tracing::warn!`. La ruta legacy NUNCA DEBE
ser escrita por el daemon.

Ruta legacy: `legacy_config_path(xdg_config_dir: &Path) -> PathBuf` → `<xdg>/dms/plugins/dankSubsonic/settings.json`.

#### Scenario: carga desde la legacy cuando falta la nueva

- **Given** un directorio temporal donde NO existe `<xdg>/dank-subsonic/settings.json` pero SÍ `<xdg>/dms/plugins/dankSubsonic/settings.json` con una configuración válida
- **When** se carga la configuración
- **Then** se leen los mismos valores que contiene la legacy

#### Scenario: la ruta nueva tiene prioridad sobre la legacy

- **Given** un directorio temporal donde existen AMBAS rutas con valores distintos
- **When** se carga la configuración
- **Then** se usan los valores de la ruta NUEVA

#### Scenario: no existe ninguna configuración

- **Given** un directorio temporal donde no existe ni la ruta nueva ni la legacy
- **When** se carga la configuración
- **Then** se usa `Config::default()` y se emite un warning, sin error fatal

### Requirement: Carga reutilizable y sin dependencias nuevas

La carga SHALL (DEBE) exponerse mediante `Config::load()` (equivalente a `Config::load_with(None)`) y
`Config::load_with(explicit: Option<PathBuf>) -> Result<Config>`, más `Config::load_from_path(path: &Path) -> Result<Config>`.
El parseo de `--config` DEBE hacerse sobre `std::env::args()` sin añadir dependencias nuevas (no `clap`).

#### Scenario: el daemon arranca con --config explícito

- **Given** se ejecuta `dank-subsonic-daemon --config /tmp/custom.json`
- **When** el fichero existe y es válido
- **Then** el daemon carga la configuración desde `/tmp/custom.json`
