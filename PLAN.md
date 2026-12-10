# Plan — daemon-persist (dankSubsonic)

## Objetivo
Hacer que el daemon Rust de Subsonic persista tras arranque (unit systemd de usuario debe exponer DBUS_SESSION_BUS_ADDRESS) y alinear el modelo PlayQueue con la respuesta real de Navidrome (getPlayQueue debe procesarse sin el error "Unexpected response type for getPlayQueue").

## Alcance
- Unit systemd de usuario (~/.config/systemd/user/dank-subsonic-daemon.service): añadir DBUS_SESSION_BUS_ADDRESS.
- Modelo/deserialización Rust de PlayQueue (src/subsonic/models.rs, src/subsonic/client.rs): aceptar la respuesta real de getPlayQueue de Navidrome.
- Pruebas (RED→GREEN→REFACTOR) en Rust con cargo test.

## Arquitectura
- Daemon: /home/lorenzo/sandbox/desk/dankSubsonic/daemon (src/subsonic/models.rs, src/subsonic/client.rs, src/queue/sync.rs).
- Unit: ~/.config/systemd/user/dank-subsonic-daemon.service.
- Spec OpenSpec creado en /home/lorenzo/sandbox/desk/openspec/changes/daemon-persist/.

## Tareas
- [ ] RED: prueba fallida para persistencia del daemon con DBUS_SESSION_BUS_ADDRESS en la unit.
- [ ] GREEN: añadir DBUS_SESSION_BUS_ADDRESS a la unit systemd y verificar reinicio del daemon.
- [ ] RED: prueba fallida para get_play_queue con la respuesta real de Navidrome (sin wrapper playQueue; entry en la raíz de la respuesta).
- [ ] GREEN: ajustar deserialización de PlayQueue/PlayQueueEntry para aceptar la respuesta real; eliminar el error "Unexpected response type for getPlayQueue".
- [ ] REFACTOR: limpiar código, cargo fmt/clippy.
- [ ] VERIFY: cargo test (100% verde), cargo check, cargo clippy -- -D warnings.

## Referencias
- HANDOFF.md de la raíz.
- openspec/changes/daemon-persist/ (proposal.md, tasks.md, specs/subsonic/spec.md).
