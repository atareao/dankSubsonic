use crate::http::state::{AppState, DaemonStatus};
use crate::subsonic::models::{BrowseItem, BrowseResponse, StreamUrlResponse};
use axum::{
    body::Body,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::{debug, error, warn};

// ==================== REQUEST/RESPONSE TYPES ====================

#[derive(Deserialize)]
pub struct BrowseQuery {
    pub id: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub query: String,
    pub limit: Option<u32>,
}

#[derive(Deserialize)]
pub struct PlayRequest {
    pub id: String,
    pub play_now: Option<bool>,
}

#[derive(Deserialize)]
pub struct QueueAddRequest {
    pub ids: Vec<String>,
    pub play_now: Option<bool>,
}

#[derive(Deserialize)]
pub struct QueueReorderRequest {
    pub from: usize,
    pub to: usize,
}

#[derive(Deserialize)]
pub struct QueueRemoveRequest {
    pub ids: Vec<String>,
}

#[derive(Deserialize)]
pub struct SeekRequest {
    pub position: i64, // milliseconds
}

#[derive(Deserialize)]
pub struct VolumeRequest {
    pub volume: f64, // 0-100
}

#[derive(Deserialize)]
pub struct CoverQuery {
    pub id: String,
    pub size: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T> {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(error: String) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(error),
        }
    }
}

// ==================== ROUTES ====================

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/browse", get(browse))
        .route("/api/search", get(search))
        .route("/api/play", post(play))
        .route("/api/queue", get(get_queue))
        .route("/api/queue/add", post(queue_add))
        .route("/api/queue/reorder", post(queue_reorder))
        .route("/api/queue/remove", post(queue_remove))
        .route("/api/control/play", post(control_play))
        .route("/api/control/pause", post(control_pause))
        .route("/api/control/next", post(control_next))
        .route("/api/control/prev", post(control_prev))
        .route("/api/control/seek", post(control_seek))
        .route("/api/control/volume", post(control_volume))
        .route("/api/cover", get(cover))
        .route("/api/playlists", get(get_playlists))
        .route("/api/playlist", get(get_playlist))
}

// ==================== HANDLERS ====================

async fn status(State(state): State<AppState>) -> Json<ApiResponse<DaemonStatus>> {
    let mut status = state.status.read().await.clone();
    if state.mpv.is_connected().await {
        let mpv_state = state.mpv.get_state().await;
        status = crate::http::state::merge_status(&status, &mpv_state);
    }
    status.queue_length = state.queue_sync.len().await;
    Json(ApiResponse::ok(status))
}

async fn browse(
    State(state): State<AppState>,
    Query(params): Query<BrowseQuery>,
) -> Json<ApiResponse<BrowseResponse>> {
    let id = params.id.unwrap_or_default();

    debug!("Browse request: id={}", id);

    if id.is_empty() {
        // Get indexes (root level - artists)
        match state.subsonic.get_indexes(None, None).await {
            Ok(indexes) => {
                let mut items = Vec::new();
                for index in indexes.index {
                    for artist in index.artist {
                        items.push(BrowseItem::from(artist));
                    }
                }
                Json(ApiResponse::ok(BrowseResponse {
                    items,
                    parent: None,
                }))
            }
            Err(e) => {
                error!("Browse indexes failed: {}", e);
                Json(ApiResponse::err(e.to_string()))
            }
        }
    } else {
        // Get music directory
        match state.subsonic.get_music_directory(&id).await {
            Ok(dir) => {
                let mut items = Vec::new();
                for child in dir.child {
                    items.push(BrowseItem::from(child));
                }
                Json(ApiResponse::ok(BrowseResponse {
                    items,
                    parent: None,
                }))
            }
            Err(e) => {
                error!("Browse directory failed: {}", e);
                Json(ApiResponse::err(e.to_string()))
            }
        }
    }
}

async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> Json<ApiResponse<BrowseResponse>> {
    debug!("Search request: query={}", params.query);

    let limit = params.limit.unwrap_or(50);

    match state
        .subsonic
        .search3(
            &params.query,
            crate::subsonic::client::Search3Params {
                artist_count: Some(limit),
                album_count: Some(limit),
                song_count: Some(limit),
                playlist_count: Some(limit),
                music_folder_id: None,
                artist_only: None,
            },
        )
        .await
    {
        Ok(result) => {
            let mut items = Vec::new();

            for artist in result.artist {
                items.push(BrowseItem::from(artist));
            }
            for album in result.album {
                items.push(BrowseItem::from(album));
            }
            for song in result.song {
                items.push(BrowseItem::from(song));
            }
            for playlist in result.playlist {
                items.push(BrowseItem::from(playlist));
            }

            Json(ApiResponse::ok(BrowseResponse {
                items,
                parent: None,
            }))
        }
        Err(e) => {
            error!("Search failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn play(
    State(state): State<AppState>,
    Json(req): Json<PlayRequest>,
) -> Json<ApiResponse<StreamUrlResponse>> {
    debug!("Play request: id={}, play_now={:?}", req.id, req.play_now);

    // Resolve metadata: prefer getSong, fallback to getMusicDirectory.
    let child = match state.subsonic.get_song(&req.id).await {
        Ok(song) => Some(song),
        Err(_) => state
            .subsonic
            .get_music_directory(&req.id)
            .await
            .ok()
            .and_then(|dir| dir.child.into_iter().find(|c| c.id == req.id)),
    };

    if let Err(e) = state.queue_sync.play_now(&req.id).await {
        error!("Play failed: {}", e);
        return Json(ApiResponse::err(e.to_string()));
    }

    let stream_url = match state
        .subsonic
        .build_stream_url(&req.id, Some("high"), Some(320))
        .await
    {
        Ok(u) => u,
        Err(e) => {
            error!("Failed to build stream URL: {}", e);
            return Json(ApiResponse::err(e.to_string()));
        }
    };

    let track: crate::subsonic::models::Track = if let Some(ref c) = child {
        c.into()
    } else {
        crate::subsonic::models::Track {
            id: req.id.clone(),
            title: "Unknown".to_string(),
            artist: "Unknown".to_string(),
            album: "Unknown".to_string(),
            album_id: None,
            artist_id: None,
            duration: 0,
            track_number: None,
            cover_art_id: None,
            path: None,
            bit_rate: None,
            content_type: None,
        }
    };

    {
        let mut status = state.status.write().await;
        status.current_track = Some(crate::http::state::CurrentTrackInfo {
            id: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            cover_art_id: track.cover_art_id.clone(),
            duration_ms: (child.as_ref().and_then(|c| c.duration).unwrap_or(0) as i64) * 1000,
        });
        status.is_playing = true;
        status.queue_length = 1;
        status.duration_ms = (child.as_ref().and_then(|c| c.duration).unwrap_or(0) as i64) * 1000;
        status.position_ms = 0;
    }

    Json(ApiResponse::ok(StreamUrlResponse {
        url: stream_url,
        track,
    }))
}

async fn get_queue(
    State(state): State<AppState>,
) -> Json<ApiResponse<crate::subsonic::models::PlayQueue>> {
    Json(ApiResponse::ok(state.queue_sync.snapshot().await))
}

async fn queue_add(
    State(state): State<AppState>,
    Json(req): Json<QueueAddRequest>,
) -> Json<ApiResponse<crate::subsonic::models::PlayQueue>> {
    debug!("Queue add: {:?}, play_now={:?}", req.ids, req.play_now);

    let play_now = req.play_now.unwrap_or(false);
    if let Err(e) = state.queue_sync.add_tracks(&req.ids, play_now).await {
        error!("Queue add failed: {}", e);
        return Json(ApiResponse::err(e.to_string()));
    }

    let queue = state.queue_sync.snapshot().await;
    {
        let mut status = state.status.write().await;
        status.queue_length = queue.entry.len();
        if play_now {
            status.is_playing = true;
            if let Some(current) = queue.current.as_deref() {
                if let Some(entry) = queue.entry.iter().find(|e| e.id() == current) {
                    status.current_track = Some(crate::http::state::CurrentTrackInfo {
                        id: entry.child.id.clone(),
                        title: entry.child.title.clone(),
                        artist: entry.child.artist.clone().unwrap_or_default(),
                        album: entry.child.album.clone().unwrap_or_default(),
                        cover_art_id: entry.child.cover_art.clone(),
                        duration_ms: (entry.child.duration.unwrap_or(0) as i64) * 1000,
                    });
                    status.duration_ms = (entry.child.duration.unwrap_or(0) as i64) * 1000;
                    status.position_ms = 0;
                }
            }
        }
    }

    Json(ApiResponse::ok(queue))
}

async fn queue_reorder(
    State(state): State<AppState>,
    Json(req): Json<QueueReorderRequest>,
) -> Json<ApiResponse<crate::subsonic::models::PlayQueue>> {
    debug!("Queue reorder: from={}, to={}", req.from, req.to);

    if let Err(e) = state.queue_sync.move_track(req.from, req.to).await {
        error!("Queue reorder failed: {}", e);
        return Json(ApiResponse::err(e.to_string()));
    }

    Json(ApiResponse::ok(state.queue_sync.snapshot().await))
}

async fn queue_remove(
    State(state): State<AppState>,
    Json(req): Json<QueueRemoveRequest>,
) -> Json<ApiResponse<crate::subsonic::models::PlayQueue>> {
    debug!("Queue remove: {:?}", req.ids);

    if let Err(e) = state.queue_sync.remove_tracks(&req.ids).await {
        error!("Queue remove failed: {}", e);
        return Json(ApiResponse::err(e.to_string()));
    }

    let queue = state.queue_sync.snapshot().await;
    state.status.write().await.queue_length = queue.entry.len();
    Json(ApiResponse::ok(queue))
}

async fn control_play(State(state): State<AppState>) -> Json<ApiResponse<()>> {
    match state.mpv.play().await {
        Ok(_) => Json(ApiResponse::ok(())),
        Err(e) => {
            error!("Play failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn control_pause(State(state): State<AppState>) -> Json<ApiResponse<()>> {
    match state.mpv.pause().await {
        Ok(_) => Json(ApiResponse::ok(())),
        Err(e) => {
            error!("Pause failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn control_next(State(state): State<AppState>) -> Json<ApiResponse<()>> {
    match state.queue_sync.next().await {
        Ok(info) => {
            if let Some(track) = info {
                let mut status = state.status.write().await;
                status.duration_ms = track.duration_ms;
                status.current_track = Some(track);
            }
            Json(ApiResponse::ok(()))
        }
        Err(e) => {
            error!("Next failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn control_prev(State(state): State<AppState>) -> Json<ApiResponse<()>> {
    match state.queue_sync.previous().await {
        Ok(info) => {
            if let Some(track) = info {
                let mut status = state.status.write().await;
                status.duration_ms = track.duration_ms;
                status.current_track = Some(track);
            }
            Json(ApiResponse::ok(()))
        }
        Err(e) => {
            error!("Previous failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn control_seek(
    State(state): State<AppState>,
    Json(req): Json<SeekRequest>,
) -> Json<ApiResponse<()>> {
    let seconds = req.position as f64 / 1000.0;

    match state.mpv.seek_to_seconds(seconds).await {
        Ok(_) => Json(ApiResponse::ok(())),
        Err(e) => {
            error!("Seek failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn control_volume(
    State(state): State<AppState>,
    Json(req): Json<VolumeRequest>,
) -> Json<ApiResponse<()>> {
    match state.mpv.set_volume(req.volume).await {
        Ok(_) => Json(ApiResponse::ok(())),
        Err(e) => {
            error!("Volume failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn cover(State(state): State<AppState>, Query(params): Query<CoverQuery>) -> Response {
    let size = params.size.unwrap_or(600);

    // Try to get from cache
    match state.cover_cache.get_cached(&params.id, size).await {
        Ok(path) => {
            // Serve file
            match tokio::fs::read(&path).await {
                Ok(data) => {
                    let mut headers = HeaderMap::new();
                    headers.insert(
                        "Content-Type",
                        HeaderValue::from_static(crate::image_mime::sniff_image_mime(&data)),
                    );
                    headers.insert(
                        "Cache-Control",
                        HeaderValue::from_static("public, max-age=86400"),
                    );
                    (headers, Body::from(data)).into_response()
                }
                Err(_) => StatusCode::NOT_FOUND.into_response(),
            }
        }
        Err(_) => {
            // Try to fetch from Subsonic and cache
            let cover_url = match state
                .subsonic
                .build_cover_art_url(&params.id, Some(size))
                .await
            {
                Ok(u) => u,
                Err(_) => return StatusCode::BAD_REQUEST.into_response(),
            };
            match state
                .cover_cache
                .get_cover(&params.id, size, &cover_url)
                .await
            {
                Ok(path) => match tokio::fs::read(&path).await {
                    Ok(data) => {
                        let mut headers = HeaderMap::new();
                        headers.insert(
                            "Content-Type",
                            HeaderValue::from_static(crate::image_mime::sniff_image_mime(&data)),
                        );
                        headers.insert(
                            "Cache-Control",
                            HeaderValue::from_static("public, max-age=86400"),
                        );
                        (headers, Body::from(data)).into_response()
                    }
                    Err(_) => StatusCode::NOT_FOUND.into_response(),
                },
                Err(e) => {
                    warn!("Cover fetch failed: {}", e);
                    StatusCode::NOT_FOUND.into_response()
                }
            }
        }
    }
}

async fn get_playlists(
    State(state): State<AppState>,
) -> Json<ApiResponse<crate::subsonic::models::Playlists>> {
    match state.subsonic.get_playlists().await {
        Ok(playlists) => Json(ApiResponse::ok(playlists)),
        Err(e) => {
            error!("Get playlists failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}

async fn get_playlist(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<ApiResponse<crate::subsonic::models::Playlist>> {
    let id = params.get("id").cloned().unwrap_or_default();

    if id.is_empty() {
        return Json(ApiResponse::err("Missing playlist ID".to_string()));
    }

    match state.subsonic.get_playlist(&id).await {
        Ok(playlist) => Json(ApiResponse::ok(playlist)),
        Err(e) => {
            error!("Get playlist failed: {}", e);
            Json(ApiResponse::err(e.to_string()))
        }
    }
}
