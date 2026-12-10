# dank-subsonic-daemon

Rust daemon for the DMS Subsonic/Navidrome plugin providing:
- HTTP API for QML frontend communication
- MPRIS 2.0 interface for desktop integration (playerctl, media keys)
- mpv JSON IPC controller for playback
- Cover art caching
- Queue synchronization

## Building

```bash
cargo build --release
```

Binary will be at `target/release/dank-subsonic-daemon`

## Installation

```bash
# Build
cargo build --release

# Install binary
install -Dm755 target/release/dank-subsonic-daemon ~/.local/bin/dank-subsonic-daemon

# Install systemd service
install -Dm644 ../packaging/dank-subsonic-daemon.service ~/.config/systemd/user/dank-subsonic-daemon.service

# Enable and start
systemctl --user daemon-reload
systemctl --user enable --now dank-subsonic-daemon
```

## Configuration

By default the daemon reads its configuration from:

```
$XDG_CONFIG_HOME/dank-subsonic/settings.json   # usually ~/.config/dank-subsonic/settings.json
```

The path can be overridden (in this order of precedence):

1. `--config <path>` on the command line.
2. The `DANK_SUBSONIC_CONFIG` environment variable.
3. The default path above.

> The daemon only **reads** this file; it never writes it. Keep it out of version control
> (it contains the Subsonic/Navidrome password in clear text).

For backward compatibility, if the new path does not exist but the legacy
`~/.config/dms/plugins/dankSubsonic/settings.json` does, the daemon loads the legacy file
and logs a warning. Move it to the new location to silence the warning.

See `settings.example.json` for the full schema (snake_case keys):

```json
{
  "server_url": "https://navidrome.example.com",
  "username": "user",
  "password": "your_password_or_api_key",
  "use_api_key": false,
  "api_key": "",
  "mpv_socket": "/tmp/mpv-dank-subsonic.sock",
  "cache_dir": "~/.cache/dank-subsonic/covers",
  "preferred_quality": "high",
  "port": 47821,
  "debug": false
}
```

## HTTP API

Base URL: `http://127.0.0.1:47821`

### Status
- `GET /api/status` - Daemon status

### Browse
- `GET /api/browse?id=<id>` - Browse music directory (empty id = root/artists)

### Search
- `GET /api/search?query=<query>&type=<type>&limit=<limit>` - Search

### Playback
- `POST /api/play` - `{ "id": "<song_id>", "play_now": true }` - Add to queue and play
- `GET /api/queue` - Get current play queue
- `POST /api/queue/add` - `{ "ids": ["<id1>", "<id2>"], "play_now": false }` - Add to queue
- `POST /api/queue/reorder` - `{ "from": 0, "to": 2 }` - Reorder queue
- `POST /api/queue/remove` - `{ "ids": ["<id1>"] }` - Remove from queue

### Control
- `POST /api/control/play` - Play
- `POST /api/control/pause` - Pause
- `POST /api/control/next` - Next track
- `POST /api/control/prev` - Previous track
- `POST /api/control/seek` - `{ "position": 123456 }` - Seek (milliseconds)
- `POST /api/control/volume` - `{ "volume": 50 }` - Set volume (0-100)

### Cover Art
- `GET /api/cover?id=<cover_id>&size=600` - Get cover art (proxied/cached)

### Playlists
- `GET /api/playlists` - Get all playlists
- `GET /api/playlist?id=<id>` - Get playlist details

## MPRIS

Exposes `org.mpris.MediaPlayer2.danksubsonic` on the session bus with interfaces:
- `org.mpris.MediaPlayer2` - Root interface
- `org.mpris.MediaPlayer2.Player` - Playback control
- `org.mpris.MediaPlayer2.TrackList` - Track list
- `org.mpris.MediaPlayer2.Playlists` - Playlists

Use with `playerctl`:
```bash
playerctl -p danksubsonic play
playerctl -p danksubsonic next
playerctl -p danksubsonic metadata
```

## mpv

mpv must be started with the JSON IPC socket:
```bash
mpv --input-ipc-server=/tmp/mpv-dank-subsonic.sock --idle --no-video
```

The daemon will connect to this socket and control playback.

## Development

### Run tests
```bash
cargo test
```

### Check formatting and linting
```bash
cargo fmt --check
cargo clippy -- -D warnings
```

## Architecture

```
┌─────────────────┐     ┌──────────────────┐     ┌─────────────┐
│   QML Frontend  │────▶│  HTTP API (axum) │────▶│  Subsonic   │
│   (DMS Plugin)  │     │   Port 47821     │     │   Server    │
└─────────────────┘     └────────┬─────────┘     └─────────────┘
                                 │
                    ┌────────────┼────────────┐
                    ▼            ▼            ▼
              ┌─────────┐  ┌──────────┐ ┌──────────┐
              │  MPRIS  │  │   mpv    │ │  Cover   │
              │ (zbus)  │  │ (JSON    │ │  Cache   │
              │         │  │  IPC)    │ │  (LRU)   │
              └─────────┘  └──────────┘ └──────────┘
                    │            │
                    └─────┬──────┘
                          ▼
                   ┌─────────────┐
                   │ Queue Sync  │
                   │ (Subsonic   │
                   │  playQueue) │
                   └─────────────┘
```