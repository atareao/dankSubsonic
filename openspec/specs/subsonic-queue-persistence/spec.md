# subsonic-queue-persistence Specification

## Purpose
Definir la persistencia y restauración de la cola de reproducción contra Subsonic/Navidrome: semántica de `position` en milisegundos de pista (no índice), restore que respeta `current`/`position` y permanece en pausa al arrancar, y logging `warn` ante fallos best-effort de guardado.

## Requirements

### Requirement: savePlayQueue envía position en milisegundos de pista

El parámetro `position` enviado a `savePlayQueue` MUST representar la posición de reproducción en milisegundos dentro de la pista actual (semántica OpenSubsonic: "position in milliseconds within the currently playing song"), NO el índice de la cola.

- `QueueSync::save_play_queue` MUST obtener la posición actual de reproducción desde mpv (segundos) y enviarla como milisegundos (`position_ms`), junto con el `current` id de la pista actual.
- `SubsonicClient::add_to_play_queue` MUST NOT derivar `position` como índice de cola. Cuando `to_play` selecciona una pista recién añadida como actual, MUST enviar `position` = 0 ms (inicio de pista). Cuando no cambia la pista actual, MUST preservar/propagar una posición en ms coherente (no un índice).
- La firma del cliente puede seguir aceptando `position: Option<u32>` pero su semántica MUST ser milisegundos de pista.

#### Scenario: guardar cola envía posición en ms (no índice)
- **Given** una cola con 3 pistas y el índice actual es 2
- **And** la posición de reproducción actual de mpv es `12.5` segundos
- **When** `QueueSync` persiste la cola con `savePlayQueue`
- **Then** el parámetro `position` enviado es `12500` (ms)
- **And** el parámetro `position` NO es `2` (el índice de cola)

#### Scenario: add_to_play_queue con to_play usa posición 0 ms
- **Given** una cola existente `[A, B]` reproduciendo `A` en la posición 45000 ms
- **When** se invoca `add_to_play_queue(["C"], to_play=true)`
- **Then** la cola guardada es `[A, B, C]` con `current = C`
- **And** el `position` enviado es `0` ms (inicio de la pista nueva), no el índice de `C`

#### Scenario: add_to_play_queue sin cambio de pista no envía índice como posición
- **Given** una cola existente `[A, B]` reproduciendo `A`
- **When** se invoca `add_to_play_queue(["C"], to_play=false)` (append)
- **Then** la cola guardada es `[A, B, C]` con `current = A`
- **And** el `position` enviado NO es el índice de `A` en la cola (no un índice)

### Requirement: restore usa current y position y permanece en pausa

Al restaurar la cola desde Subsonic (`update_from_subsonic_locked` / initialize), el daemon MUST respetar `queue.current` y `queue.position` y MUST permanecer en pausa (decisión de producto: no auto-play al arrancar).

- MUST resolver el índice actual como el índice de la entrada cuyo id == `queue.current`; si `current` es `None` o no se encuentra, MUST usar índice 0 (fallback).
- MUST actualizar los metadatos MPRIS/estado para la pista resuelta (no siempre la primera).
- MUST hacer seek a `queue.position` milisegundos dentro de la pista resuelta cuando `position > 0`.
- MUST dejar la reproducción en pausa tras restore (no auto-play).

#### Scenario: restore con current no es la primera pista
- **Given** una `PlayQueue` con entradas `[A, B, C]` y `current = "B"`, `position = 0`
- **When** se restaura la cola
- **Then** el índice actual es 1 (la pista `B`)
- **And** los metadatos actuales corresponden a `B`
- **And** la reproducción permanece en pausa

#### Scenario: restore con position > 0 hace seek
- **Given** una `PlayQueue` con entradas `[A, B]`, `current = "A"`, `position = 53000` (ms)
- **When** se restaura la cola
- **Then** el índice actual es 0 (pista `A`)
- **And** se realiza seek a 53000 ms
- **And** la reproducción permanece en pausa

#### Scenario: restore con current ausente usa fallback 0
- **Given** una `PlayQueue` con entradas `[A, B]` y `current = None`
- **When** se restaura la cola
- **Then** el índice actual es 0 (fallback)
- **And** la reproducción permanece en pausa

#### Scenario: restore de cola vacía no falla ni reproduce
- **Given** una `PlayQueue` vacía (sin entradas)
- **When** se restaura la cola
- **Then** el índice actual es 0, no hay pista actual
- **And** no se realiza seek ni se inicia reproducción

### Requirement: fallo best-effort de persistencia se loguea como warn

Cuando `save_play_queue_best_effort` no puede persistir la cola, MUST registrar el error con nivel `warn!` (visible por defecto), incluyendo el contexto del error.

#### Scenario: fallo de savePlayQueue se loguea como warn
- **Given** `save_play_queue` devuelve un error (p. ej. fallo de red)
- **When** `save_play_queue_best_effort` maneja el resultado
- **Then** se emite un log de nivel `warn` con el error
- **And** NO se propaga el error (best-effort)
