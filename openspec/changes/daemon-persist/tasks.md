# Checklist TDD
- [x] **RED:** Escribir prueba fallida para la persistencia del daemon cuando `DBUS_SESSION_BUS_ADDRESS` está presente.
- [x] **RED:** Escribir prueba fallida para `get_play_queue` con la respuesta inesperada de Navidrome.
- [x] **GREEN:** Implementar la lógica de persistencia del daemon.
- [x] **GREEN:** Implementar el manejo de la respuesta de Navidrome en `get_play_queue`.
- [x] **REFACTOR:** Limpiar código, asegurar adherencia a convenciones Rust/TS.
- [x] **VERIFY:** Ejecutar `cargo test` y `npx vitest run` (si aplica) para confirmar 100% de cobertura verde y ausencia de regresiones.