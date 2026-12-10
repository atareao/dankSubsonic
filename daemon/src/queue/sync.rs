use crate::mpris::{PlayerImpl, TrackListImpl};
use crate::mpv::events::MpvCommand;
use crate::mpv::MpvController;
use crate::subsonic::client::SubsonicClient;
use crate::subsonic::models::{Child, PlayQueue, Track};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tracing::{debug, info, warn};

/// Reorder a vector in-place by moving `from` to `to`.
///
/// Returns `false` when either index is out of range.
pub(crate) fn reorder<T>(v: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= v.len() || to >= v.len() {
        return false;
    }
    let item = v.remove(from);
    v.insert(to, item);
    true
}

/// Clamp an index (as i64) into the valid range for a queue of `len` items.
pub(crate) fn clamp_index(index: i64, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let idx = index.max(0) as usize;
    if idx >= len {
        len - 1
    } else {
        idx
    }
}

/// Compute the next/previous index in a queue of length `len`.
///
/// Returns `None` if there is no valid movement.
pub(crate) fn step_index(index: usize, len: usize, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if forward {
        if index + 1 < len {
            Some(index + 1)
        } else {
            None
        }
    } else if index > 0 {
        Some(index - 1)
    } else {
        None
    }
}

/// Compute the new index of the currently-playing item after moving
/// an element from `from` to `to` (remove-then-insert semantics).
pub(crate) fn moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        return to;
    }
    if from < to {
        if index > from && index <= to {
            index - 1
        } else {
            index
        }
    } else {
        // to < from
        if index >= to && index < from {
            index + 1
        } else {
            index
        }
    }
}

/// Indices (sorted descending) of `ids` that should be removed.
///
/// Descending order allows safe removal from an mpv playlist by index.
pub(crate) fn indices_to_remove(ids: &[String], remove: &[String]) -> Vec<usize> {
    let remove_set: std::collections::HashSet<_> = remove.iter().collect();
    let mut indices: Vec<usize> = ids
        .iter()
        .enumerate()
        .filter_map(|(i, id)| {
            if remove_set.contains(id) {
                Some(i)
            } else {
                None
            }
        })
        .collect();
    indices.sort_unstable();
    indices.reverse();
    indices
}

/// Convert a playback position in seconds to OpenSubsonic milliseconds.
///
/// OpenSubsonic `position` is milliseconds within the current track (not a queue index).
pub(crate) fn position_ms_from_seconds(pos_s: f64) -> u32 {
    if !pos_s.is_finite() || pos_s <= 0.0 {
        0
    } else {
        (pos_s * 1000.0).min(u32::MAX as f64) as u32
    }
}

/// Maximum wait for mpv to report a loaded track duration before seeking (restore).
pub(crate) const RESTORE_SEEK_WAIT_MS: u64 = 1500;
/// Poll interval while waiting for track duration during restore.
pub(crate) const RESTORE_SEEK_POLL_MS: u64 = 50;

/// Whether a restore seek should be attempted.
pub(crate) fn should_seek_restore(position_ms: Option<u64>) -> bool {
    matches!(position_ms, Some(ms) if ms > 0)
}

/// How the queue is being updated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueueUpdateMode {
    /// Daemon startup restore: pause, resolve server current/position, seek.
    Restore,
    /// Hot refresh/reconcile: preserve playback state, no forced pause/seek.
    Refresh,
}

/// Derived plan for a queue update (pure decision, testable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QueueUpdatePlan {
    pub start_paused: bool,
    pub final_paused: bool,
    pub seek_position_ms: Option<u64>,
    pub select_current_index: bool,
    /// Whether to rebuild the mpv playlist. Refresh avoids this to not restart playback.
    pub sync_mpv_playlist: bool,
}

/// Decide update behavior by mode (single source of truth).
pub(crate) fn update_plan(mode: QueueUpdateMode, position_ms: Option<u64>) -> QueueUpdatePlan {
    match mode {
        QueueUpdateMode::Restore => QueueUpdatePlan {
            start_paused: true,
            final_paused: true,
            seek_position_ms: if should_seek_restore(position_ms) {
                position_ms
            } else {
                None
            },
            select_current_index: true,
            sync_mpv_playlist: true,
        },
        QueueUpdateMode::Refresh => QueueUpdatePlan {
            start_paused: false,
            final_paused: false,
            seek_position_ms: None,
            select_current_index: false,
            // Do not rebuild/reload mpv playlist on hot refresh: that would pause/reset playback.
            sync_mpv_playlist: false,
        },
    }
}

/// Resolve the current queue index from the `current` track id returned by the server.
///
/// Falls back to 0 when `current` is missing or not found (or queue is empty).
pub(crate) fn resolve_current_index(entry_ids: &[String], current: Option<&str>) -> usize {
    current
        .and_then(|id| entry_ids.iter().position(|entry_id| entry_id == id))
        .unwrap_or(0)
}

/// Resolve index during a hot refresh: preserve the previously-current track by id
/// if it still exists; otherwise clamp the previous index to the new queue bounds.
pub(crate) fn resolve_refresh_index(
    prev_ids: &[String],
    prev_index: usize,
    new_ids: &[String],
) -> usize {
    if new_ids.is_empty() {
        return 0;
    }
    prev_ids
        .get(prev_index)
        .and_then(|id| new_ids.iter().position(|tid| tid == id))
        .unwrap_or_else(|| prev_index.min(new_ids.len().saturating_sub(1)))
}

/// Wait (bounded) until mpv reports a known duration for the loaded track.
///
/// On timeout logs a warning and returns so the caller can still attempt a
/// best-effort seek.
async fn wait_for_mpv_track(mpv: &MpvController) {
    let deadline =
        tokio::time::Instant::now() + std::time::Duration::from_millis(RESTORE_SEEK_WAIT_MS);
    loop {
        if mpv.get_state().await.duration > 0.0 {
            return;
        }
        if tokio::time::Instant::now() >= deadline {
            warn!(
                "restore: mpv duration not ready after {}ms, seeking best-effort",
                RESTORE_SEEK_WAIT_MS
            );
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(RESTORE_SEEK_POLL_MS)).await;
    }
}

/// Queue synchronization between Subsonic, MPRIS, and mpv
pub struct QueueSync {
    subsonic: Arc<SubsonicClient>,
    mpv: Arc<MpvController>,
    mpris_player: Arc<PlayerImpl>,
    mpris_tracklist: Arc<TrackListImpl>,
    /// Current queue track IDs (source of truth)
    current_queue: Arc<RwLock<Vec<String>>>,
    /// Current track index in queue
    current_index: Arc<RwLock<usize>>,
    /// Metadata cache for track ids
    metadata: Arc<RwLock<HashMap<String, Child>>>,
    /// Whether sync is in progress (to avoid loops)
    syncing: Arc<RwLock<bool>>,
    /// Serializes queue mutations (snapshot + mpv + local state).
    op_lock: Arc<Mutex<()>>,
}

impl QueueSync {
    pub fn new(
        subsonic: Arc<SubsonicClient>,
        mpv: Arc<MpvController>,
        mpris_player: Arc<PlayerImpl>,
        mpris_tracklist: Arc<TrackListImpl>,
    ) -> Self {
        Self {
            subsonic,
            mpv,
            mpris_player,
            mpris_tracklist,
            current_queue: Arc::new(RwLock::new(Vec::new())),
            current_index: Arc::new(RwLock::new(0)),
            metadata: Arc::new(RwLock::new(HashMap::new())),
            syncing: Arc::new(RwLock::new(false)),
            op_lock: Arc::new(Mutex::new(())),
        }
    }

    /// Initialize queue from Subsonic play queue
    pub async fn initialize(&self) -> Result<()> {
        info!("Initializing queue sync");
        let _op = self.op_lock.lock().await;

        // Enforce pause BEFORE loading to avoid any audible blip on startup.
        let _ = self.mpv.set_pause(true).await;

        let queue = self.subsonic.get_play_queue().await?;
        self.update_from_subsonic_locked(&queue, QueueUpdateMode::Restore)
            .await?;

        // Reinforce pause (no autoplay on daemon startup).
        let _ = self.mpv.set_pause(true).await;

        Ok(())
    }

    /// Update local state from Subsonic play queue (caller holds op_lock).
    async fn update_from_subsonic_locked(
        &self,
        queue: &PlayQueue,
        mode: QueueUpdateMode,
    ) -> Result<()> {
        {
            let mut syncing = self.syncing.write().await;
            if *syncing {
                return Ok(()); // Already syncing
            }
            *syncing = true;
        }

        let result = async {
            let plan = update_plan(mode, queue.position);
            let track_ids: Vec<String> = queue.entry.iter().map(|e| e.child.id.clone()).collect();

            // Resolve current index: Restore uses server `current`; Refresh
            // preserves the previously-current track by id when still present.
            let current_index = match mode {
                QueueUpdateMode::Restore => {
                    resolve_current_index(&track_ids, queue.current.as_deref())
                }
                QueueUpdateMode::Refresh => {
                    let prev_index = *self.current_index.read().await;
                    let prev_ids = self.current_queue.read().await.clone();
                    resolve_refresh_index(&prev_ids, prev_index, &track_ids)
                }
            };

            {
                let mut meta = self.metadata.write().await;
                for entry in &queue.entry {
                    meta.insert(entry.child.id.clone(), entry.child.clone());
                }
            }
            {
                let mut current_queue = self.current_queue.write().await;
                *current_queue = track_ids.clone();
            }

            // Convert to Tracks for MPRIS
            let tracks: Vec<Track> = queue.entry.iter().map(|e| Track::from(&e.child)).collect();

            // Update MPRIS TrackList
            self.mpris_tracklist.update_tracks(&tracks).await;

            // Update MPRIS Player metadata for the resolved current track.
            let current_track = track_ids
                .get(current_index)
                .and_then(|id| queue.entry.iter().find(|e| e.child.id == *id));
            if let Some(entry) = current_track {
                self.mpris_player
                    .update_metadata(Some(&Track::from(&entry.child)))
                    .await;
            } else {
                self.mpris_player.update_metadata(None).await;
            }
            *self.current_index.write().await = current_index;

            if plan.sync_mpv_playlist {
                // Sync to mpv playlist (no queue lock held across IO).
                self.sync_to_mpv(&track_ids, plan.start_paused).await?;

                // Restore only: select the resolved track in mpv (sync_to_mpv
                // loads the first track).
                if plan.select_current_index && current_index > 0 && current_index < track_ids.len()
                {
                    self.mpv.play_index(current_index).await?;
                }
            }

            // Restore only: seek to queue.position (best-effort; a failed seek
            // must not abort the restore).
            if let Some(position_ms) = plan.seek_position_ms {
                wait_for_mpv_track(&self.mpv).await;
                let seek_seconds = position_ms as f64 / 1000.0;
                if let Err(e) = self.mpv.seek_to_seconds(seek_seconds).await {
                    warn!(
                        "restore: seek to {}ms failed (best-effort): {}",
                        position_ms, e
                    );
                }
            }

            if plan.final_paused {
                let _ = self.mpv.set_pause(true).await;
            }

            Ok(())
        }
        .await;

        *self.syncing.write().await = false;
        result
    }

    /// Update local state from Subsonic play queue.
    async fn update_from_subsonic(&self, queue: &PlayQueue, mode: QueueUpdateMode) -> Result<()> {
        let _op = self.op_lock.lock().await;
        self.update_from_subsonic_locked(queue, mode).await
    }

    /// Sync queue to mpv playlist.
    ///
    /// When `start_paused` is true, pause is enforced before/after loading the
    /// first track to avoid an audible playback blip (restore path).
    async fn sync_to_mpv(&self, track_ids: &[String], start_paused: bool) -> Result<()> {
        // Clear mpv playlist
        self.mpv.clear_playlist().await?;

        if start_paused {
            // Ensure mpv is paused before loading any file.
            let _ = self.mpv.set_pause(true).await;
        }

        // Add all tracks
        for (index, track_id) in track_ids.iter().enumerate() {
            let stream_url = self
                .subsonic
                .build_stream_url(track_id, Some("high"), Some(320))
                .await?;

            if index == 0 {
                // First track: load (may start playback depending on mpv state).
                self.mpv.load_file(&stream_url).await?;
                if start_paused {
                    // Reinforce pause immediately after load to prevent blip.
                    let _ = self.mpv.set_pause(true).await;
                }
            } else {
                // Subsequent tracks: append
                self.mpv.append_file(&stream_url).await?;
            }
        }

        debug!("Synced {} tracks to mpv", track_ids.len());
        Ok(())
    }

    /// Save current queue to Subsonic play queue
    async fn save_play_queue(&self) -> Result<()> {
        // Take a snapshot and drop the read locks before doing IO (mpv state / HTTP).
        // Callers that mutate/persist the queue hold `op_lock`, which serializes
        // writers; this function itself does not take `op_lock`.
        let (current_queue, current_id): (Vec<String>, Option<String>) = {
            let current_queue = self.current_queue.read().await;
            let current_index = *self.current_index.read().await;
            if current_queue.is_empty() {
                return Ok(());
            }
            let current_id = if current_index < current_queue.len() {
                Some(current_queue[current_index].clone())
            } else {
                None
            };
            (current_queue.clone(), current_id)
        };

        // `position` is milliseconds within the current track (not a queue index).
        let mpv_state = self.mpv.get_state().await;
        let position_ms = position_ms_from_seconds(mpv_state.position);
        self.subsonic
            .save_play_queue(&current_queue, current_id.as_deref(), Some(position_ms))
            .await?;
        debug!("Saved play queue to Subsonic");
        Ok(())
    }

    async fn cache_track_metadata(&self, id: &str) -> Result<Child> {
        if let Some(child) = self.metadata.read().await.get(id).cloned() {
            return Ok(child);
        }
        let child = self.subsonic.get_song(id).await?;
        self.metadata
            .write()
            .await
            .insert(id.to_string(), child.clone());
        Ok(child)
    }

    async fn cache_tracks_metadata(&self, ids: &[String]) {
        for id in ids {
            if self.metadata.read().await.contains_key(id) {
                continue;
            }
            if let Ok(child) = self.subsonic.get_song(id).await {
                self.metadata.write().await.insert(id.clone(), child);
            }
        }
    }

    async fn save_play_queue_best_effort(&self) {
        if let Err(e) = self.save_play_queue().await {
            warn!("savePlayQueue best-effort failed: {}", e);
        }
    }

    async fn update_mpris_for_current(&self, id: &str) {
        if let Ok(child) = self.cache_track_metadata(id).await {
            let track = Track::from(&child);
            self.mpris_player.update_metadata(Some(&track)).await;
        }
    }

    async fn load_queue_into_mpv(&self, ids: &[String]) -> Result<()> {
        self.mpv.clear_playlist().await?;
        for (index, track_id) in ids.iter().enumerate() {
            let stream_url = self
                .subsonic
                .build_stream_url(track_id, Some("high"), Some(320))
                .await?;
            if index == 0 {
                self.mpv.load_file(&stream_url).await?;
            } else {
                self.mpv.append_file(&stream_url).await?;
            }
        }
        debug!("Synced {} tracks to mpv", ids.len());
        Ok(())
    }

    /// Play a single track now (replaces local queue).
    pub async fn play_now(&self, id: &str) -> Result<()> {
        let _op = self.op_lock.lock().await;
        {
            let mut current_queue = self.current_queue.write().await;
            *current_queue = vec![id.to_string()];
            *self.current_index.write().await = 0;
        }
        let _ = self.cache_track_metadata(id).await;
        self.load_queue_into_mpv(&[id.to_string()]).await?;
        self.mpv.play().await?;
        self.update_mpris_for_current(id).await;
        self.save_play_queue_best_effort().await;
        Ok(())
    }

    /// Replace queue with ids and start playing the first.
    pub async fn set_queue_and_play(&self, ids: &[String]) -> Result<()> {
        let _op = self.op_lock.lock().await;
        if ids.is_empty() {
            return Ok(());
        }
        {
            let mut current_queue = self.current_queue.write().await;
            *current_queue = ids.to_vec();
            *self.current_index.write().await = 0;
        }
        self.cache_tracks_metadata(ids).await;
        self.load_queue_into_mpv(ids).await?;
        self.mpv.play().await?;
        self.update_mpris_for_current(&ids[0]).await;

        // Update MPRIS tracklist from cached metadata (best effort).
        let mut tracks = Vec::new();
        let meta = self.metadata.read().await;
        for id in ids {
            if let Some(child) = meta.get(id) {
                tracks.push(Track::from(child));
            }
        }
        drop(meta);
        if !tracks.is_empty() {
            self.mpris_tracklist.update_tracks(&tracks).await;
        }

        self.save_play_queue_best_effort().await;
        Ok(())
    }

    /// Append tracks to the local queue without interrupting playback.
    pub async fn append_tracks(&self, ids: &[String]) -> Result<()> {
        let _op = self.op_lock.lock().await;
        if ids.is_empty() {
            return Ok(());
        }
        let mut new_ids: Vec<String> = Vec::new();
        {
            let mut current_queue = self.current_queue.write().await;
            for id in ids {
                if !current_queue.iter().any(|existing| existing == id) {
                    current_queue.push(id.clone());
                    new_ids.push(id.clone());
                }
            }
        }
        if new_ids.is_empty() {
            return Ok(());
        }
        self.cache_tracks_metadata(&new_ids).await;
        for id in &new_ids {
            let stream_url = self
                .subsonic
                .build_stream_url(id, Some("high"), Some(320))
                .await?;
            self.mpv.append_file(&stream_url).await?;
        }
        self.save_play_queue_best_effort().await;
        Ok(())
    }

    /// Add tracks to queue (from MPRIS AddTrack or HTTP API)
    pub async fn add_tracks(&self, track_ids: &[String], play_now: bool) -> Result<()> {
        if play_now {
            self.set_queue_and_play(track_ids).await
        } else {
            self.append_tracks(track_ids).await
        }
    }

    /// Move a track within the local queue.
    pub async fn move_track(&self, from: usize, to: usize) -> Result<()> {
        let _op = self.op_lock.lock().await;

        let (new_index, track_id, ids_snapshot) = {
            let mut current_queue = self.current_queue.write().await;
            let len = current_queue.len();
            if from >= len || to >= len {
                return Err(anyhow::anyhow!("Invalid indices"));
            }
            if !reorder(&mut current_queue, from, to) {
                return Err(anyhow::anyhow!("Invalid indices"));
            }

            let old_index = *self.current_index.read().await;
            let new_index = moved_index(old_index, from, to);
            *self.current_index.write().await = new_index;

            let track_id = current_queue.get(new_index).cloned();
            (new_index, track_id, current_queue.clone())
        };
        let _ = new_index;

        // Keep mpv playlist in sync with the new local order.
        if let Err(e) = self.mpv.move_in_playlist(from, to).await {
            // Reconcile the mpv playlist with the local queue.
            let _ = self.load_queue_into_mpv(&ids_snapshot).await;
            return Err(e);
        }

        // Update MPRIS metadata for the (possibly moved) current track.
        if let Some(id) = track_id {
            self.update_mpris_for_current(&id).await;
        }

        self.save_play_queue_best_effort().await;
        Ok(())
    }

    async fn current_track_info_for(
        &self,
        id: &str,
    ) -> Option<crate::http::state::CurrentTrackInfo> {
        let child = match self.cache_track_metadata(id).await {
            Ok(c) => c,
            Err(_) => Child {
                id: id.to_string(),
                parent: String::new(),
                is_dir: false,
                title: id.to_string(),
                album: None,
                artist: None,
                track: None,
                year: None,
                genre: None,
                cover_art: None,
                size: None,
                content_type: None,
                suffix: None,
                duration: None,
                bit_rate: None,
                path: None,
                play_count: 0,
                created: String::new(),
                starred: String::new(),
                album_id: None,
                artist_id: None,
                child_type: None,
            },
        };
        Some(crate::http::state::CurrentTrackInfo {
            id: child.id.clone(),
            title: child.title.clone(),
            artist: child.artist.clone().unwrap_or_default(),
            album: child.album.clone().unwrap_or_default(),
            cover_art_id: child.cover_art.clone(),
            duration_ms: (child.duration.unwrap_or(0) as i64) * 1000,
        })
    }

    /// Return the current track's info (if any) without reloading mpv.
    ///
    /// Uses the metadata cache; falls back to `get_song`.
    pub async fn on_track_started(&self) -> Option<crate::http::state::CurrentTrackInfo> {
        let ids = self.current_queue.read().await.clone();
        let idx = *self.current_index.read().await;
        if idx >= ids.len() {
            return None;
        }
        let id = ids[idx].clone();
        let info = self.current_track_info_for(&id).await;
        if let Some(ref i) = info {
            self.mpris_player
                .update_metadata(Some(&Track {
                    id: i.id.clone(),
                    title: i.title.clone(),
                    artist: i.artist.clone(),
                    album: i.album.clone(),
                    album_id: None,
                    artist_id: None,
                    duration: i.duration_ms * 1000,
                    track_number: None,
                    cover_art_id: i.cover_art_id.clone(),
                    path: None,
                    bit_rate: None,
                    content_type: None,
                }))
                .await;
        }
        info
    }

    /// Set the current index (clamped to the queue length).
    ///
    /// Returns `true` if the index actually changed.
    pub async fn set_index(&self, index: i64) -> bool {
        let len = self.current_queue.read().await.len();
        let index = clamp_index(index, len);
        let mut current = self.current_index.write().await;
        if *current == index {
            return false;
        }
        *current = index;
        true
    }

    /// Build a PlayQueue snapshot from local state.
    pub async fn snapshot(&self) -> PlayQueue {
        let ids = self.current_queue.read().await.clone();
        let current_index = *self.current_index.read().await;
        let mut entry = Vec::new();
        for id in &ids {
            let child = match self.cache_track_metadata(id).await {
                Ok(c) => c,
                Err(_) => Child {
                    id: id.clone(),
                    parent: String::new(),
                    is_dir: false,
                    title: id.clone(),
                    album: None,
                    artist: None,
                    track: None,
                    year: None,
                    genre: None,
                    cover_art: None,
                    size: None,
                    content_type: None,
                    suffix: None,
                    duration: None,
                    bit_rate: None,
                    path: None,
                    play_count: 0,
                    created: String::new(),
                    starred: String::new(),
                    album_id: None,
                    artist_id: None,
                    child_type: None,
                },
            };
            entry.push(crate::subsonic::models::PlayQueueEntry { child });
        }
        let current = ids.get(current_index).cloned();
        PlayQueue {
            entry,
            current,
            position: None,
            username: None,
            changed: None,
            changed_by: None,
        }
    }

    /// Remove tracks from queue.
    ///
    /// Removes from mpv only the tracks to remove, in descending index
    /// order (so later removals do not shift earlier indices). Does not
    /// reload the whole playlist unless the queue became empty.
    pub async fn remove_tracks(&self, track_ids: &[String]) -> Result<()> {
        let _op = self.op_lock.lock().await;

        // Consistent snapshot under op_lock.
        let ids = self.current_queue.read().await.clone();
        let indices = indices_to_remove(&ids, track_ids);
        if indices.is_empty() {
            // Nothing to remove; still clean metadata/cache best-effort.
            {
                let mut meta = self.metadata.write().await;
                for id in track_ids {
                    meta.remove(id);
                }
            }
            self.save_play_queue_best_effort().await;
            return Ok(());
        }

        // Remove from mpv first (descending indices). On failure, reconcile.
        for &idx in &indices {
            let cmd = MpvCommand::playlist_remove(idx as i32);
            if let Err(e) = self.mpv.send_command(cmd).await {
                // Reconcile: reload mpv from the current (unchanged) local queue.
                let _ = self.load_queue_into_mpv(&ids).await;
                return Err(e);
            }
        }

        // Update local state after mpv removals succeeded.
        {
            let mut current_queue = self.current_queue.write().await;
            current_queue.retain(|id| !track_ids.contains(id));
        }
        {
            let mut meta = self.metadata.write().await;
            for id in track_ids {
                meta.remove(id);
            }
        }

        // Adjust and clamp the current index: tracks removed before it shift it left.
        let len = self.current_queue.read().await.len();
        let old_index = *self.current_index.read().await;
        let removed_before = indices.iter().filter(|&&i| i < old_index).count();
        let adjusted = old_index.saturating_sub(removed_before) as i64;
        *self.current_index.write().await = clamp_index(adjusted, len);

        // Minimal resync only if the queue became empty.
        if self.current_queue.read().await.is_empty() {
            self.load_queue_into_mpv(&[]).await?;
        }

        self.save_play_queue_best_effort().await;
        Ok(())
    }

    /// Get current queue
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub async fn get_queue(&self) -> Vec<String> {
        self.current_queue.read().await.clone()
    }

    /// Current queue length (cheap, no network).
    #[allow(dead_code)]
    pub async fn len(&self) -> usize {
        self.current_queue.read().await.len()
    }

    /// Get current index
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub async fn get_current_index(&self) -> usize {
        *self.current_index.read().await
    }

    pub async fn next(&self) -> Result<Option<crate::http::state::CurrentTrackInfo>> {
        let _op = self.op_lock.lock().await;
        let q = self.current_queue.read().await.clone();
        let len = q.len();
        let idx = *self.current_index.read().await;
        let target = match step_index(idx, len, true) {
            Some(t) => t,
            None => return Ok(None),
        };
        let track_id = q[target].clone();
        self.mpv.play_index(target).await?;
        *self.current_index.write().await = target;
        let info = self.current_track_info_for(&track_id).await;
        if let Some(ref i) = info {
            self.mpris_player
                .update_metadata(Some(&Track {
                    id: i.id.clone(),
                    title: i.title.clone(),
                    artist: i.artist.clone(),
                    album: i.album.clone(),
                    album_id: None,
                    artist_id: None,
                    duration: i.duration_ms * 1000,
                    track_number: None,
                    cover_art_id: i.cover_art_id.clone(),
                    path: None,
                    bit_rate: None,
                    content_type: None,
                }))
                .await;
        }
        self.save_play_queue_best_effort().await;
        Ok(info)
    }

    pub async fn previous(&self) -> Result<Option<crate::http::state::CurrentTrackInfo>> {
        let _op = self.op_lock.lock().await;
        let q = self.current_queue.read().await.clone();
        let len = q.len();
        let idx = *self.current_index.read().await;
        let target = match step_index(idx, len, false) {
            Some(t) => t,
            None => return Ok(None),
        };
        let track_id = q[target].clone();
        self.mpv.play_index(target).await?;
        *self.current_index.write().await = target;
        let info = self.current_track_info_for(&track_id).await;
        if let Some(ref i) = info {
            self.mpris_player
                .update_metadata(Some(&Track {
                    id: i.id.clone(),
                    title: i.title.clone(),
                    artist: i.artist.clone(),
                    album: i.album.clone(),
                    album_id: None,
                    artist_id: None,
                    duration: i.duration_ms * 1000,
                    track_number: None,
                    cover_art_id: i.cover_art_id.clone(),
                    path: None,
                    bit_rate: None,
                    content_type: None,
                }))
                .await;
        }
        self.save_play_queue_best_effort().await;
        Ok(info)
    }

    #[allow(dead_code)]
    pub async fn refresh_from_subsonic(&self) -> Result<()> {
        let queue = self.subsonic.get_play_queue().await?;
        self.update_from_subsonic(&queue, QueueUpdateMode::Refresh)
            .await
    }

    pub async fn add_track(&self, id: &str, _after_track_id: String) -> Result<()> {
        self.add_tracks(&[id.to_string()], false).await
    }

    pub async fn remove_track(&self, track_id: &str) -> Result<()> {
        // track_id may be an object path; extract last segment if needed
        let id = track_id.rsplit('/').next().unwrap_or(track_id).to_string();
        self.remove_tracks(&[id]).await
    }

    pub async fn activate_playlist(&self, _playlist_id: &str) -> Result<()> {
        // Not implemented; noop for compile.
        Ok(())
    }
}

impl Clone for QueueSync {
    fn clone(&self) -> Self {
        Self {
            subsonic: self.subsonic.clone(),
            mpv: self.mpv.clone(),
            mpris_player: self.mpris_player.clone(),
            mpris_tracklist: self.mpris_tracklist.clone(),
            current_queue: self.current_queue.clone(),
            current_index: self.current_index.clone(),
            metadata: self.metadata.clone(),
            syncing: self.syncing.clone(),
            op_lock: self.op_lock.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reorder_moves_element() {
        let mut v = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert!(reorder(&mut v, 0, 2));
        assert_eq!(v, vec!["b", "c", "a"]);
    }

    #[test]
    fn test_reorder_out_of_range_returns_false() {
        let mut v = vec!["a".to_string(), "b".to_string()];
        assert!(!reorder(&mut v, 0, 5));
        assert_eq!(v, vec!["a", "b"]);
    }

    #[test]
    fn test_clamp_index() {
        assert_eq!(clamp_index(-1, 3), 0);
        assert_eq!(clamp_index(5, 3), 2);
        assert_eq!(clamp_index(1, 3), 1);
        assert_eq!(clamp_index(0, 0), 0);
    }

    #[test]
    fn test_step_index_forward() {
        assert_eq!(step_index(0, 3, true), Some(1));
        assert_eq!(step_index(1, 3, true), Some(2));
        assert_eq!(step_index(2, 3, true), None);
        assert_eq!(step_index(0, 0, true), None);
    }

    #[test]
    fn test_step_index_backward() {
        assert_eq!(step_index(1, 3, false), Some(0));
        assert_eq!(step_index(0, 3, false), None);
        assert_eq!(step_index(0, 0, false), None);
    }

    #[test]
    fn test_indices_to_remove_is_descending() {
        let ids = vec![
            "a".to_string(),
            "b".to_string(),
            "c".to_string(),
            "d".to_string(),
        ];
        let remove = vec!["c".to_string(), "a".to_string()];
        assert_eq!(indices_to_remove(&ids, &remove), vec![2, 0]);
    }

    #[test]
    fn test_indices_to_remove_ignores_missing() {
        let ids = vec!["a".to_string(), "b".to_string()];
        let remove = vec!["z".to_string()];
        assert!(indices_to_remove(&ids, &remove).is_empty());
    }

    #[test]
    fn test_moved_index() {
        // moving the current item itself
        assert_eq!(moved_index(0, 0, 2), 2);
        // item moved from before to after current
        assert_eq!(moved_index(2, 0, 3), 1);
        // item moved from after to before current
        assert_eq!(moved_index(1, 3, 0), 2);
        // move does not affect unrelated index
        assert_eq!(moved_index(1, 2, 3), 1);
        // move current downward inside range
        assert_eq!(moved_index(1, 1, 3), 3);
    }

    #[test]
    fn test_position_ms_from_seconds_is_ms() {
        // OpenSubsonic position is ms within the current track (not a queue index).
        assert_eq!(position_ms_from_seconds(12.5), 12500);
        assert_eq!(position_ms_from_seconds(0.0), 0);
    }

    #[test]
    fn test_position_ms_from_seconds_rejects_non_finite_and_negative() {
        assert_eq!(position_ms_from_seconds(f64::NAN), 0);
        assert_eq!(position_ms_from_seconds(f64::INFINITY), 0);
        assert_eq!(position_ms_from_seconds(f64::NEG_INFINITY), 0);
        assert_eq!(position_ms_from_seconds(-1.0), 0);
    }

    #[test]
    fn test_position_ms_from_seconds_clamps_huge() {
        assert_eq!(position_ms_from_seconds(1e30), u32::MAX);
    }

    #[test]
    fn test_resolve_current_index_by_id() {
        let ids = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(resolve_current_index(&ids, Some("b")), 1);
        assert_eq!(resolve_current_index(&ids, Some("zzz")), 0);
        assert_eq!(resolve_current_index(&ids, None), 0);
        assert_eq!(resolve_current_index(&[], Some("a")), 0);
    }

    #[test]
    fn test_should_seek_restore_only_when_position_positive() {
        assert!(should_seek_restore(Some(53000)));
        assert!(!should_seek_restore(Some(0)));
        assert!(!should_seek_restore(None));
    }

    #[test]
    fn test_update_plan_restore_has_pause_and_seek() {
        let plan = update_plan(QueueUpdateMode::Restore, Some(53000));
        assert!(plan.start_paused);
        assert!(plan.final_paused);
        assert!(plan.select_current_index);
        assert!(plan.sync_mpv_playlist);
        assert_eq!(plan.seek_position_ms, Some(53000));
    }

    #[test]
    fn test_update_plan_restore_without_position_no_seek() {
        let plan = update_plan(QueueUpdateMode::Restore, None);
        assert!(plan.start_paused);
        assert!(plan.final_paused);
        assert!(plan.select_current_index);
        assert!(plan.sync_mpv_playlist);
        assert_eq!(plan.seek_position_ms, None);
    }

    #[test]
    fn test_update_plan_restore_position_zero_no_seek() {
        let plan = update_plan(QueueUpdateMode::Restore, Some(0));
        assert!(plan.start_paused);
        assert!(plan.final_paused);
        assert_eq!(plan.seek_position_ms, None);
        // position > 0 does seek (covered by restore_has_pause_and_seek)
        let plan2 = update_plan(QueueUpdateMode::Restore, Some(1));
        assert_eq!(plan2.seek_position_ms, Some(1));
    }

    #[test]
    fn test_update_plan_refresh_has_no_pause_no_seek() {
        let plan = update_plan(QueueUpdateMode::Refresh, Some(53000));
        assert!(!plan.start_paused);
        assert!(!plan.final_paused);
        assert!(!plan.select_current_index);
        assert_eq!(plan.seek_position_ms, None);
        assert!(!plan.sync_mpv_playlist);
    }

    #[test]
    fn test_resolve_refresh_index_preserves_current_track() {
        let old = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let new = vec!["x".to_string(), "b".to_string(), "y".to_string()];
        // was on b (index 1) -> should resolve to b (index 1) in new list
        assert_eq!(resolve_refresh_index(&old, 1, &new), 1);
    }

    #[test]
    fn test_resolve_refresh_index_falls_back_when_missing() {
        let old = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let new = vec!["x".to_string(), "y".to_string()];
        // b is gone, prev index 1 is still in range -> keep clamped
        assert_eq!(resolve_refresh_index(&old, 1, &new), 1);
        // out of range clamps to last
        let new2 = vec!["x".to_string()];
        assert_eq!(resolve_refresh_index(&old, 2, &new2), 0);
    }

    #[test]
    fn test_resolve_refresh_index_empty_or_no_prev() {
        let empty: Vec<String> = vec![];
        let new = vec!["x".to_string()];
        assert_eq!(resolve_refresh_index(&empty, 0, &new), 0);
        assert_eq!(resolve_refresh_index(&new, 0, &empty), 0);
        let ids = vec!["a".to_string()];
        assert_eq!(resolve_refresh_index(&empty, 0, &ids), 0);
    }
}
