# Intención
Desacoplar la configuración del daemon de Rust del directorio del plugin de DMS. Hoy el daemon lee `~/.config/dms/plugins/dankSubsonic/settings.json`, un fichero que vive dentro del propio plugin; esto impide que el plugin sea un symlink de solo lectura y ensucia la distribución y el empaquetado. Se mueve la configuración a una ruta de usuario estable y propia.

# Alcance
1. Nueva ruta por defecto: `$XDG_CONFIG_HOME/dank-subsonic/settings.json` (`~/.config/dank-subsonic/settings.json`).
2. Override por argumento CLI `--config <path>` (máxima prioridad) y por variable de entorno `DANK_SUBSONIC_CONFIG`.
3. Migración transparente: si la ruta nueva no existe pero sí la legacy (`$XDG_CONFIG_HOME/dms/plugins/dankSubsonic/settings.json`), se carga la legacy emitiendo un warning. La ruta legacy nunca se escribe.

# Impacto
* **Distribución:** el plugin deja de contener configuración mutable; puede distribuirse como symlink/paquete de solo lectura.
* **Portabilidad:** el binario y el servicio systemd ya no dependen de rutas del plugin de DMS.
* **Retrocompatible:** un usuario existente sigue funcionando gracias a la migración (con aviso).
