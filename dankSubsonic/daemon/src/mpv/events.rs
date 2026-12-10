use serde::{Deserialize, Serialize};

/// MPV event types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event")]
pub enum MpvEvent {
    #[serde(rename = "property-change")]
    PropertyChange {
        name: String,
        data: serde_json::Value,
    },
    #[serde(rename = "log-message")]
    LogMessage {
        prefix: String,
        level: String,
        text: String,
    },
    #[serde(rename = "client-message")]
    ClientMessage { args: Vec<String> },
    #[serde(rename = "start-file")]
    StartFile,
    #[serde(rename = "end-file")]
    EndFile {
        reason: EndFileReason,
        error: Option<String>,
    },
    #[serde(rename = "file-loaded")]
    FileLoaded,
    #[serde(rename = "tracks-changed")]
    TracksChanged,
    #[serde(rename = "track-switched")]
    TrackSwitched,
    #[serde(rename = "idle")]
    Idle { idle: bool },
    #[serde(rename = "pause")]
    Pause { pause: bool },
    #[serde(rename = "unpause")]
    Unpause,
    #[serde(rename = "tick")]
    Tick,
    #[serde(rename = "shutdown")]
    Shutdown,
    #[serde(other)]
    Other,
}

/// End file reason
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EndFileReason {
    Eof,
    Stop,
    Quit,
    Error,
    Redirect,
    Unknown,
}

/// MPV command response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MpvResponse {
    pub error: String,
    #[serde(default)]
    pub data: serde_json::Value,
    #[serde(default)]
    pub request_id: Option<u64>,
}

/// MPV command to send
#[derive(Debug, Clone, Serialize)]
pub struct MpvCommand {
    pub command: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<u64>,
}

// Builders de comandos MPV; API conservada para uso externo.
#[allow(dead_code)]
impl MpvCommand {
    pub fn new(command: Vec<serde_json::Value>) -> Self {
        Self {
            command,
            request_id: None,
        }
    }

    pub fn with_id(mut self, id: u64) -> Self {
        self.request_id = Some(id);
        self
    }

    /// loadfile command
    pub fn loadfile(url: &str, mode: &str) -> Self {
        Self::new(vec!["loadfile".into(), url.into(), mode.into()])
    }

    /// loadfile append-play
    pub fn loadfile_append(url: &str) -> Self {
        Self::loadfile(url, "append-play")
    }

    /// loadfile replace
    pub fn loadfile_replace(url: &str) -> Self {
        Self::loadfile(url, "replace")
    }

    /// set_property command
    pub fn set_property(name: &str, value: serde_json::Value) -> Self {
        Self::new(vec!["set_property".into(), name.into(), value])
    }

    /// set pause
    pub fn set_pause(pause: bool) -> Self {
        Self::set_property("pause", pause.into())
    }

    /// set volume (0-100)
    pub fn set_volume(volume: f64) -> Self {
        Self::set_property("volume", volume.into())
    }

    /// seek command (relative seconds)
    pub fn seek(seconds: f64, mode: &str) -> Self {
        Self::new(vec!["seek".into(), seconds.into(), mode.into()])
    }

    /// seek relative
    pub fn seek_relative(seconds: f64) -> Self {
        Self::seek(seconds, "relative")
    }

    /// seek absolute (percentage)
    pub fn seek_absolute(percent: f64) -> Self {
        Self::seek(percent, "absolute-percent")
    }

    /// seek absolute by seconds
    pub fn seek_absolute_seconds(seconds: f64) -> Self {
        Self::seek(seconds, "absolute+exact")
    }

    /// get_property command
    pub fn get_property(name: &str) -> Self {
        Self::new(vec!["get_property".into(), name.into()])
    }

    /// observe_property command
    pub fn observe_property(id: u32, name: &str) -> Self {
        Self::new(vec!["observe_property".into(), id.into(), name.into()])
    }

    /// unobserve_property command
    pub fn unobserve_property(id: u32) -> Self {
        Self::new(vec!["unobserve_property".into(), id.into()])
    }

    /// playlist-next
    pub fn playlist_next() -> Self {
        Self::new(vec!["playlist-next".into()])
    }

    /// playlist-play-index <index>
    pub fn playlist_play_index(index: usize) -> Self {
        Self::new(vec!["playlist-play-index".into(), index.into()])
    }

    /// playlist-prev
    pub fn playlist_prev() -> Self {
        Self::new(vec!["playlist-prev".into()])
    }

    /// playlist-remove
    pub fn playlist_remove(index: i32) -> Self {
        Self::new(vec!["playlist-remove".into(), index.into()])
    }

    /// playlist-move <from> <to>
    pub fn playlist_move(from: usize, to: usize) -> Self {
        Self::new(vec!["playlist-move".into(), from.into(), to.into()])
    }

    /// playlist-clear
    pub fn playlist_clear() -> Self {
        Self::new(vec!["playlist-clear".into()])
    }

    /// get playlist
    pub fn get_playlist() -> Self {
        Self::get_property("playlist")
    }

    /// get current playlist position
    pub fn get_playlist_pos() -> Self {
        Self::get_property("playlist-pos-1")
    }

    /// get duration
    pub fn get_duration() -> Self {
        Self::get_property("duration")
    }

    /// get time-pos
    pub fn get_time_pos() -> Self {
        Self::get_property("time-pos")
    }

    /// get pause state
    pub fn get_pause() -> Self {
        Self::get_property("pause")
    }

    /// get volume
    pub fn get_volume() -> Self {
        Self::get_property("volume")
    }

    /// get loop-file status (Track loop)
    pub fn get_loop_file() -> Self {
        Self::get_property("loop-file")
    }

    /// set loop-file (Track loop)
    pub fn set_loop_file(loop_file: bool) -> Self {
        Self::set_property("loop-file", loop_file.into())
    }

    /// get loop-playlist status (Playlist loop)
    pub fn get_loop_playlist() -> Self {
        Self::get_property("loop-playlist")
    }

    /// set loop-playlist (Playlist loop)
    pub fn set_loop_playlist(loop_playlist: bool) -> Self {
        Self::set_property("loop-playlist", loop_playlist.into())
    }

    /// get shuffle
    pub fn get_shuffle() -> Self {
        Self::get_property("shuffle")
    }

    /// set shuffle
    pub fn set_shuffle(shuffle: bool) -> Self {
        Self::set_property("shuffle", shuffle.into())
    }
}

/// Parse a line from MPV IPC socket
#[cfg(test)]
fn parse_mpv_line(line: &str) -> anyhow::Result<MpvEvent> {
    let event: MpvEvent = serde_json::from_str(line)?;
    Ok(event)
}

/// Interprets the value of mpv's `loop-playlist` or `loop-file` property (bool or choice) as on/off.
///
/// Both properties accept `false`/`"no"` for off and `true`/`"inf"` for on.
/// Additionally, `loop-playlist` accepts `"force"`/`"yes"` for on, but `loop-file` does not.
///
/// Returns `Some(true)` for enabled, `Some(false)` for disabled, `None` for unrecognized values.
pub fn loop_property_enabled(data: &serde_json::Value, allow_force: bool) -> Option<bool> {
    match data {
        serde_json::Value::Bool(b) => Some(*b),
        serde_json::Value::String(s) => match s.as_str() {
            "inf" => Some(true),
            "force" | "yes" if allow_force => Some(true),
            "no" | "" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// Derives the MPRIS `LoopStatus` from mpv's `loop-file` and `loop-playlist` properties.
///
/// Precedence: `loop_file` (Track loop) takes precedence over `loop_playlist` (Playlist loop).
/// - `loop_file=true` → `"Track"`
/// - `loop_file=false, loop_playlist=true` → `"Playlist"`
/// - `loop_file=false, loop_playlist=false` → `"None"`
pub fn derive_loop_status(loop_file: bool, loop_playlist: bool) -> &'static str {
    if loop_file {
        "Track"
    } else if loop_playlist {
        "Playlist"
    } else {
        "None"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_property_change() {
        let line = r#"{"event":"property-change","name":"time-pos","data":123.45}"#;
        let event = parse_mpv_line(line).unwrap();
        match event {
            MpvEvent::PropertyChange { name, data } => {
                assert_eq!(name, "time-pos");
                assert_eq!(data.as_f64(), Some(123.45));
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_parse_end_file() {
        let line = r#"{"event":"end-file","reason":"eof","error":null}"#;
        let event = parse_mpv_line(line).unwrap();
        match event {
            MpvEvent::EndFile { reason, error } => {
                assert!(matches!(reason, EndFileReason::Eof));
                assert!(error.is_none());
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_parse_pause() {
        let line = r#"{"event":"pause","pause":true}"#;
        let event = parse_mpv_line(line).unwrap();
        match event {
            MpvEvent::Pause { pause } => assert!(pause),
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_commands() {
        let cmd = MpvCommand::loadfile_append("http://example.com/song.mp3");
        assert_eq!(cmd.command[0], "loadfile");
        assert_eq!(cmd.command[1], "http://example.com/song.mp3");
        assert_eq!(cmd.command[2], "append-play");

        let cmd = MpvCommand::set_pause(true);
        assert_eq!(cmd.command[0], "set_property");
        assert_eq!(cmd.command[1], "pause");
        assert_eq!(cmd.command[2], true);

        let cmd = MpvCommand::seek_relative(10.0);
        assert_eq!(cmd.command[0], "seek");
        assert_eq!(cmd.command[1], 10.0);
        assert_eq!(cmd.command[2], "relative");
    }

    #[test]
    fn test_seek_absolute_seconds_command() {
        let cmd = MpvCommand::seek_absolute_seconds(12.5);
        assert_eq!(cmd.command[0], "seek");
        assert_eq!(cmd.command[1], 12.5);
        assert_eq!(cmd.command[2], "absolute+exact");
    }

    #[test]
    fn test_playlist_play_index_command() {
        let cmd = MpvCommand::playlist_play_index(2);
        assert_eq!(cmd.command[0], "playlist-play-index");
        assert_eq!(cmd.command[1], 2);
    }

    #[test]
    fn test_playlist_move_command() {
        let cmd = MpvCommand::playlist_move(1, 3);
        assert_eq!(cmd.command[0], "playlist-move");
        assert_eq!(cmd.command[1], 1);
        assert_eq!(cmd.command[2], 3);
    }

    // --- loop_property_enabled helper tests (renamed from loop_playlist_enabled) ---

    #[test]
    fn loop_property_enabled_bool_true() {
        let data = serde_json::Value::Bool(true);
        assert_eq!(loop_property_enabled(&data, true), Some(true));
        assert_eq!(loop_property_enabled(&data, false), Some(true));
    }

    #[test]
    fn loop_property_enabled_bool_false() {
        let data = serde_json::Value::Bool(false);
        assert_eq!(loop_property_enabled(&data, true), Some(false));
        assert_eq!(loop_property_enabled(&data, false), Some(false));
    }

    #[test]
    fn loop_property_enabled_string_no() {
        let data = serde_json::Value::String("no".to_string());
        assert_eq!(loop_property_enabled(&data, true), Some(false));
        assert_eq!(loop_property_enabled(&data, false), Some(false));
    }

    #[test]
    fn loop_property_enabled_string_inf() {
        let data = serde_json::Value::String("inf".to_string());
        assert_eq!(loop_property_enabled(&data, true), Some(true));
        assert_eq!(loop_property_enabled(&data, false), Some(true));
    }

    #[test]
    fn loop_property_enabled_string_force() {
        let data = serde_json::Value::String("force".to_string());
        assert_eq!(loop_property_enabled(&data, true), Some(true)); // allowed for loop-playlist
        assert_eq!(loop_property_enabled(&data, false), None); // not allowed for loop-file
    }

    #[test]
    fn loop_property_enabled_string_yes() {
        let data = serde_json::Value::String("yes".to_string());
        assert_eq!(loop_property_enabled(&data, true), Some(true)); // allowed for loop-playlist
        assert_eq!(loop_property_enabled(&data, false), None); // not allowed for loop-file
    }

    #[test]
    fn loop_property_enabled_string_empty() {
        let data = serde_json::Value::String("".to_string());
        assert_eq!(loop_property_enabled(&data, true), Some(false));
        assert_eq!(loop_property_enabled(&data, false), Some(false));
    }

    #[test]
    fn loop_property_enabled_unrecognized_string() {
        let data = serde_json::Value::String("weird".to_string());
        assert_eq!(loop_property_enabled(&data, true), None);
        assert_eq!(loop_property_enabled(&data, false), None);
    }

    #[test]
    fn loop_property_enabled_number() {
        let data = serde_json::Value::Number(1.into());
        assert_eq!(loop_property_enabled(&data, true), None);
        assert_eq!(loop_property_enabled(&data, false), None);
    }

    // --- derive_loop_status tests ---

    #[test]
    fn derive_loop_status_track_only() {
        assert_eq!(derive_loop_status(true, false), "Track");
    }

    #[test]
    fn derive_loop_status_playlist_only() {
        assert_eq!(derive_loop_status(false, true), "Playlist");
    }

    #[test]
    fn derive_loop_status_both_track_wins() {
        assert_eq!(derive_loop_status(true, true), "Track");
    }

    #[test]
    fn derive_loop_status_none() {
        assert_eq!(derive_loop_status(false, false), "None");
    }

    // --- MpvCommand loop-file / loop-playlist tests ---

    #[test]
    fn test_set_loop_file_command() {
        let cmd = MpvCommand::set_loop_file(true);
        assert_eq!(cmd.command[0], "set_property");
        assert_eq!(cmd.command[1], "loop-file");
        assert_eq!(cmd.command[2], true);

        let cmd = MpvCommand::set_loop_file(false);
        assert_eq!(cmd.command[2], false);
    }

    #[test]
    fn test_get_loop_file_command() {
        let cmd = MpvCommand::get_loop_file();
        assert_eq!(cmd.command[0], "get_property");
        assert_eq!(cmd.command[1], "loop-file");
    }

    #[test]
    fn test_set_loop_playlist_command() {
        let cmd = MpvCommand::set_loop_playlist(true);
        assert_eq!(cmd.command[0], "set_property");
        assert_eq!(cmd.command[1], "loop-playlist");
        assert_eq!(cmd.command[2], true);
    }

    #[test]
    fn test_get_loop_playlist_command() {
        let cmd = MpvCommand::get_loop_playlist();
        assert_eq!(cmd.command[0], "get_property");
        assert_eq!(cmd.command[1], "loop-playlist");
    }
}
