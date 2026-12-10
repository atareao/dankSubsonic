use crate::cache::CoverCache;
use crate::mpris::{MediaPlayer2Impl, PlayerImpl, PlaylistsImpl, TrackListImpl};
use crate::mpv::MpvController;
use crate::queue::sync::QueueSync;
use crate::subsonic::client::SubsonicClient;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Shared application state for HTTP handlers
#[derive(Clone)]
pub struct AppState {
    /// Subsonic API client
    pub subsonic: Arc<SubsonicClient>,
    /// MPV controller
    pub mpv: Arc<MpvController>,
    /// Cover art cache
    pub cover_cache: Arc<CoverCache>,
    /// Queue synchronization
    pub queue_sync: Arc<QueueSync>,
    /// MPRIS MediaPlayer2 (retenido para mantener el objeto D-Bus vivo)
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub mpris_media_player2: Arc<MediaPlayer2Impl>,
    /// MPRIS Player
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub mpris_player: Arc<PlayerImpl>,
    /// MPRIS TrackList
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub mpris_tracklist: Arc<TrackListImpl>,
    /// MPRIS Playlists
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub mpris_playlists: Arc<PlaylistsImpl>,
    /// Daemon status
    pub status: Arc<RwLock<DaemonStatus>>,
}

/// Current daemon status
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonStatus {
    pub connected: bool,
    pub server_url: String,
    pub current_track: Option<CurrentTrackInfo>,
    pub queue_length: usize,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub volume: f64,
    pub is_playing: bool,
    pub shuffle: bool,
    pub loop_mode: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(Default)]
pub struct CurrentTrackInfo {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_art_id: Option<String>,
    pub duration_ms: i64,
}

/// Derives playback state from the real mpv state.
///
/// Single source of truth: playing only when not paused, not idle, and a known
/// duration (> 0.0 seconds) is available.
pub fn derive_is_playing(paused: bool, idle: bool, duration_s: f64) -> bool {
    !paused && !idle && duration_s > 0.0
}

/// Merge live mpv state into a cached daemon status snapshot.
pub fn merge_status(status: &DaemonStatus, mpv: &crate::mpv::controller::MpvState) -> DaemonStatus {
    let mut merged = status.clone();
    merged.position_ms = (mpv.position * 1000.0) as i64;
    merged.duration_ms = (mpv.duration * 1000.0) as i64;
    merged.is_playing = derive_is_playing(mpv.paused, mpv.idle, mpv.duration);
    merged.volume = mpv.volume;
    merged.shuffle = mpv.shuffle;
    merged.loop_mode =
        crate::mpv::events::derive_loop_status(mpv.loop_file, mpv.loop_playlist).to_string();
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpv::controller::MpvState;

    #[test]
    fn test_merge_status_applies_mpv_state() {
        let status = DaemonStatus {
            connected: false,
            server_url: String::new(),
            current_track: None,
            queue_length: 0,
            position_ms: 0,
            duration_ms: 0,
            volume: 100.0,
            is_playing: false,
            shuffle: false,
            loop_mode: "None".to_string(),
        };
        let state = MpvState {
            position: 1.5,
            duration: 2.0,
            paused: false,
            volume: 50.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert_eq!(merged.position_ms, 1500);
        assert_eq!(merged.duration_ms, 2000);
        assert!(merged.is_playing);
    }

    #[test]
    fn test_merge_status_idle_when_no_duration() {
        let status = DaemonStatus {
            is_playing: true,
            ..Default::default()
        };
        let state = MpvState {
            position: 0.0,
            duration: 0.0,
            paused: false,
            volume: 100.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: -1,
            idle: true,
        };
        let merged = merge_status(&status, &state);
        assert!(!merged.is_playing);
    }

    // --- derive_is_playing (single source of truth) ---

    #[test]
    fn derive_is_playing_true_when_playing_normally() {
        // (a) reproduciendo normal
        assert!(derive_is_playing(false, false, 120.5));
    }

    #[test]
    fn derive_is_playing_false_when_paused_with_known_duration() {
        // (b) pausa con duración conocida
        assert!(!derive_is_playing(true, false, 120.5));
    }

    #[test]
    fn derive_is_playing_false_when_idle_active() {
        // (c) idle activo
        assert!(!derive_is_playing(false, true, 120.5));
    }

    #[test]
    fn derive_is_playing_false_when_duration_unknown() {
        // (d) duración desconocida (0)
        assert!(!derive_is_playing(false, false, 0.0));
    }

    #[test]
    fn derive_is_playing_false_on_unpause_before_duration_then_true_when_known() {
        // (e) unpause llega antes de conocer la duración (no debe parpadear)
        assert!(!derive_is_playing(false, false, 0.0));
        // y cuando llega la duración conocida, pasa a true de forma estable
        assert!(derive_is_playing(false, false, 200.0));
    }

    #[test]
    fn derive_is_playing_false_when_idle_even_if_not_paused_with_duration() {
        // idle prevalece aunque no esté paused y haya duración
        assert!(!derive_is_playing(false, true, 95.0));
    }

    // --- merge_status aplica la misma regla con MpvState (f) ---

    #[test]
    fn merge_status_reports_not_playing_when_mpv_is_idle() {
        let status = DaemonStatus {
            is_playing: true, // stale previous value
            ..Default::default()
        };
        let state = MpvState {
            position: 5.0,
            duration: 30.0,
            paused: false,
            volume: 100.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: 0,
            idle: true,
        };
        let merged = merge_status(&status, &state);
        assert!(!merged.is_playing);
        assert_eq!(merged.position_ms, 5000);
        assert_eq!(merged.duration_ms, 30000);
    }

    #[test]
    fn merge_status_reports_not_playing_when_paused() {
        let status = DaemonStatus {
            is_playing: true,
            ..Default::default()
        };
        let state = MpvState {
            position: 5.0,
            duration: 30.0,
            paused: true,
            volume: 100.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert!(!merged.is_playing);
    }

    #[test]
    fn merge_status_reports_not_playing_when_duration_unknown() {
        let status = DaemonStatus {
            is_playing: true,
            ..Default::default()
        };
        let state = MpvState {
            position: 0.0,
            duration: 0.0,
            paused: false,
            volume: 100.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert!(!merged.is_playing);
    }

    #[test]
    fn merge_status_merges_volume_shuffle_and_loop_mode() {
        let status = DaemonStatus {
            volume: 100.0,
            shuffle: false,
            loop_mode: "None".to_string(),
            ..Default::default()
        };
        let state = MpvState {
            position: 1.0,
            duration: 10.0,
            paused: false,
            volume: 42.0,
            loop_playlist: true,
            loop_file: false,
            shuffle: true,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert_eq!(merged.volume, 42.0);
        assert!(merged.shuffle);
        assert_eq!(merged.loop_mode, "Playlist");
        assert!(merged.is_playing);
    }

    #[test]
    fn merge_status_maps_loop_playlist_false_to_none() {
        let status = DaemonStatus {
            loop_mode: "Playlist".to_string(),
            ..Default::default()
        };
        let state = MpvState {
            position: 0.0,
            duration: 10.0,
            paused: true,
            volume: 55.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert_eq!(merged.loop_mode, "None");
        assert!(!merged.is_playing);
    }

    #[test]
    fn merge_status_does_not_leave_volume_shuffle_stale_when_idle() {
        let status = DaemonStatus {
            volume: 100.0,
            shuffle: false,
            is_playing: true,
            ..Default::default()
        };
        let state = MpvState {
            position: 0.0,
            duration: 0.0,
            paused: false,
            volume: 10.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: true,
            playlist_pos: 0,
            idle: true,
        };
        let merged = merge_status(&status, &state);
        assert_eq!(merged.volume, 10.0);
        assert!(merged.shuffle);
        assert!(!merged.is_playing);
    }

    // --- merge_status loop_mode tests with loop_file ---

    #[test]
    fn merge_status_loop_mode_track_when_loop_file_true() {
        let status = DaemonStatus {
            loop_mode: "None".to_string(),
            ..Default::default()
        };
        let state = MpvState {
            position: 0.0,
            duration: 10.0,
            paused: false,
            volume: 100.0,
            loop_playlist: false,
            loop_file: true,
            shuffle: false,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert_eq!(merged.loop_mode, "Track");
    }

    #[test]
    fn merge_status_loop_mode_track_when_both_true() {
        let status = DaemonStatus {
            loop_mode: "None".to_string(),
            ..Default::default()
        };
        let state = MpvState {
            position: 0.0,
            duration: 10.0,
            paused: false,
            volume: 100.0,
            loop_playlist: true,
            loop_file: true,
            shuffle: false,
            playlist_pos: 0,
            idle: false,
        };
        let merged = merge_status(&status, &state);
        assert_eq!(merged.loop_mode, "Track"); // loop_file takes precedence
    }
}
