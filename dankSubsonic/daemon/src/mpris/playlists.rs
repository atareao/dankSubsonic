use zbus::{fdo, interface};

/// MPRIS Playlists implementation
#[derive(Clone)]
pub struct PlaylistsImpl;

impl PlaylistsImpl {
    pub fn new() -> Self {
        Self
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Playlists")]
impl PlaylistsImpl {
    fn activate_playlist(&self, _playlist_id: zbus::OwnedObjectPath) -> fdo::Result<()> {
        Ok(())
    }

    #[zbus(property)]
    fn playlist_count(&self) -> u32 {
        0
    }

    #[zbus(property)]
    fn orderings(&self) -> Vec<String> {
        vec!["Alphabetical".to_string()]
    }

    #[zbus(property)]
    fn active_playlist(&self) -> (bool, (zbus::OwnedObjectPath, String, String)) {
        let path = zbus::OwnedObjectPath::try_from("/").unwrap();
        (false, (path, "".to_string(), "".to_string()))
    }
}
