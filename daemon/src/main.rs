use crate::cache::CoverCache;
use crate::config::{parse_config_arg, Config};
use crate::http::router;
use crate::http::state::{derive_is_playing, AppState, DaemonStatus};
use crate::mpris::{MediaPlayer2Impl, PlayerImpl, PlaylistsImpl, TrackListImpl};
use crate::mpv::MpvController;
use crate::queue::sync::QueueSync;
use crate::subsonic::create_client;
use anyhow::{Context, Result};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tracing::{error, info, warn};
use zbus::connection::Builder as ConnectionBuilder;

mod cache;
mod config;
mod http;
mod image_mime;
mod mpris;
mod mpv;
mod queue;
mod subsonic;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    let filter =
        std::env::var("RUST_LOG").unwrap_or_else(|_| "info,dank_subsonic_daemon=debug".to_string());
    tracing_subscriber::fmt().with_env_filter(filter).init();

    info!("Starting Dank Subsonic Daemon");

    // Load configuration (admite --config <path>)
    let explicit = parse_config_arg(std::env::args());
    let config = Config::load_with(explicit).context("Failed to load config")?;
    config.validate().context("Invalid configuration")?;

    info!(
        "Configuration loaded: server={}, port={}",
        config.server_url, config.port
    );

    // Create Subsonic client
    let subsonic =
        Arc::new(create_client(config.clone()).context("Failed to create Subsonic client")?);

    // Test connection
    match subsonic.ping().await {
        Ok(_) => info!("Successfully connected to Subsonic server"),
        Err(e) => warn!("Failed to ping Subsonic server: {}", e),
    }

    // Create MPRIS implementations
    let mpris_media_player2 = Arc::new(MediaPlayer2Impl::new());
    let mpris_player = Arc::new(PlayerImpl::new());
    let mpris_tracklist = Arc::new(TrackListImpl::new());
    let mpris_playlists = Arc::new(PlaylistsImpl::new());

    // Create cover cache
    let cover_cache = Arc::new(CoverCache::new(&config).context("Failed to create cover cache")?);

    // Create mpv controller
    let mpv_socket = config.mpv_socket_path();
    let mpv = Arc::new(
        MpvController::new(mpv_socket.clone()).context("Failed to create mpv controller")?,
    );

    // Ensure mpv is running and connected (best effort)
    if let Err(e) = mpv.ensure_running_and_connected().await {
        warn!("mpv not available: {}", e);
    }

    // Create queue sync
    let queue_sync = Arc::new(QueueSync::new(
        subsonic.clone(),
        mpv.clone(),
        mpris_player.clone(),
        mpris_tracklist.clone(),
    ));

    // Initialize queue from Subsonic
    if let Err(e) = queue_sync.initialize().await {
        warn!("Failed to initialize queue: {}", e);
    }

    // Create shared state
    let status = Arc::new(RwLock::new(DaemonStatus {
        connected: true,
        server_url: config.server_url.clone(),
        current_track: None,
        queue_length: 0,
        position_ms: 0,
        duration_ms: 0,
        volume: 100.0,
        is_playing: false,
        shuffle: false,
        loop_mode: "None".to_string(),
    }));

    let app_state = AppState {
        subsonic,
        mpv: mpv.clone(),
        cover_cache: cover_cache.clone(),
        queue_sync: queue_sync.clone(),
        mpris_media_player2: mpris_media_player2.clone(),
        mpris_player: mpris_player.clone(),
        mpris_tracklist: mpris_tracklist.clone(),
        mpris_playlists: mpris_playlists.clone(),
        status: status.clone(),
    };

    // Start mpv event handler
    let mpv_event_handle = start_mpv_event_handler(
        mpv.clone(),
        mpris_player.clone(),
        mpris_tracklist.clone(),
        queue_sync.clone(),
        status.clone(),
        cover_cache.clone(),
    );

    // Set up MPRIS callbacks
    setup_mpris_callbacks(
        &mpris_media_player2,
        &mpris_player,
        &mpris_tracklist,
        mpv.clone(),
        queue_sync.clone(),
    );

    // Build and register MPRIS on session bus
    let connection = ConnectionBuilder::session()
        .name("org.mpris.MediaPlayer2.danksubsonic")
        .serve_at("/org/mpris/MediaPlayer2", (*mpris_media_player2).clone())
        .serve_at("/org/mpris/MediaPlayer2", (*mpris_player).clone())
        .serve_at("/org/mpris/MediaPlayer2", (*mpris_tracklist).clone())
        .serve_at("/org/mpris/MediaPlayer2", (*mpris_playlists).clone())
        .build()
        .await
        .context("Failed to build D-Bus connection")?;

    mpris_player.set_signal_emitter(zbus::object_server::SignalEmitter::from_parts(
        connection.clone(),
        zbus::ObjectPath::from_static_str_unchecked(crate::mpris::player::MPRIS_OBJECT_PATH),
    ));

    info!("MPRIS interfaces registered on session bus as org.mpris.MediaPlayer2.danksubsonic");

    // Keep the D-Bus connection alive for the lifetime of the process.
    let connection_handle: JoinHandle<()> = tokio::spawn(async move {
        let _conn = connection;
        std::future::pending::<()>().await;
    });

    // Start HTTP server
    let addr = SocketAddr::from(([127, 0, 0, 1], config.port));
    let app = router().with_state(app_state);

    info!("Starting HTTP server on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .context("Failed to bind HTTP listener")?;
    let server_handle = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            error!("HTTP server error: {}", e);
        }
    });

    // Wait for shutdown signal
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("Shutdown signal received");
        }
        _ = server_handle => {
            error!("HTTP server stopped unexpectedly");
        }
        _ = connection_handle => {
            error!("D-Bus connection stopped unexpectedly");
        }
        _ = mpv_event_handle => {
            warn!("mpv event handler stopped; continuing without mpv events");
            // keep running; mpv can be started later
            std::future::pending::<()>().await;
        }
    }

    info!("Dank Subsonic Daemon shutting down");
    mpv.shutdown().await;
    Ok(())
}

/// Start mpv event handler loop
fn start_mpv_event_handler(
    mpv: Arc<MpvController>,
    mpris_player: Arc<PlayerImpl>,
    mpris_tracklist: Arc<TrackListImpl>,
    queue_sync: Arc<QueueSync>,
    status: Arc<RwLock<DaemonStatus>>,
    cover_cache: Arc<CoverCache>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        info!("Starting mpv event handler");

        let mut event_stream = match mpv.events().await {
            Ok(stream) => stream,
            Err(e) => {
                error!("Failed to get mpv event stream: {}", e);
                return;
            }
        };

        while let Some(event) = event_stream.recv().await {
            handle_mpv_event(
                event,
                &mpv,
                &mpris_player,
                &mpris_tracklist,
                &queue_sync,
                &status,
                &cover_cache,
            )
            .await;
        }

        warn!("mpv event stream ended");
    })
}

/// Handle mpv events and sync to MPRIS/queue
async fn handle_mpv_event(
    event: crate::mpv::events::MpvEvent,
    mpv: &Arc<MpvController>,
    mpris_player: &Arc<PlayerImpl>,
    _mpris_tracklist: &Arc<TrackListImpl>,
    queue_sync: &Arc<QueueSync>,
    status: &Arc<RwLock<DaemonStatus>>,
    _cover_cache: &Arc<CoverCache>,
) {
    use crate::mpv::events::MpvEvent;

    match event {
        MpvEvent::PropertyChange { name, data } => match name.as_str() {
            "time-pos" => {
                if let Some(pos) = data.as_f64() {
                    let mut status_guard = status.write().await;
                    status_guard.position_ms = (pos * 1000.0) as i64;
                    // MPRIS Position is in microseconds.
                    mpris_player.set_position_us(position_us(pos)).await;
                }
            }
            "duration" => {
                if let Some(dur) = data.as_f64() {
                    status.write().await.duration_ms = (dur * 1000.0) as i64;
                    // The duration is now known: re-derive is_playing (fixes the
                    // unpause-before-duration stall) and keep MPRIS in sync.
                    let mpv_state = mpv.get_state().await;
                    apply_playback_state(status, mpris_player, &mpv_state, false).await;
                }
            }
            "pause" => {
                if let Some(paused) = data.as_bool() {
                    // The "pause" event only carries `paused`; read `idle` and the
                    // known duration from the shared state (MpvState / DaemonStatus).
                    let mut mpv_state = mpv.get_state().await;
                    mpv_state.paused = paused;
                    apply_playback_state(status, mpris_player, &mpv_state, false).await;
                }
            }
            "volume" => {
                if let Some(vol) = data.as_f64() {
                    status.write().await.volume = vol;
                    mpris_player.set_volume_value(vol / 100.0).await;
                }
            }
            "shuffle" => {
                if let Some(MprisUpdate::Shuffle(enabled)) =
                    mpris_update_for_mpv_event(&name, &data)
                {
                    status.write().await.shuffle = enabled;
                    mpris_player.set_shuffle_value(enabled).await;
                }
            }
            "loop-file" | "loop-playlist" => {
                if let Some(MprisUpdate::RecomputeLoopStatus) =
                    mpris_update_for_mpv_event(&name, &data)
                {
                    let st = mpv.get_state().await;
                    let mode =
                        crate::mpv::events::derive_loop_status(st.loop_file, st.loop_playlist);
                    status.write().await.loop_mode = mode.to_string();
                    mpris_player.set_loop_status_value(mode).await;
                }
            }
            "playlist-pos-1" => {
                // Check if we should recompute playback status (valid position >= 1)
                let should_recompute = matches!(
                    mpris_update_for_mpv_event(&name, &data),
                    Some(MprisUpdate::RecomputePlaybackStatus)
                );

                if let Some(pos) = data.as_i64().filter(|p| *p >= 1) {
                    if let Some(idx) = zero_based_playlist_pos(pos) {
                        if queue_sync.set_index(idx as i64).await {
                            if let Some(info) = queue_sync.on_track_started().await {
                                let mut status_guard = status.write().await;
                                status_guard.duration_ms = info.duration_ms;
                                status_guard.current_track = Some(info);
                            }
                        }
                    }
                }

                // After updating track/duration, re-derive is_playing and sync MPRIS if needed
                if should_recompute {
                    let mpv_state = mpv.get_state().await;
                    apply_playback_state(status, mpris_player, &mpv_state, false).await;
                }
            }
            "idle-active" => {
                if let Some(idle) = data.as_bool() {
                    // Re-derive from real state; idle==false must not force playing.
                    let mut mpv_state = mpv.get_state().await;
                    mpv_state.idle = idle;
                    apply_playback_state(status, mpris_player, &mpv_state, idle).await;
                }
            }
            _ => {}
        },
        MpvEvent::EndFile { reason, .. } => {
            info!("Track ended ({:?})", reason);
        }
        MpvEvent::StartFile => {
            info!("New track started");
            if let Some(info) = queue_sync.on_track_started().await {
                // Read paused/idle from the shared MpvState; derive via the single rule (no forced true).
                let mpv_state = mpv.get_state().await;
                {
                    let mut status_guard = status.write().await;
                    status_guard.current_track = Some(info.clone());
                    status_guard.duration_ms = info.duration_ms;
                }
                // Re-derive and sync MPRIS using the shared real state.
                apply_playback_state(status, mpris_player, &mpv_state, false).await;
            }
        }
        MpvEvent::Idle { idle: true } => {
            let mpv_state = mpv.get_state().await;
            apply_playback_state(status, mpris_player, &mpv_state, true).await;
        }
        MpvEvent::Idle { idle: false } => {
            // Re-derive (no forced playing) so MPRIS stays consistent.
            let mpv_state = mpv.get_state().await;
            apply_playback_state(status, mpris_player, &mpv_state, false).await;
        }
        _ => {}
    }
}

/// Known duration in seconds: prefer the live mpv value, fall back to the
/// cached daemon status when mpv has not reported one yet.
fn known_duration_s(mpv_state: &crate::mpv::controller::MpvState, status: &DaemonStatus) -> f64 {
    if mpv_state.duration > 0.0 {
        mpv_state.duration
    } else {
        status.duration_ms as f64 / 1000.0
    }
}

/// MPRIS playback status label for a derived playback state.
fn playback_status_label(is_playing: bool, idle: bool) -> &'static str {
    if is_playing {
        "Playing"
    } else if idle {
        "Stopped"
    } else {
        "Paused"
    }
}

/// Derive `is_playing` from the real mpv state, falling back to the cached
/// daemon status duration when mpv has not reported one yet.
fn derive_from_state(mpv_state: &crate::mpv::controller::MpvState, status: &DaemonStatus) -> bool {
    derive_is_playing(
        mpv_state.paused,
        mpv_state.idle,
        known_duration_s(mpv_state, status),
    )
}

/// Apply a derived playback state to `DaemonStatus` and MPRIS.
///
/// Takes the live mpv state by value, updates `is_playing` (and optionally
/// clears `current_track`), releases the status guard, and only then awaits the
/// MPRIS update (never hold the `status` lock across an await).
async fn apply_playback_state(
    status: &Arc<RwLock<DaemonStatus>>,
    mpris_player: &Arc<PlayerImpl>,
    mpv_state: &crate::mpv::controller::MpvState,
    clear_track: bool,
) {
    let label = {
        let mut status_guard = status.write().await;
        let is_playing = derive_from_state(mpv_state, &status_guard);
        status_guard.is_playing = is_playing;
        if clear_track {
            status_guard.current_track = None;
        }
        playback_status_label(is_playing, mpv_state.idle)
    };
    mpris_player.set_playback_status(label).await;
}

/// Set up MPRIS callbacks to control mpv and queue
/// Convert seconds (mpv) to microseconds (MPRIS Position).
pub(crate) fn position_us(seconds: f64) -> i64 {
    (seconds * 1_000_000.0) as i64
}

/// Convert the 1-based `playlist-pos-1` value to a 0-based index.
/// Returns `None` when there is no playlist position (0 or negative).
pub(crate) fn zero_based_playlist_pos(one_based: i64) -> Option<usize> {
    if one_based >= 1 {
        Some((one_based - 1) as usize)
    } else {
        None
    }
}

/// MPRIS update derived from an mpv property-change event.
#[derive(Debug, PartialEq)]
enum MprisUpdate {
    Shuffle(bool),
    RecomputeLoopStatus,
    RecomputePlaybackStatus,
}

/// Pure mapping from an mpv property-change event to an MPRIS update.
///
/// Returns `Some(MprisUpdate)` for `shuffle` with a boolean value, or for
/// `loop-file`/`loop-playlist` with a recognized value (triggers recomputation),
/// or for `playlist-pos-1` with a valid position (>= 1), `None` otherwise.
fn mpris_update_for_mpv_event(name: &str, data: &serde_json::Value) -> Option<MprisUpdate> {
    match name {
        "shuffle" => data.as_bool().map(MprisUpdate::Shuffle),
        "loop-file" => crate::mpv::events::loop_property_enabled(data, false)
            .map(|_| MprisUpdate::RecomputeLoopStatus),
        "loop-playlist" => crate::mpv::events::loop_property_enabled(data, true)
            .map(|_| MprisUpdate::RecomputeLoopStatus),
        "playlist-pos-1" => data
            .as_i64()
            .filter(|p| *p >= 1)
            .map(|_| MprisUpdate::RecomputePlaybackStatus),
        _ => None,
    }
}

fn setup_mpris_callbacks(
    media_player2: &Arc<MediaPlayer2Impl>,
    player: &Arc<PlayerImpl>,
    tracklist: &Arc<TrackListImpl>,
    mpv: Arc<MpvController>,
    queue_sync: Arc<QueueSync>,
) {
    // MediaPlayer2 callbacks
    let mpv_quit = mpv.clone();
    media_player2.set_quit_callback(Arc::new(move || {
        let mpv = mpv_quit.clone();
        tokio::spawn(async move {
            let _ = mpv.quit().await;
        });
    }));

    // Player callbacks
    let mpv_play = mpv.clone();
    player.set_play_callback(Arc::new(move || {
        let mpv = mpv_play.clone();
        tokio::spawn(async move {
            let _ = mpv.set_pause(false).await;
        });
    }));

    let mpv_pause = mpv.clone();
    player.set_pause_callback(Arc::new(move || {
        let mpv = mpv_pause.clone();
        tokio::spawn(async move {
            let _ = mpv.set_pause(true).await;
        });
    }));

    let mpv_play_pause = mpv.clone();
    player.set_play_pause_callback(Arc::new(move || {
        let mpv = mpv_play_pause.clone();
        tokio::spawn(async move {
            let _ = mpv.cycle_pause().await;
        });
    }));

    let mpv_stop = mpv.clone();
    player.set_stop_callback(Arc::new(move || {
        let mpv = mpv_stop.clone();
        tokio::spawn(async move {
            let _ = mpv.stop().await;
        });
    }));

    let mpv_next = mpv.clone();
    let qs_next = queue_sync.clone();
    player.set_next_callback(Arc::new(move || {
        let _mpv = mpv_next.clone();
        let qs = qs_next.clone();
        tokio::spawn(async move {
            let _ = qs.next().await;
        });
    }));

    let mpv_prev = mpv.clone();
    let qs_prev = queue_sync.clone();
    player.set_previous_callback(Arc::new(move || {
        let _mpv = mpv_prev.clone();
        let qs = qs_prev.clone();
        tokio::spawn(async move {
            let _ = qs.previous().await;
        });
    }));

    let mpv_seek = mpv.clone();
    player.set_seek_callback(Arc::new(move |offset_us: i64| {
        let mpv = mpv_seek.clone();
        tokio::spawn(async move {
            let offset_sec = offset_us as f64 / 1_000_000.0;
            let _ = mpv.seek_mode(offset_sec, "relative").await;
        });
    }));

    let mpv_set_pos = mpv.clone();
    player.set_set_position_callback(Arc::new(move |_track_id, position_us| {
        let mpv = mpv_set_pos.clone();
        tokio::spawn(async move {
            let position_sec = position_us as f64 / 1_000_000.0;
            let _ = mpv.seek_mode(position_sec, "absolute").await;
        });
    }));

    let mpv_volume = mpv.clone();
    player.set_volume_callback(Arc::new(move |vol: f64| {
        let mpv = mpv_volume.clone();
        tokio::spawn(async move {
            let _ = mpv.set_volume(vol * 100.0).await;
        });
    }));

    let mpv_shuffle = mpv.clone();
    player.set_shuffle_callback(Arc::new(move |enabled: bool| {
        let mpv = mpv_shuffle.clone();
        tokio::spawn(async move {
            let _ = mpv.set_shuffle(enabled).await;
        });
    }));

    let mpv_loop = mpv.clone();
    player.set_loop_status_callback(Arc::new(move |mode: String| {
        let mpv = mpv_loop.clone();
        tokio::spawn(async move {
            let (loop_file, loop_playlist) = match mode.as_str() {
                "None" => (false, false),
                "Track" => (true, false),
                "Playlist" => (false, true),
                _ => (false, false), // default to off for unknown values
            };
            let _ = mpv.set_loop_file(loop_file).await;
            let _ = mpv.set_loop_playlist(loop_playlist).await;
        });
    }));

    // TrackList callbacks
    let qs_add = queue_sync.clone();
    tracklist.set_add_track_callback(Arc::new(move |uri: String, after_track_id| {
        let qs = qs_add.clone();
        tokio::spawn(async move {
            // Extract track ID from URI (subsonic://track/<id>)
            if let Some(id) = uri.strip_prefix("subsonic://track/") {
                let _ = qs.add_track(id, after_track_id).await;
            }
        });
    }));

    let qs_remove = queue_sync.clone();
    tracklist.set_remove_track_callback(Arc::new(move |track_id| {
        let qs = qs_remove.clone();
        tokio::spawn(async move {
            let _ = qs.remove_track(&track_id).await;
        });
    }));

    // Playlists callbacks
    let qs_activate = queue_sync.clone();
    tracklist.set_activate_playlist_callback(Arc::new(move |playlist_id| {
        let qs = qs_activate.clone();
        tokio::spawn(async move {
            let _ = qs.activate_playlist(&playlist_id).await;
        });
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_position_us_converts_seconds_to_microseconds() {
        assert_eq!(position_us(1.5), 1_500_000);
        assert_eq!(position_us(0.0), 0);
    }

    #[test]
    fn test_zero_based_playlist_pos() {
        assert_eq!(zero_based_playlist_pos(1), Some(0));
        assert_eq!(zero_based_playlist_pos(2), Some(1));
        assert_eq!(zero_based_playlist_pos(0), None);
        assert_eq!(zero_based_playlist_pos(-1), None);
    }

    // --- mpris_update_for_mpv_event (pure mapping) ---

    #[test]
    fn mpris_update_for_mpv_event_shuffle_true() {
        let data = serde_json::Value::Bool(true);
        let update = mpris_update_for_mpv_event("shuffle", &data);
        assert_eq!(update, Some(MprisUpdate::Shuffle(true)));
    }

    #[test]
    fn mpris_update_for_mpv_event_shuffle_false() {
        let data = serde_json::Value::Bool(false);
        let update = mpris_update_for_mpv_event("shuffle", &data);
        assert_eq!(update, Some(MprisUpdate::Shuffle(false)));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_true() {
        let data = serde_json::Value::Bool(true);
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_false() {
        let data = serde_json::Value::Bool(false);
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_file_true() {
        let data = serde_json::Value::Bool(true);
        let update = mpris_update_for_mpv_event("loop-file", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_file_false() {
        let data = serde_json::Value::Bool(false);
        let update = mpris_update_for_mpv_event("loop-file", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_volume_returns_none() {
        let data = serde_json::Value::Number(50.into());
        let update = mpris_update_for_mpv_event("volume", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_unknown_property_returns_none() {
        let data = serde_json::Value::Bool(true);
        let update = mpris_update_for_mpv_event("unknown-property", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_shuffle_non_bool_returns_none() {
        let data = serde_json::Value::String("on".to_string());
        let update = mpris_update_for_mpv_event("shuffle", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_non_bool_returns_none() {
        let data = serde_json::Value::Number(1.into());
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_file_non_bool_returns_none() {
        let data = serde_json::Value::Number(1.into());
        let update = mpris_update_for_mpv_event("loop-file", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_string_inf() {
        let data = serde_json::Value::String("inf".to_string());
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_string_force() {
        let data = serde_json::Value::String("force".to_string());
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_string_yes() {
        let data = serde_json::Value::String("yes".to_string());
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_string_no() {
        let data = serde_json::Value::String("no".to_string());
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_playlist_unrecognized_string() {
        let data = serde_json::Value::String("weird".to_string());
        let update = mpris_update_for_mpv_event("loop-playlist", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_file_string_inf() {
        let data = serde_json::Value::String("inf".to_string());
        let update = mpris_update_for_mpv_event("loop-file", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_file_string_no() {
        let data = serde_json::Value::String("no".to_string());
        let update = mpris_update_for_mpv_event("loop-file", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputeLoopStatus));
    }

    #[test]
    fn mpris_update_for_mpv_event_loop_file_string_force_unrecognized() {
        let data = serde_json::Value::String("force".to_string());
        let update = mpris_update_for_mpv_event("loop-file", &data);
        assert_eq!(update, None); // loop-file doesn't accept "force"
    }

    // --- mpris_update_for_mpv_event playlist-pos-1 (new) ---

    #[test]
    fn mpris_update_for_mpv_event_playlist_pos_recompute() {
        // Valid position (>= 1) should return RecomputePlaybackStatus
        let data = serde_json::Value::Number(1.into());
        let update = mpris_update_for_mpv_event("playlist-pos-1", &data);
        assert_eq!(update, Some(MprisUpdate::RecomputePlaybackStatus));

        // Position 0 should return None (invalid)
        let data = serde_json::Value::Number(0.into());
        let update = mpris_update_for_mpv_event("playlist-pos-1", &data);
        assert_eq!(update, None);

        // Negative position should return None (invalid)
        let data = serde_json::Value::Number((-1).into());
        let update = mpris_update_for_mpv_event("playlist-pos-1", &data);
        assert_eq!(update, None);
    }

    #[test]
    fn mpris_update_for_mpv_event_playlist_pos_non_integer() {
        // String value should return None
        let data = serde_json::Value::String("1".to_string());
        let update = mpris_update_for_mpv_event("playlist-pos-1", &data);
        assert_eq!(update, None);

        // Null value should return None
        let data = serde_json::Value::Null;
        let update = mpris_update_for_mpv_event("playlist-pos-1", &data);
        assert_eq!(update, None);

        // Float value should return None (not an integer)
        let data = serde_json::Value::Number(serde_json::Number::from_f64(1.5).unwrap());
        let update = mpris_update_for_mpv_event("playlist-pos-1", &data);
        assert_eq!(update, None);
    }

    // --- handler-derived playback state (single source of truth) ---

    #[test]
    fn pause_event_unpause_without_known_duration_does_not_set_playing() {
        // "pause" event carries only `paused=false` (unpause) while duration is unknown.
        // idle is false but duration is 0.0 => must NOT flicker to playing.
        let is_playing = derive_is_playing(false, false, 0.0);
        assert!(!is_playing);
    }

    #[test]
    fn pause_event_unpause_with_known_duration_sets_playing() {
        let is_playing = derive_is_playing(false, false, 120.0);
        assert!(is_playing);
    }

    #[test]
    fn pause_event_paused_with_known_duration_is_not_playing() {
        let is_playing = derive_is_playing(true, false, 120.0);
        assert!(!is_playing);
    }

    #[test]
    fn pause_event_unpause_while_idle_is_not_playing() {
        // idle is read from shared MpvState; even with known duration, idle means not playing.
        let is_playing = derive_is_playing(false, true, 120.0);
        assert!(!is_playing);
    }

    #[test]
    fn startfile_without_known_duration_does_not_force_playing() {
        // StartFile must not force is_playing=true unconditionally; duration unknown => false.
        let is_playing = derive_is_playing(false, false, 0.0);
        assert!(!is_playing);
    }

    #[test]
    fn startfile_with_known_duration_and_not_idle_is_playing() {
        let is_playing = derive_is_playing(false, false, 180.0);
        assert!(is_playing);
    }

    // --- runtime wiring: duration arrival + MPRIS mapping ---

    fn mpv_state(paused: bool, idle: bool, duration: f64) -> crate::mpv::controller::MpvState {
        crate::mpv::controller::MpvState {
            position: 0.0,
            duration,
            paused,
            volume: 100.0,
            loop_playlist: false,
            loop_file: false,
            shuffle: false,
            playlist_pos: 0,
            idle,
        }
    }

    #[test]
    fn duration_arrival_after_unpause_transitions_to_playing() {
        // (e) runtime: unpause arrives with duration=0 => no playing ...
        let mpv = mpv_state(false, false, 0.0);
        let mut status = DaemonStatus::default();
        assert!(!derive_from_state(&mpv, &status));

        // ... then the "duration" property arrives => must re-derive to playing.
        status.duration_ms = 200_000;
        assert!(derive_from_state(&mpv, &status));
    }

    #[test]
    fn duration_arrival_while_paused_stays_not_playing() {
        let mpv = mpv_state(true, false, 200.0);
        let status = DaemonStatus {
            duration_ms: 200_000,
            ..Default::default()
        };
        assert!(!derive_from_state(&mpv, &status));
    }

    #[test]
    fn playback_status_label_maps_derived_state() {
        assert_eq!(playback_status_label(true, false), "Playing");
        assert_eq!(playback_status_label(false, false), "Paused");
        assert_eq!(playback_status_label(false, true), "Stopped");
    }
}
