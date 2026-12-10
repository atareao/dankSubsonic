# Especificación: Subsonic (dank-subsonic-daemon)

## Contratos

### Deserialización `getPlayQueue` (Subsonic/Navidrome)
- La respuesta real de Navidrome (OpenSubsonic) para `getPlayQueue` devuelve la cola con `entry` en la **raíz** del objeto `subsonic-response` (sin wrapper `playQueue`), p. ej.:

```json
{
  "subsonic-response": {
    "status": "ok",
    "version": "1.16.1",
    "type": "navidrome",
    "serverVersion": "0.58.0",
    "openSubsonic": true,
    "entry": [
      {
        "id": "abc",
        "songId": "abc",
        "track": "0",
        "title": "Song",
        "album": "Al",
        "artist": "Ar",
        "duration": "123",
        "bitRate": "192",
        "type": "music"
      }
    ]
  }
}
```

- Cuando no hay cola, Navidrome puede responder solo con `status/version` (sin `entry` ni `playQueue`).
- El modelo Rust debe aceptar:
  - forma raíz con `entry` (`PlayQueueRoot` / `entry` en el data), y
  - forma legacy con wrapper `playQueue.entry` (compatibilidad).
- `PlayQueue` debe exponer `entry: Vec<PlayQueueEntry>` y metadatos opcionales (`current`, `position`, `username`, `changed`, `changedBy`).
- `PlayQueueEntry` debe tolerar campos faltantes/no estrictos de `Child` (`parent`/`isDir` ausentes) y valores numéricos codificados como string (`track`, `duration`, `bitRate`, etc.).
- `SubsonicClient::get_play_queue()` devuelve `Ok(PlayQueue::default())` cuando la respuesta es OK pero no trae cola (caso vacío), evitando el error `"Unexpected response type for getPlayQueue"`.

### Firma Rust (cliente)
- `pub async fn get_play_queue(&self) -> Result<PlayQueue>`
- `pub async fn save_play_queue(&self, queue: &[String], current: Option<&str>, position: Option<u32>) -> Result<PlayQueue>`
- `pub async fn add_to_play_queue(&self, ids: &[String], to_play: Option<bool>) -> Result<PlayQueue>`

### Persistencia del daemon (systemd --user)
- Unidad: `~/.config/systemd/user/dank-subsonic-daemon.service`
- En `[Service]` debe incluir:
  - `Environment=RUST_LOG=info`
  - `Environment=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus` (uid verificado con `id -u`)
- Motivo: el daemon registra interfaces MPRIS en el bus de sesión (zbus). Sin `DBUS_SESSION_BUS_ADDRESS` en el entorno de la unidad, la conexión D-Bus se cierra y el proceso termina (`D-Bus connection stopped unexpectedly`).
- El proceso debe mantener viva la conexión D-Bus mientras corre (no dropear la `Connection`).

## Escenarios BDD

### Escenario 1: getPlayQueue con entry en raíz (Navidrome real)
**Given** una respuesta Subsonic OK cuyo `subsonic-response` contiene `entry` en la raíz (sin `playQueue`).
**When** se deserializa a `SubsonicResponse` y se invoca `into_play_queue()`.
**Then** devuelve `Some(PlayQueue)` con las entradas mapeadas (id, title, artist, album, duration) sin error.

### Escenario 2: getPlayQueue con wrapper playQueue (compatibilidad)
**Given** una respuesta Subsonic OK con `playQueue.entry`.
**When** se deserializa y se invoca `into_play_queue()`.
**Then** devuelve `Some(PlayQueue)` con las entradas (compatibilidad retro).

### Escenario 3: getPlayQueue vacío
**Given** una respuesta Subsonic OK sin `entry` ni `playQueue`.
**When** `get_play_queue()` procesa la respuesta.
**Then** devuelve `Ok(PlayQueue::default())` (cola vacía), no error.

### Escenario 4: Persistencia del daemon bajo systemd user
**Given** la unidad systemd de usuario define `DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus`.
**When** se ejecuta `systemctl --user restart dank-subsonic-daemon`.
**Then** el servicio queda `active (running)`, el journal contiene `MPRIS interfaces registered on session bus` y no contiene `D-Bus connection stopped unexpectedly`.
