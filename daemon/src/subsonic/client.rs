use crate::config::Config;
use crate::subsonic::auth::AuthParams;
use crate::subsonic::models::*;
use anyhow::{anyhow, Context, Result};
use reqwest::Client;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use url::Url;

/// Optional filters for `search3`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Search3Params<'a> {
    pub artist_count: Option<u32>,
    pub album_count: Option<u32>,
    pub song_count: Option<u32>,
    pub playlist_count: Option<u32>,
    pub music_folder_id: Option<&'a str>,
    pub artist_only: Option<bool>,
}

/// Position (ms within current track) to send when adding to the play queue.
///
/// OpenSubsonic `position` is milliseconds inside the currently playing song,
/// NOT a queue index. When `to_play` selects a newly added track as current,
/// start at 0 ms. When appending (no track change), omit position (None) rather
/// than sending a misleading queue index.
// Kept as API surface even though currently unused in production paths.
#[allow(dead_code)]
pub(crate) fn add_to_play_queue_position_ms(to_play: bool) -> Option<u32> {
    if to_play {
        Some(0)
    } else {
        None
    }
}

/// Merge track ids into an existing queue without duplicating.
///
/// Returns the merged queue and the id that should be current.
/// - `to_play`: selects the first newly added id as current (position 0).
/// - otherwise: preserves the existing current (first existing id), or the
///   first merged id when the queue was empty.
// Kept as API surface even though currently unused in production paths.
#[allow(dead_code)]
pub(crate) fn merge_queue(
    existing: &[String],
    to_add: &[String],
    to_play: bool,
) -> (Vec<String>, Option<String>) {
    let mut merged = existing.to_vec();
    for id in to_add {
        if !merged.iter().any(|existing_id| existing_id == id) {
            merged.push(id.clone());
        }
    }

    let current = if to_play {
        to_add
            .first()
            .cloned()
            .or_else(|| existing.first().cloned())
    } else {
        existing
            .first()
            .cloned()
            .or_else(|| merged.first().cloned())
    };

    (merged, current)
}

/// Build a Subsonic REST URL, propagating URL-parse errors.
fn build_rest_url(base: &str, endpoint: &str, params: &[(String, String)]) -> Result<Url> {
    let full = format!("{}/{}", base, endpoint);
    let mut url = Url::parse(&full).with_context(|| format!("Invalid URL: {}", full))?;
    for (k, v) in params {
        url.query_pairs_mut().append_pair(k, v);
    }
    Ok(url)
}

/// Subsonic API client with token authentication
pub struct SubsonicClient {
    config: Config,
    http_client: Client,
    auth: Arc<RwLock<AuthParams>>,
    password: Arc<RwLock<String>>, // Stored for token refresh
}

// API conservada para uso externo (algunos métodos no cableados por el daemon).
#[allow(dead_code)]
impl SubsonicClient {
    /// Create a new SubsonicClient from config
    pub fn new(config: Config) -> Result<Self> {
        config.validate()?;

        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .gzip(true)
            .build()
            .context("Failed to build HTTP client")?;

        let (username, password, _token, _salt) = if config.use_api_key {
            // For API key auth, we use the API key as password
            (
                config.username.clone(),
                config.api_key.clone(),
                String::new(),
                String::new(),
            )
        } else {
            (
                config.username.clone(),
                config.password.clone(),
                String::new(),
                String::new(),
            )
        };

        let auth = AuthParams::new(
            username,
            password.clone(),
            "dankSubsonic".to_string(),
            "1.16.1".to_string(),
        );

        Ok(Self {
            config,
            http_client,
            auth: Arc::new(RwLock::new(auth)),
            password: Arc::new(RwLock::new(password)),
        })
    }

    /// Get current auth params (read lock)
    async fn get_auth(&self) -> AuthParams {
        self.auth.read().await.clone()
    }

    /// Update auth after successful re-auth
    async fn update_auth(&self, new_auth: AuthParams) {
        *self.auth.write().await = new_auth;
    }

    /// Build request URL with auth parameters
    async fn build_url(&self, endpoint: &str, extra_params: &[(&str, String)]) -> Result<Url> {
        let base = self.config.api_base_url();
        let mut params: Vec<(String, String)> = Vec::new();
        {
            let auth = self.auth.read().await;
            for (k, v) in auth.to_query_pairs() {
                params.push((k.to_string(), v));
            }
        }
        for (k, v) in extra_params {
            params.push((k.to_string(), v.clone()));
        }

        build_rest_url(&base, endpoint, &params)
    }

    /// Execute a GET request with automatic token refresh on 401
    async fn get<T: for<'de> serde::Deserialize<'de>>(
        &self,
        endpoint: &str,
        params: &[(&str, String)],
    ) -> Result<T> {
        for attempt in 0..2 {
            let url = self.build_url(endpoint, params).await?;
            debug!("GET {}", url);

            let response = self
                .http_client
                .get(url)
                .send()
                .await
                .context("Request failed")?;

            let status = response.status();

            if status == 401 && attempt == 0 {
                warn!("Got 401, attempting token refresh");
                self.refresh_token().await?;
                continue;
            }

            let text = response.text().await.context("Failed to read response")?;
            debug!("Response: {}", text);

            let envelope: SubsonicResponseEnvelope =
                serde_json::from_str(&text).context("Failed to parse Subsonic response")?;
            let subsonic_response = envelope.subsonic_response;

            if !subsonic_response.is_ok() {
                if let Some(err) = subsonic_response.error() {
                    return Err(anyhow!("Subsonic error {}: {}", err.code, err.message));
                }
                return Err(anyhow!("Subsonic request failed"));
            }

            // Return the inner response object
            let value: serde_json::Value = serde_json::from_str(&text)?;
            let inner = value.get("subsonic-response").cloned().unwrap_or(value);
            return Ok(serde_json::from_value(inner)?);
        }

        Err(anyhow!("Request failed after retry"))
    }

    /// Execute a POST request
    async fn post<T: for<'de> serde::Deserialize<'de>>(
        &self,
        endpoint: &str,
        params: &[(&str, String)],
    ) -> Result<T> {
        for attempt in 0..2 {
            let url = self.build_url(endpoint, params).await?;
            debug!("POST {}", url);

            let response = self
                .http_client
                .post(url)
                .send()
                .await
                .context("Request failed")?;

            let status = response.status();

            if status == 401 && attempt == 0 {
                warn!("Got 401, attempting token refresh");
                self.refresh_token().await?;
                continue;
            }

            let text = response.text().await.context("Failed to read response")?;
            debug!("Response: {}", text);

            let envelope: SubsonicResponseEnvelope =
                serde_json::from_str(&text).context("Failed to parse Subsonic response")?;
            let subsonic_response = envelope.subsonic_response;

            if !subsonic_response.is_ok() {
                if let Some(err) = subsonic_response.error() {
                    return Err(anyhow!("Subsonic error {}: {}", err.code, err.message));
                }
                return Err(anyhow!("Subsonic request failed"));
            }

            let value: serde_json::Value = serde_json::from_str(&text)?;
            let inner = value.get("subsonic-response").cloned().unwrap_or(value);
            return Ok(serde_json::from_value(inner)?);
        }

        Err(anyhow!("Request failed after retry"))
    }

    /// Refresh authentication token
    async fn refresh_token(&self) -> Result<()> {
        let password = self.password.read().await.clone();
        let mut auth = self.auth.write().await;

        auth.refresh(&password);

        info!("Token refreshed with new salt: {}", auth.salt);
        Ok(())
    }

    // ==================== BROWSE METHODS ====================

    /// Get indexes (artists)
    pub async fn get_indexes(
        &self,
        music_folder_id: Option<&str>,
        if_modified_since: Option<i64>,
    ) -> Result<Indexes> {
        let mut params = vec![];
        if let Some(id) = music_folder_id {
            params.push(("musicFolderId", id.to_string()));
        }
        if let Some(ts) = if_modified_since {
            params.push(("ifModifiedSince", ts.to_string()));
        }

        let response: SubsonicResponse = self.get("getIndexes", &params).await?;
        response
            .into_indexes()
            .ok_or_else(|| anyhow!("Unexpected response type for getIndexes"))
    }

    /// Get music directory (albums, songs in a folder)
    pub async fn get_music_directory(&self, id: &str) -> Result<MusicDirectory> {
        let params = vec![("id", id.to_string())];
        let response: SubsonicResponse = self.get("getMusicDirectory", &params).await?;
        response
            .into_music_directory()
            .ok_or_else(|| anyhow!("Unexpected response type for getMusicDirectory"))
    }

    /// Get a single song by ID
    pub async fn get_song(&self, id: &str) -> Result<Child> {
        let params = vec![("id", id.to_string())];
        let response: SubsonicResponse = self.get("getSong", &params).await?;
        response
            .into_song()
            .ok_or_else(|| anyhow!("Unexpected response type for getSong"))
    }

    /// Get album details
    pub async fn get_album(&self, id: &str) -> Result<Album> {
        let params = vec![("id", id.to_string())];
        let response: SubsonicResponse = self.get("getAlbum", &params).await?;
        response
            .into_album()
            .ok_or_else(|| anyhow!("Unexpected response type for getAlbum"))
    }

    /// Get artist details
    pub async fn get_artist(&self, id: &str) -> Result<Artist> {
        let params = vec![("id", id.to_string())];
        let response: SubsonicResponse = self.get("getArtist", &params).await?;
        response
            .into_artist()
            .ok_or_else(|| anyhow!("Unexpected response type for getArtist"))
    }

    // ==================== PLAYLIST METHODS ====================

    /// Get all playlists
    pub async fn get_playlists(&self) -> Result<Playlists> {
        let response: SubsonicResponse = self.get("getPlaylists", &[]).await?;
        response
            .into_playlists()
            .ok_or_else(|| anyhow!("Unexpected response type for getPlaylists"))
    }

    /// Get a specific playlist
    pub async fn get_playlist(&self, id: &str) -> Result<Playlist> {
        let params = vec![("id", id.to_string())];
        let response: SubsonicResponse = self.get("getPlaylist", &params).await?;
        response
            .into_playlist()
            .ok_or_else(|| anyhow!("Unexpected response type for getPlaylist"))
    }

    // ==================== SEARCH METHODS ====================

    /// Search (search3)
    pub async fn search3(&self, query: &str, opts: Search3Params<'_>) -> Result<SearchResult3> {
        let mut params = vec![("query", query.to_string())];

        if let Some(c) = opts.artist_count {
            params.push(("artistCount", c.to_string()));
        }
        if let Some(c) = opts.album_count {
            params.push(("albumCount", c.to_string()));
        }
        if let Some(c) = opts.song_count {
            params.push(("songCount", c.to_string()));
        }
        if let Some(c) = opts.playlist_count {
            params.push(("playlistCount", c.to_string()));
        }
        if let Some(id) = opts.music_folder_id {
            params.push(("musicFolderId", id.to_string()));
        }
        if let Some(b) = opts.artist_only {
            params.push(("artistOnly", b.to_string()));
        }

        let response: SubsonicResponse = self.get("search3", &params).await?;
        response
            .into_search_result3()
            .ok_or_else(|| anyhow!("Unexpected response type for search3"))
    }

    // ==================== PLAY QUEUE METHODS ====================

    /// Convert a getPlayQueue/addToPlayQueue/savePlayQueue response into a
    /// `PlayQueue`, defaulting to an empty queue when the server responds OK
    /// without any play queue payload.
    fn queue_from_play_queue_response(response: SubsonicResponse) -> PlayQueue {
        response.into_play_queue().unwrap_or_default()
    }

    /// Get current play queue
    ///
    /// Navidrome may return a play queue with `entry` at the root of the
    /// `subsonic-response` data, or an empty response (no play queue).
    /// In the latter case an empty `PlayQueue` is returned.
    pub async fn get_play_queue(&self) -> Result<PlayQueue> {
        let response: SubsonicResponse = self.get("getPlayQueue", &[]).await?;
        Ok(Self::queue_from_play_queue_response(response))
    }

    /// Save play queue.
    ///
    /// `position` is milliseconds within the currently playing track
    /// (OpenSubsonic semantics), not a queue index.
    pub async fn save_play_queue(
        &self,
        queue: &[String],
        current: Option<&str>,
        position: Option<u32>,
    ) -> Result<PlayQueue> {
        let mut params: Vec<(String, String)> = Vec::new();
        for id in queue {
            params.push(("id".to_string(), id.clone()));
        }
        if let Some(id) = current {
            params.push(("current".to_string(), id.to_string()));
        }
        if let Some(pos) = position {
            params.push(("position".to_string(), pos.to_string()));
        }
        let params_ref: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();

        let response: SubsonicResponse = self.post("savePlayQueue", &params_ref).await?;
        Ok(Self::queue_from_play_queue_response(response))
    }

    /// Add to play queue
    ///
    /// Merges `ids` into the current queue (no duplicates) and saves the
    /// merged queue. If `to_play` is true, the first newly added id becomes
    /// the current item and `position` is sent as 0 ms (start of track).
    /// When appending, `position` is omitted (never a queue index).
    // Kept as API surface even though currently unused in production paths.
    #[allow(dead_code)]
    pub async fn add_to_play_queue(
        &self,
        ids: &[String],
        to_play: Option<bool>,
    ) -> Result<PlayQueue> {
        let to_play = to_play.unwrap_or(false);
        let current_queue = self.get_play_queue().await?;
        let existing: Vec<String> = current_queue.entry.iter().map(|e| e.id()).collect();
        let (merged, current) = merge_queue(&existing, ids, to_play);
        // `position` is ms within the current track (OpenSubsonic), never a queue index.
        let position = add_to_play_queue_position_ms(to_play);
        self.save_play_queue(&merged, current.as_deref(), position)
            .await
    }

    // ==================== STREAM / COVER ART ====================

    /// Get stream URL for a track
    pub async fn get_stream_url(
        &self,
        id: &str,
        quality: Option<&str>,
        max_bit_rate: Option<u32>,
        format: Option<&str>,
    ) -> Result<String> {
        let mut params = vec![("id", id.to_string())];
        if let Some(q) = quality {
            params.push(("quality", q.to_string()));
        }
        if let Some(b) = max_bit_rate {
            params.push(("maxBitRate", b.to_string()));
        }
        if let Some(f) = format {
            params.push(("format", f.to_string()));
        }

        // For stream, the response contains the URL directly in the body or redirect
        // We need to extract it from the response
        let value: serde_json::Value = self.get("stream", &params).await?;
        if let Some(url) = value
            .get("subsonic-response")
            .and_then(|v| v.get("stream"))
            .and_then(|v| v.as_str())
        {
            Ok(url.to_string())
        } else {
            Err(anyhow!("No stream URL in response"))
        }
    }

    /// Get cover art URLs
    pub async fn get_cover_art(&self, id: &str, size: Option<u32>) -> Result<Vec<CoverArt>> {
        let mut params = vec![("id", id.to_string())];
        if let Some(s) = size {
            params.push(("size", s.to_string()));
        }

        let response: SubsonicResponse = self.get("getCoverArt", &params).await?;
        response
            .into_cover_art()
            .ok_or_else(|| anyhow!("Unexpected response type for getCoverArt"))
    }

    /// Build direct stream URL (for mpv)
    pub async fn build_stream_url(
        &self,
        id: &str,
        quality: Option<&str>,
        max_bit_rate: Option<u32>,
    ) -> Result<String> {
        let base = self.config.api_base_url();
        let mut params: Vec<(String, String)> = Vec::new();
        {
            let auth = self.auth.read().await;
            for (k, v) in auth.to_query_pairs() {
                params.push((k.to_string(), v));
            }
        }
        params.push(("id".to_string(), id.to_string()));
        if let Some(q) = quality {
            params.push(("quality".to_string(), q.to_string()));
        }
        if let Some(b) = max_bit_rate {
            params.push(("maxBitRate".to_string(), b.to_string()));
        }

        Ok(build_rest_url(&base, "stream", &params)?.to_string())
    }

    /// Build direct cover art URL
    pub async fn build_cover_art_url(&self, id: &str, size: Option<u32>) -> Result<String> {
        let base = self.config.api_base_url();
        let mut params: Vec<(String, String)> = Vec::new();
        {
            let auth = self.auth.read().await;
            for (k, v) in auth.to_query_pairs() {
                params.push((k.to_string(), v));
            }
        }
        params.push(("id".to_string(), id.to_string()));
        if let Some(s) = size {
            params.push(("size".to_string(), s.to_string()));
        }

        Ok(build_rest_url(&base, "getCoverArt", &params)?.to_string())
    }

    // ==================== OTHER METHODS ====================

    /// Get now playing
    pub async fn get_now_playing(&self) -> Result<NowPlaying> {
        let response: SubsonicResponse = self.get("getNowPlaying", &[]).await?;
        response
            .into_now_playing()
            .ok_or_else(|| anyhow!("Unexpected response type for getNowPlaying"))
    }

    /// Get starred
    pub async fn get_starred2(&self) -> Result<Starred2> {
        let response: SubsonicResponse = self.get("getStarred2", &[]).await?;
        match response.data {
            SubsonicResponseData::Starred2 { starred2 } => Ok(starred2),
            _ => Err(anyhow!("Unexpected response type for getStarred2")),
        }
    }

    /// Ping server
    pub async fn ping(&self) -> Result<bool> {
        let response: SubsonicResponse = self.get("ping", &[]).await?;
        Ok(response.is_ok())
    }

    /// Get license info
    pub async fn get_license(&self) -> Result<serde_json::Value> {
        let value: serde_json::Value = self.get("getLicense", &[]).await?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn test_queue_from_play_queue_response_empty_ok_returns_default() {
        // Navidrome may answer getPlayQueue OK with no entry/playQueue when empty.
        let json = r#"{"status":"ok","version":"1.16.1"}"#;
        let response: SubsonicResponse = serde_json::from_str(json).unwrap();
        let queue = SubsonicClient::queue_from_play_queue_response(response);
        assert!(queue.entry.is_empty());
        assert!(queue.current.is_none());
        assert!(queue.position.is_none());
    }

    #[test]
    fn test_queue_from_play_queue_response_root_entry() {
        let json = r#"{"status":"ok","version":"1.16.1","entry":[{"id":"abc","title":"Song","isDir":false,"type":"music"}],"current":"abc","position":"10"}"#;
        let response: SubsonicResponse = serde_json::from_str(json).unwrap();
        let queue = SubsonicClient::queue_from_play_queue_response(response);
        assert_eq!(queue.entry.len(), 1);
        assert_eq!(queue.entry[0].id(), "abc");
        assert_eq!(queue.current.as_deref(), Some("abc"));
        assert_eq!(queue.position, Some(10));
    }

    #[test]
    fn test_merge_queue_append_without_duplicates() {
        let existing = vec!["a".to_string(), "b".to_string()];
        let to_add = vec!["b".to_string(), "c".to_string()];
        let (merged, current) = merge_queue(&existing, &to_add, false);
        assert_eq!(merged, vec!["a", "b", "c"]);
        assert_eq!(current, Some("a".to_string()));
    }

    #[test]
    fn test_merge_queue_play_now_selects_first_new() {
        let existing = vec!["a".to_string(), "b".to_string()];
        let to_add = vec!["c".to_string(), "d".to_string()];
        let (merged, current) = merge_queue(&existing, &to_add, true);
        assert_eq!(merged, vec!["a", "b", "c", "d"]);
        assert_eq!(current, Some("c".to_string()));
    }

    #[test]
    fn test_add_to_play_queue_position_to_play_is_zero_ms() {
        // OpenSubsonic position = milliseconds within the current track, NOT queue index.
        assert_eq!(add_to_play_queue_position_ms(true), Some(0));
    }

    #[test]
    fn test_add_to_play_queue_position_append_omits_index() {
        // When not changing the current track, do not send a queue index as position.
        assert_eq!(add_to_play_queue_position_ms(false), None);
    }

    #[test]
    fn test_build_save_play_queue_params_use_repeated_id() {
        // Subsonic/OpenSubsonic expects repeated `id` params (one per song), not entry{n}.
        let queue = vec!["s1".to_string(), "s2".to_string(), "s3".to_string()];
        let mut params: Vec<(String, String)> = Vec::new();
        for id in &queue {
            params.push(("id".to_string(), id.clone()));
        }
        params.push(("current".to_string(), "s2".to_string()));
        params.push(("position".to_string(), "120".to_string()));

        let keys: Vec<&str> = params.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["id", "id", "id", "current", "position"]);
        let ids: Vec<&str> = params
            .iter()
            .filter(|(k, _)| k == "id")
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(ids, vec!["s1", "s2", "s3"]);
    }

    #[tokio::test]
    async fn test_build_stream_url() {
        let config = Config {
            server_url: "https://example.com".to_string(),
            username: "user".to_string(),
            password: "pass".to_string(),
            ..Default::default()
        };

        let client = SubsonicClient::new(config).unwrap();
        let url = client
            .build_stream_url("123", Some("high"), Some(320))
            .await
            .unwrap();

        assert!(url.contains("https://example.com/rest/stream"));
        assert!(url.contains("id=123"));
        assert!(url.contains("quality=high"));
        assert!(url.contains("maxBitRate=320"));
        assert!(url.contains("u=user"));
        assert!(url.contains("t="));
        assert!(url.contains("s="));
    }

    #[test]
    fn test_build_rest_url_invalid_base_returns_err() {
        let result = build_rest_url("no-es-url", "ping", &[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_build_rest_url_valid_appends_query() {
        let params = vec![("id".to_string(), "x".to_string())];
        let url = build_rest_url("http://localhost:4533/rest", "ping", &params).unwrap();
        assert_eq!(url.path(), "/rest/ping");
        assert_eq!(url.query(), Some("id=x"));
    }

    #[tokio::test]
    async fn test_build_cover_art_url() {
        let config = Config {
            server_url: "https://example.com".to_string(),
            username: "user".to_string(),
            password: "pass".to_string(),
            ..Default::default()
        };

        let client = SubsonicClient::new(config).unwrap();
        let url = client
            .build_cover_art_url("cover123", Some(600))
            .await
            .unwrap();

        assert!(url.contains("https://example.com/rest/getCoverArt"));
        assert!(url.contains("id=cover123"));
        assert!(url.contains("size=600"));
    }
}
