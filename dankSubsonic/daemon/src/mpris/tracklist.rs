use crate::subsonic::models::Track;
use std::collections::HashMap;
use std::sync::{Arc, RwLock as StdRwLock};
use tokio::sync::RwLock;
use zbus::{fdo, interface, OwnedObjectPath, OwnedVariant};

type AddTrackCb = Arc<dyn Fn(String, String) + Send + Sync>;
type RemoveTrackCb = Arc<dyn Fn(String) + Send + Sync>;
type ActivatePlaylistCb = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Default)]
struct Callbacks {
    add_track: Option<AddTrackCb>,
    remove_track: Option<RemoveTrackCb>,
    activate_playlist: Option<ActivatePlaylistCb>,
}

/// MPRIS TrackList implementation
#[derive(Clone)]
pub struct TrackListImpl {
    tracks: Arc<RwLock<Vec<Track>>>,
    callbacks: Arc<StdRwLock<Callbacks>>,
}

impl TrackListImpl {
    pub fn new() -> Self {
        Self {
            tracks: Arc::new(RwLock::new(Vec::new())),
            callbacks: Arc::new(StdRwLock::new(Callbacks::default())),
        }
    }

    pub async fn update_tracks(&self, tracks: &[Track]) {
        *self.tracks.write().await = tracks.to_vec();
    }

    pub fn set_add_track_callback(&self, cb: AddTrackCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.add_track = Some(cb);
        }
    }

    pub fn set_remove_track_callback(&self, cb: RemoveTrackCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.remove_track = Some(cb);
        }
    }

    pub fn set_activate_playlist_callback(&self, cb: ActivatePlaylistCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.activate_playlist = Some(cb);
        }
    }
}

#[interface(name = "org.mpris.MediaPlayer2.TrackList")]
impl TrackListImpl {
    fn get_tracks_metadata(
        &self,
        _track_ids: Vec<OwnedObjectPath>,
    ) -> fdo::Result<Vec<HashMap<String, OwnedVariant>>> {
        // Minimal implementation: return empty metadata list.
        Ok(Vec::new())
    }

    fn add_track(
        &self,
        uri: &str,
        after_track: OwnedObjectPath,
        _set_as_current: bool,
    ) -> fdo::Result<OwnedObjectPath> {
        let cb = self.callbacks.read().ok().and_then(|g| g.add_track.clone());
        if let Some(cb) = cb {
            cb(uri.to_string(), after_track.to_string());
        }
        OwnedObjectPath::try_from("/org/mpris/MediaPlayer2/TrackList/NoTrack")
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn remove_track(&self, track_id: OwnedObjectPath) -> fdo::Result<()> {
        let cb = self
            .callbacks
            .read()
            .ok()
            .and_then(|g| g.remove_track.clone());
        if let Some(cb) = cb {
            cb(track_id.to_string());
        }
        Ok(())
    }

    fn go_to(&self, _track_id: OwnedObjectPath) -> fdo::Result<()> {
        Ok(())
    }

    #[zbus(property)]
    fn tracks(&self) -> Vec<OwnedObjectPath> {
        Vec::new()
    }

    #[zbus(property)]
    fn can_edit_tracks(&self) -> bool {
        true
    }
}
