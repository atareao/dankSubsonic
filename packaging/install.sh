#!/usr/bin/env bash
#
# install.sh — Instalador por usuario de dankSubsonic (plugin DMS + daemon Rust).
#
# Uso:
#   ./install.sh                 # construye si hay fuentes, si no descarga el binario
#   ./install.sh --download      # fuerza la descarga del binario de la última release
#   ./install.sh --from-source   # fuerza la compilación desde fuentes
#   ./install.sh --version v0.1.0
#   ./install.sh --uninstall     # desinstala (conserva la configuración)
#   ./install.sh --purge         # desinstala y borra la configuración
#   ./install.sh --help
#
set -euo pipefail

REPO="atareao/dankSubsonic"
BIN_NAME="dank-subsonic-daemon"
PLUGIN_NAME="dankSubsonic"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

BINDIR="${BINDIR:-$HOME/.local/bin}"
UNIT_DIR="$HOME/.config/systemd/user"
UNIT_FILE="$UNIT_DIR/$BIN_NAME.service"
DMS_PLUGINS_DIR="$HOME/.config/dms/plugins"
PLUGIN_LINK="$DMS_PLUGINS_DIR/$PLUGIN_NAME"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/dank-subsonic"

MODE="auto"          # auto | download | source
VERSION="latest"
DO_UNINSTALL=0
DO_PURGE=0

# ---------------------------------------------------------------------------
# Utilidades
# ---------------------------------------------------------------------------
info()  { printf '\033[1;34m==>\033[0m %s\n' "$*" >&2; }
warn()  { printf '\033[1;33m[!]\033[0m %s\n' "$*" >&2; }
die()   { printf '\033[1;31m[x]\033[0m %s\n' "$*" >&2; exit 1; }

usage() {
    # Imprime el bloque de comentarios de cabecera (tras el shebang).
    awk 'NR>1 && /^#/ { sub(/^# ?/, ""); print; next } NR>1 { exit }' "$0"
    exit 0
}

have() { command -v "$1" >/dev/null 2>&1; }

detect_triple() {
    case "$(uname -m)" in
        x86_64)  echo "x86_64-unknown-linux-gnu" ;;
        aarch64|arm64) echo "aarch64-unknown-linux-gnu" ;;
        *) die "Arquitectura no soportada: $(uname -m)" ;;
    esac
}

# ---------------------------------------------------------------------------
# Argumentos
# ---------------------------------------------------------------------------
while [ $# -gt 0 ]; do
    case "$1" in
        --download)    MODE="download" ;;
        --from-source) MODE="source" ;;
        --version)     VERSION="${2:?falta la versión}"; shift ;;
        --uninstall)   DO_UNINSTALL=1 ;;
        --purge)       DO_UNINSTALL=1; DO_PURGE=1 ;;
        -h|--help)     usage ;;
        *) die "Opción desconocida: $1 (usa --help)" ;;
    esac
    shift
done

# ---------------------------------------------------------------------------
# Desinstalación
# ---------------------------------------------------------------------------
uninstall() {
    info "Desinstalando dankSubsonic"

    if have systemctl; then
        systemctl --user disable --now "$BIN_NAME" 2>/dev/null || true
    fi

    [ -f "$UNIT_FILE" ] && rm -f "$UNIT_FILE" && info "Unidad eliminada: $UNIT_FILE"
    have systemctl && systemctl --user daemon-reload 2>/dev/null || true

    if [ -f "$BINDIR/$BIN_NAME" ]; then
        rm -f "$BINDIR/$BIN_NAME" && info "Binario eliminado: $BINDIR/$BIN_NAME"
    fi

    # Solo borrar el enlace si realmente es un symlink nuestro (no un directorio real).
    if [ -L "$PLUGIN_LINK" ]; then
        rm -f "$PLUGIN_LINK" && info "Enlace del plugin eliminado: $PLUGIN_LINK"
    elif [ -e "$PLUGIN_LINK" ]; then
        warn "$PLUGIN_LINK no es un symlink; se deja intacto."
    fi

    if [ "$DO_PURGE" -eq 1 ]; then
        rm -rf "$CONFIG_DIR" && info "Configuración eliminada: $CONFIG_DIR"
    else
        info "Configuración conservada en $CONFIG_DIR (usa --purge para borrarla)."
    fi

    have dms && { dms restart >/dev/null 2>&1 || true; }
    info "Desinstalación completada."
}

# ---------------------------------------------------------------------------
# Obtención del binario
# ---------------------------------------------------------------------------
build_from_source() {
    have cargo || die "cargo no encontrado; instala Rust o usa --download"
    [ -f "$ROOT_DIR/daemon/Cargo.toml" ] || die "No hay fuentes del daemon en $ROOT_DIR/daemon"
    info "Compilando el daemon desde fuentes (cargo build --release)..."
    ( cd "$ROOT_DIR/daemon" && cargo build --release )
    echo "$ROOT_DIR/daemon/target/release/$BIN_NAME"
}

download_binary() {
    local triple asset url tmp
    triple="$(detect_triple)"
    asset="${BIN_NAME}-${triple}"
    if [ "$VERSION" = "latest" ]; then
        url="https://github.com/$REPO/releases/latest/download/$asset"
    else
        url="https://github.com/$REPO/releases/download/$VERSION/$asset"
    fi
    have curl || die "curl no encontrado"
    info "Descargando binario: $url"
    tmp="$(mktemp)"
    if ! curl -fL --proto '=https' -o "$tmp" "$url"; then
        rm -f "$tmp"
        die "No se pudo descargar el binario. ¿Existe la release $VERSION con el asset $asset?"
    fi
    chmod +x "$tmp"
    echo "$tmp"
}

resolve_binary() {
    case "$MODE" in
        source)   build_from_source ;;
        download) download_binary ;;
        auto)
            if [ -f "$ROOT_DIR/daemon/Cargo.toml" ] && have cargo; then
                build_from_source
            else
                download_binary
            fi
            ;;
    esac
}

# ---------------------------------------------------------------------------
# Instalación
# ---------------------------------------------------------------------------
install_all() {
    info "Instalando dankSubsonic (destino: $BINDIR)"

    local bin_src
    bin_src="$(resolve_binary)"
    [ -x "$bin_src" ] || die "El binario no es ejecutable: $bin_src"

    mkdir -p "$BINDIR"
    install -m755 "$bin_src" "$BINDIR/$BIN_NAME"
    info "Binario instalado: $BINDIR/$BIN_NAME"

    # Unidad systemd de usuario.
    local unit_src="$SCRIPT_DIR/$BIN_NAME.service"
    [ -f "$unit_src" ] || die "No se encuentra la unidad: $unit_src"
    mkdir -p "$UNIT_DIR"
    install -m644 "$unit_src" "$UNIT_FILE"
    info "Unidad instalada: $UNIT_FILE"

    # Configuración inicial (no sobrescribe).
    mkdir -p "$CONFIG_DIR"
    chmod 700 "$CONFIG_DIR"
    if [ ! -f "$CONFIG_DIR/settings.json" ]; then
        if [ -f "$ROOT_DIR/daemon/settings.example.json" ]; then
            install -m600 "$ROOT_DIR/daemon/settings.example.json" "$CONFIG_DIR/settings.json"
            warn "Creada configuración de ejemplo en $CONFIG_DIR/settings.json — edítala con tus datos."
        fi
    else
        info "Configuración existente conservada: $CONFIG_DIR/settings.json"
    fi

    # Enlace del plugin en DMS.
    if [ -d "$DMS_PLUGINS_DIR" ] || have dms; then
        mkdir -p "$DMS_PLUGINS_DIR"
        if [ -L "$PLUGIN_LINK" ] || [ ! -e "$PLUGIN_LINK" ]; then
            ln -sfn "$ROOT_DIR/plugin" "$PLUGIN_LINK"
            info "Enlace del plugin: $PLUGIN_LINK -> $ROOT_DIR/plugin"
        else
            warn "$PLUGIN_LINK ya existe y no es un symlink; se deja intacto."
        fi
    else
        warn "DMS no detectado; se omite el enlace del plugin."
    fi

    # Arranque del servicio.
    if have systemctl; then
        systemctl --user daemon-reload
        systemctl --user enable --now "$BIN_NAME" 2>/dev/null \
            || warn "No se pudo habilitar/arrancar $BIN_NAME (¿sesión systemd de usuario?)."
    fi

    if have dms; then
        dms restart >/dev/null 2>&1 && info "DMS reiniciado." || true
    else
        warn "DMS no encontrado en PATH; reinícialo manualmente si procede."
    fi

    info "Instalación completada."
    echo
    echo "  Binario : $BINDIR/$BIN_NAME"
    echo "  Config  : $CONFIG_DIR/settings.json"
    echo "  Plugin  : $PLUGIN_LINK"
    echo "  Estado  : systemctl --user status $BIN_NAME"
}

if [ "$DO_UNINSTALL" -eq 1 ]; then
    uninstall
else
    install_all
fi
