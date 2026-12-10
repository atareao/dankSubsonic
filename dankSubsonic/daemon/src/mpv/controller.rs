use crate::mpv::events::{MpvCommand, MpvEvent, MpvResponse};
use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Mutex, RwLock};
use tracing::{debug, error, info, warn};

/// MPV Controller managing IPC connection
pub struct MpvController {
    socket_path: PathBuf,
    /// Write half of the IPC connection
    writer: Arc<Mutex<Option<OwnedWriteHalf>>>,
    /// Read half is owned by the event loop task
    connected: Arc<RwLock<bool>>,
    /// Request ID counter
    request_counter: Arc<Mutex<u64>>,
    /// Event broadcast channel
    event_sender: mpsc::Sender<MpvEvent>,
    /// Single-consumer receiver handed out by `events()`
    event_rx: Arc<Mutex<Option<mpsc::Receiver<MpvEvent>>>>,
    /// mpv process spawned by this controller, if any
    child: Arc<Mutex<Option<Child>>>,
    /// Serializes connect() to avoid duplicate IPC connections.
    connect_lock: Arc<Mutex<()>>,
    /// Current state
    state: Arc<RwLock<MpvState>>,
}

#[derive(Debug, Clone, Default)]
pub struct MpvState {
    pub position: f64, // seconds
    pub duration: f64, // seconds
    pub paused: bool,
    pub volume: f64, // 0-100
    pub loop_playlist: bool,
    pub loop_file: bool,
    pub shuffle: bool,
    pub playlist_pos: i32,
    pub idle: bool,
}

/// Build the mpv command-line arguments for an idle IPC-controlled instance.
pub fn mpv_spawn_args(socket: &Path) -> Vec<String> {
    vec![
        "--idle=yes".to_string(),
        "--no-video".to_string(),
        "--no-terminal".to_string(),
        "--force-window=no".to_string(),
        format!("--input-ipc-server={}", socket.display()),
    ]
}

// Métodos de conveniencia / API conservada para uso externo.
#[allow(dead_code)]
impl MpvController {
    /// Create a new MPV controller
    pub fn new(socket_path: PathBuf) -> Result<Self> {
        let (event_sender, event_rx) = mpsc::channel(100);

        Ok(Self {
            socket_path,
            writer: Arc::new(Mutex::new(None)),
            connected: Arc::new(RwLock::new(false)),
            request_counter: Arc::new(Mutex::new(0)),
            event_sender,
            event_rx: Arc::new(Mutex::new(Some(event_rx))),
            child: Arc::new(Mutex::new(None)),
            connect_lock: Arc::new(Mutex::new(())),
            state: Arc::new(RwLock::new(MpvState::default())),
        })
    }

    /// Return the receiver for mpv events.
    ///
    /// Only one receiver exists: a second call returns an error.
    pub async fn events(&self) -> Result<mpsc::Receiver<MpvEvent>> {
        self.event_rx
            .lock()
            .await
            .take()
            .ok_or_else(|| anyhow!("mpv events() receiver already taken"))
    }

    pub async fn quit(&self) -> Result<()> {
        let cmd = MpvCommand::new(vec!["quit".into()]);
        self.send_command(cmd).await?;
        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        let cmd = MpvCommand::new(vec!["stop".into()]);
        self.send_command(cmd).await?;
        Ok(())
    }

    pub async fn cycle_pause(&self) -> Result<()> {
        self.play_pause().await
    }

    /// Seek with mode ("relative" or "absolute")
    pub async fn seek_mode(&self, seconds: f64, mode: &str) -> Result<()> {
        let cmd = MpvCommand::seek(seconds, mode);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Create with an external event channel.
    ///
    /// The caller owns both halves of the channel, so no internal receiver is
    /// stored and [`MpvController::events`] has nothing to hand out.
    pub fn with_events(socket_path: PathBuf, event_sender: mpsc::Sender<MpvEvent>) -> Result<Self> {
        Ok(Self {
            socket_path,
            writer: Arc::new(Mutex::new(None)),
            connected: Arc::new(RwLock::new(false)),
            request_counter: Arc::new(Mutex::new(0)),
            event_sender,
            event_rx: Arc::new(Mutex::new(None)),
            child: Arc::new(Mutex::new(None)),
            connect_lock: Arc::new(Mutex::new(())),
            state: Arc::new(RwLock::new(MpvState::default())),
        })
    }

    /// Connect to MPV IPC socket
    pub async fn connect(&self) -> Result<()> {
        // Idempotent: if already connected, do nothing.
        if *self.connected.read().await {
            return Ok(());
        }

        // Serialize connects to avoid double readers/loops.
        let _op = self.connect_lock.lock().await;

        if *self.connected.read().await {
            return Ok(());
        }

        // Check if socket exists
        if !self.socket_path.exists() {
            return Err(anyhow!("MPV socket not found: {:?}", self.socket_path));
        }

        let stream = UnixStream::connect(&self.socket_path)
            .await
            .with_context(|| format!("Failed to connect to MPV socket: {:?}", self.socket_path))?;

        let (reader, writer) = stream.into_split();

        *self.writer.lock().await = Some(writer);
        *self.connected.write().await = true;

        info!("Connected to MPV at {:?}", self.socket_path);

        // Spawn event reader task
        let event_sender = self.event_sender.clone();
        let state = self.state.clone();
        let connected = self.connected.clone();
        let writer_for_events = self.writer.clone();

        tokio::spawn(async move {
            Self::event_loop(reader, event_sender, state, connected, writer_for_events).await;
        });

        // Observe properties
        self.observe_properties().await?;

        Ok(())
    }

    /// Observe important MPV properties
    async fn observe_properties(&self) -> Result<()> {
        let properties = vec![
            (1, "time-pos"),
            (2, "duration"),
            (3, "pause"),
            (4, "volume"),
            (5, "playlist-pos-1"),
            (6, "loop-playlist"),
            (7, "shuffle"),
            (8, "idle-active"),
            (9, "loop-file"),
        ];

        for (id, name) in properties {
            let cmd = MpvCommand::observe_property(id, name);
            if let Err(e) = self.send_command_raw(&cmd).await {
                warn!("Failed to observe property {}: {}", name, e);
            }
        }

        Ok(())
    }

    /// Event loop reading from MPV
    async fn event_loop(
        reader: OwnedReadHalf,
        event_sender: mpsc::Sender<MpvEvent>,
        state: Arc<RwLock<MpvState>>,
        connected: Arc<RwLock<bool>>,
        _writer: Arc<Mutex<Option<OwnedWriteHalf>>>,
    ) {
        let mut buf_reader = BufReader::new(reader);
        let mut line = String::new();

        loop {
            line.clear();
            match buf_reader.read_line(&mut line).await {
                Ok(0) => {
                    info!("MPV connection closed");
                    *connected.write().await = false;
                    break;
                }
                Ok(_) => {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }

                    debug!("MPV IPC: {}", line);

                    // Try to parse as event first
                    if let Ok(event) = serde_json::from_str::<MpvEvent>(line) {
                        // Update state based on event
                        Self::update_state_from_event(&event, &state).await;

                        // Forward event
                        if let Err(e) = event_sender.send(event).await {
                            debug!("Failed to send event: {}", e);
                            break;
                        }
                    } else if let Ok(response) = serde_json::from_str::<MpvResponse>(line) {
                        // This is a command response, not an event
                        // For now, just log it (in a full implementation we'd match by request_id)
                        debug!(
                            "MPV response: error={}, data={}",
                            response.error, response.data
                        );
                    } else {
                        debug!("Unrecognized MPV message: {}", line);
                    }
                }
                Err(e) => {
                    error!("Error reading from MPV: {}", e);
                    *connected.write().await = false;
                    break;
                }
            }
        }
    }

    /// Update internal state from MPV event
    async fn update_state_from_event(event: &MpvEvent, state: &Arc<RwLock<MpvState>>) {
        let mut state = state.write().await;

        match event {
            MpvEvent::PropertyChange { name, data } => match name.as_str() {
                "time-pos" => {
                    if let Some(v) = data.as_f64() {
                        state.position = v;
                    }
                }
                "duration" => {
                    if let Some(v) = data.as_f64() {
                        state.duration = v;
                    }
                }
                "pause" => {
                    if let Some(v) = data.as_bool() {
                        state.paused = v;
                    }
                }
                "volume" => {
                    if let Some(v) = data.as_f64() {
                        state.volume = v;
                    }
                }
                "loop-playlist" => {
                    if let Some(v) = crate::mpv::events::loop_property_enabled(data, true) {
                        state.loop_playlist = v;
                    }
                }
                "loop-file" => {
                    if let Some(v) = crate::mpv::events::loop_property_enabled(data, false) {
                        state.loop_file = v;
                    }
                }
                "shuffle" => {
                    if let Some(v) = data.as_bool() {
                        state.shuffle = v;
                    }
                }
                // The observed property `playlist-pos-1` is 1-based;
                // we store its raw value here (not used for index math).
                "playlist-pos-1" => {
                    if let Some(v) = data.as_i64() {
                        state.playlist_pos = v as i32;
                    }
                }
                "idle-active" => {
                    if let Some(v) = data.as_bool() {
                        state.idle = v;
                    }
                }
                _ => {}
            },
            MpvEvent::Pause { pause } => {
                state.paused = *pause;
            }
            _ => {}
        }
    }

    /// Check if connected
    pub async fn is_connected(&self) -> bool {
        *self.connected.read().await
    }

    /// Get current state
    pub async fn get_state(&self) -> MpvState {
        self.state.read().await.clone()
    }

    /// Send raw command (without waiting for response)
    async fn send_command_raw(&self, command: &MpvCommand) -> Result<()> {
        let mut writer_guard = self.writer.lock().await;
        let writer = writer_guard
            .as_mut()
            .ok_or_else(|| anyhow!("Not connected to MPV"))?;

        let json = serde_json::to_string(command)?;
        writer.write_all(json.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;

        debug!("Sent MPV command: {}", json);
        Ok(())
    }

    /// Send command and wait for response (simplified - doesn't actually wait for matching response)
    pub async fn send_command(&self, command: MpvCommand) -> Result<MpvResponse> {
        // Note: In a full implementation, we'd track pending requests by ID and wait for responses.
        // For simplicity, we send the command and consider it successful if sent.
        // The actual response is handled in the event loop.

        self.send_command_raw(&command).await?;

        // Return a success response (simplified)
        Ok(MpvResponse {
            error: "success".to_string(),
            data: serde_json::Value::Null,
            request_id: command.request_id,
        })
    }

    /// Send command with auto-generated request ID
    pub async fn send_command_with_id(&self, command: MpvCommand) -> Result<MpvResponse> {
        let id = {
            let mut counter = self.request_counter.lock().await;
            let id = *counter;
            *counter += 1;
            id
        };

        let command = if command.request_id.is_none() {
            command.with_id(id)
        } else {
            command
        };

        self.send_command(command).await
    }

    // ==================== COMMAND HELPERS ====================

    /// Load file (replace current)
    pub async fn load_file(&self, url: &str) -> Result<()> {
        let cmd = MpvCommand::loadfile_replace(url);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Append file to playlist and play
    pub async fn load_file_append(&self, url: &str) -> Result<()> {
        let cmd = MpvCommand::loadfile_append(url);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Append file to playlist without playing
    pub async fn append_file(&self, url: &str) -> Result<()> {
        let cmd = MpvCommand::loadfile(url, "append");
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Set pause state
    pub async fn set_pause(&self, pause: bool) -> Result<()> {
        let cmd = MpvCommand::set_pause(pause);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Play (unpause)
    pub async fn play(&self) -> Result<()> {
        self.set_pause(false).await
    }

    /// Pause
    pub async fn pause(&self) -> Result<()> {
        self.set_pause(true).await
    }

    /// Toggle play/pause
    pub async fn play_pause(&self) -> Result<()> {
        let state = self.get_state().await;
        self.set_pause(!state.paused).await
    }

    /// Seek by offset (seconds, can be negative)
    pub async fn seek(&self, seconds: f64) -> Result<()> {
        let cmd = MpvCommand::seek_relative(seconds);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Seek to absolute position (percentage 0-100)
    pub async fn seek_absolute(&self, percent: f64) -> Result<()> {
        let cmd = MpvCommand::seek_absolute(percent);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Seek to an absolute position in seconds.
    pub async fn seek_to_seconds(&self, seconds: f64) -> Result<()> {
        let cmd = MpvCommand::seek_absolute_seconds(seconds);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Play the track at the given playlist index.
    pub async fn play_index(&self, index: usize) -> Result<()> {
        let cmd = MpvCommand::playlist_play_index(index);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Move an item inside the mpv playlist.
    pub async fn move_in_playlist(&self, from: usize, to: usize) -> Result<()> {
        let cmd = MpvCommand::playlist_move(from, to);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Set volume (0-100)
    pub async fn set_volume(&self, volume: f64) -> Result<()> {
        if !(0.0..=100.0).contains(&volume) {
            return Err(anyhow!("Volume must be between 0 and 100"));
        }
        let cmd = MpvCommand::set_volume(volume);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Next track in playlist
    pub async fn next(&self) -> Result<()> {
        let cmd = MpvCommand::playlist_next();
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Previous track in playlist
    pub async fn prev(&self) -> Result<()> {
        let cmd = MpvCommand::playlist_prev();
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Clear playlist
    pub async fn clear_playlist(&self) -> Result<()> {
        let cmd = MpvCommand::playlist_clear();
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Remove from playlist by index
    pub async fn remove_from_playlist(&self, index: i32) -> Result<()> {
        let cmd = MpvCommand::playlist_remove(index);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Set loop-file (Track loop)
    pub async fn set_loop_file(&self, loop_file: bool) -> Result<()> {
        let cmd = MpvCommand::set_loop_file(loop_file);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Set loop-playlist (Playlist loop)
    pub async fn set_loop_playlist(&self, loop_playlist: bool) -> Result<()> {
        let cmd = MpvCommand::set_loop_playlist(loop_playlist);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Set shuffle
    pub async fn set_shuffle(&self, shuffle: bool) -> Result<()> {
        let cmd = MpvCommand::set_shuffle(shuffle);
        self.send_command(cmd).await?;
        Ok(())
    }

    /// Get property value
    pub async fn get_property(&self, name: &str) -> Result<serde_json::Value> {
        // In full implementation, this would wait for response matching request_id
        // For now, return from cached state where possible
        let state = self.get_state().await;
        match name {
            "time-pos" => Ok(state.position.into()),
            "duration" => Ok(state.duration.into()),
            "pause" => Ok(state.paused.into()),
            "volume" => Ok(state.volume.into()),
            "loop-playlist" => Ok(state.loop_playlist.into()),
            "loop-file" => Ok(state.loop_file.into()),
            "shuffle" => Ok(state.shuffle.into()),
            "playlist-pos-1" => Ok(state.playlist_pos.into()),
            _ => {
                // For other properties, we'd need to implement proper request/response
                Err(anyhow!("Property {} not cached", name))
            }
        }
    }

    /// Ensure an mpv process is running and the IPC socket is connected.
    ///
    /// Idempotent: returns immediately when already connected. If a socket
    /// already exists, tries to connect to it first. Otherwise spawns mpv and
    /// waits (up to ~5 s) for the IPC socket to appear and accept a connection.
    pub async fn ensure_running_and_connected(&self) -> Result<()> {
        if self.is_connected().await {
            return Ok(());
        }

        if self.socket_path.exists() {
            match self.connect().await {
                Ok(()) => return Ok(()),
                Err(e) => {
                    warn!(
                        "MPV socket exists but connect failed (will try spawning): {}",
                        e
                    );
                    // The socket is stale (no live mpv): remove it before spawn.
                    if self.child.lock().await.is_none() {
                        let _ = std::fs::remove_file(&self.socket_path);
                    }
                }
            }
        }

        let mut child_guard = self.child.lock().await;
        if child_guard.is_none() {
            let binary = std::env::var("MPV_BINARY").unwrap_or_else(|_| "mpv".to_string());
            let args = mpv_spawn_args(&self.socket_path);
            info!("Starting mpv: {} {}", binary, args.join(" "));

            let child = Command::new(&binary)
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .with_context(|| format!("Failed to spawn mpv binary '{binary}'"))?;

            *child_guard = Some(child);
        }
        drop(child_guard);

        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if !self.socket_path.exists() {
                continue;
            }
            match self.connect().await {
                Ok(()) => return Ok(()),
                Err(e) => {
                    debug!("mpv not ready yet: {}", e);
                }
            }
        }

        Err(anyhow!("mpv IPC socket did not appear"))
    }

    /// Shut down the mpv process we spawned (if any).
    ///
    /// If mpv was already running externally (no child owned), this does nothing.
    pub async fn shutdown(&self) {
        let child = {
            let mut guard = self.child.lock().await;
            guard.take()
        };
        if let Some(mut child) = child {
            info!("Shutting down spawned mpv process");
            // Best-effort: ask mpv to quit via IPC.
            let _ = self.quit().await;
            if let Err(e) = child.kill().await {
                warn!("Failed to kill mpv process: {}", e);
            }
            match child.wait().await {
                Ok(status) => info!("mpv process exited: {}", status),
                Err(e) => warn!("Failed to wait for mpv process: {}", e),
            }
        } else {
            debug!("No spawned mpv process to shut down");
        }
    }
}

impl Clone for MpvController {
    fn clone(&self) -> Self {
        Self {
            socket_path: self.socket_path.clone(),
            writer: self.writer.clone(),
            connected: self.connected.clone(),
            request_counter: self.request_counter.clone(),
            event_sender: self.event_sender.clone(),
            event_rx: self.event_rx.clone(),
            child: self.child.clone(),
            connect_lock: self.connect_lock.clone(),
            state: self.state.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[tokio::test]
    async fn test_controller_creation() {
        let controller = MpvController::new(PathBuf::from("/tmp/test-mpv.sock")).unwrap();
        assert!(!controller.is_connected().await);

        let state = controller.get_state().await;
        assert_eq!(state.position, 0.0);
        assert!(!state.paused);
    }

    #[tokio::test]
    async fn test_volume_validation() {
        let controller = MpvController::new(PathBuf::from("/tmp/test-mpv.sock")).unwrap();

        // Should fail due to not connected, not volume validation
        let result = controller.set_volume(150.0).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Volume must be between"));
    }

    #[test]
    fn test_mpv_spawn_args_has_ipc_socket() {
        let args = mpv_spawn_args(Path::new("/tmp/x.sock"));
        assert!(args.iter().any(|a| a == "--idle=yes"));
        assert!(args.iter().any(|a| a == "--input-ipc-server=/tmp/x.sock"));
    }

    #[tokio::test]
    async fn test_events_receiver_taken_once() {
        let controller = MpvController::new(PathBuf::from("/tmp/none.sock")).unwrap();
        let first = controller.events().await;
        assert!(first.is_ok(), "first events() should return Ok");
        let second = controller.events().await;
        assert!(second.is_err(), "second events() should return Err");
    }

    // --- update_state_from_event tests for loop-playlist ---

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_inf() {
        let state = Arc::new(RwLock::new(MpvState::default()));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::String("inf".to_string()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(s.loop_playlist);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_force() {
        let state = Arc::new(RwLock::new(MpvState::default()));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::String("force".to_string()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(s.loop_playlist);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_true() {
        let state = Arc::new(RwLock::new(MpvState::default()));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::Bool(true),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(s.loop_playlist);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_false() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_playlist: true,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::Bool(false),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_playlist);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_string_no() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_playlist: true,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::String("no".to_string()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_playlist);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_unrecognized_no_change() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_playlist: false,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::String("weird".to_string()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_playlist); // unchanged
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_playlist_number_no_change() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_playlist: false,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-playlist".to_string(),
            data: serde_json::Value::Number(1.into()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_playlist); // unchanged
    }

    // --- update_state_from_event tests for loop-file ---

    #[tokio::test]
    async fn test_update_state_from_event_loop_file_inf() {
        let state = Arc::new(RwLock::new(MpvState::default()));
        let event = MpvEvent::PropertyChange {
            name: "loop-file".to_string(),
            data: serde_json::Value::String("inf".to_string()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(s.loop_file);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_file_true() {
        let state = Arc::new(RwLock::new(MpvState::default()));
        let event = MpvEvent::PropertyChange {
            name: "loop-file".to_string(),
            data: serde_json::Value::Bool(true),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(s.loop_file);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_file_false() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_file: true,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-file".to_string(),
            data: serde_json::Value::Bool(false),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_file);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_file_string_no() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_file: true,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-file".to_string(),
            data: serde_json::Value::String("no".to_string()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_file);
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_file_unrecognized_no_change() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_file: false,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-file".to_string(),
            data: serde_json::Value::String("force".to_string()), // loop-file doesn't accept "force"
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_file); // unchanged
    }

    #[tokio::test]
    async fn test_update_state_from_event_loop_file_number_no_change() {
        let state = Arc::new(RwLock::new(MpvState {
            loop_file: false,
            ..Default::default()
        }));
        let event = MpvEvent::PropertyChange {
            name: "loop-file".to_string(),
            data: serde_json::Value::Number(1.into()),
        };
        MpvController::update_state_from_event(&event, &state).await;
        let s = state.read().await;
        assert!(!s.loop_file); // unchanged
    }
}
