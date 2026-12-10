# Intención
Asegurar que el daemon de Subsonic persista correctamente tras un reinicio, especialmente cuando se ejecuta bajo un entorno de sesión (indicado por la presencia de `DBUS_SESSION_BUS_ADDRESS` en la unidad systemd de usuario). Además, alinear el manejo del modelo `PlayQueue` con la respuesta real de Navidrome, eliminando el error "Unexpected response type for getPlayQueue".

# Alcance
1. Implementar la lógica de persistencia del daemon basada en la variable de entorno `DBUS_SESSION_BUS_ADDRESS`.
2. Modificar la función `get_play_queue` en el cliente Subsonic para manejar correctamente las respuestas de Navidrome, eliminando la comprobación estricta que genera el error actual.
3. Actualizar los contratos de los modelos Rust (`PlayQueue`, `PlayQueueEntry`) si es necesario para reflejar la respuesta real.

# Impacto
*   **Estabilidad:** El daemon operará de manera fiable en entornos de sesión, manteniendo el estado de la cola de reproducción.
*   **Corrección:** Se elimina un error de respuesta inesperada al interactuar con Navidrome, mejorando la robustez de la funcionalidad de cola.
*   **Operacional:** Permite la ejecución correcta del daemon como servicio de usuario.