use std::sync::{Arc, RwLock as StdRwLock};
use zbus::{fdo, interface};

type QuitCb = Arc<dyn Fn() + Send + Sync>;
type RaiseCb = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Callbacks {
    quit: Option<QuitCb>,
    raise: Option<RaiseCb>,
}

/// MPRIS MediaPlayer2 implementation
#[derive(Clone)]
pub struct MediaPlayer2Impl {
    callbacks: Arc<StdRwLock<Callbacks>>,
}

impl MediaPlayer2Impl {
    pub fn new() -> Self {
        Self {
            callbacks: Arc::new(StdRwLock::new(Callbacks::default())),
        }
    }

    pub fn set_quit_callback(&self, cb: QuitCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.quit = Some(cb);
        }
    }

    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn set_raise_callback(&self, cb: RaiseCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.raise = Some(cb);
        }
    }
}

#[interface(name = "org.mpris.MediaPlayer2")]
impl MediaPlayer2Impl {
    fn raise(&self) -> fdo::Result<()> {
        if let Ok(g) = self.callbacks.read() {
            if let Some(cb) = &g.raise {
                cb();
            }
        }
        Ok(())
    }

    fn quit(&self) -> fdo::Result<()> {
        if let Ok(g) = self.callbacks.read() {
            if let Some(cb) = &g.quit {
                cb();
            }
        }
        Ok(())
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn identity(&self) -> String {
        "Dank Subsonic".to_string()
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![
            "subsonic".to_string(),
            "http".to_string(),
            "https".to_string(),
        ]
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![
            "audio/mpeg".to_string(),
            "audio/flac".to_string(),
            "audio/ogg".to_string(),
        ]
    }
}
