use crate::subsonic::models::Track;
use std::collections::HashMap;
use std::sync::{Arc, RwLock as StdRwLock};
use tokio::sync::RwLock;
use zbus::{fdo, interface, zvariant::OwnedVariant, ObjectPath};

/// Ruta D-Bus del objeto MPRIS (interfaz `org.mpris.MediaPlayer2.Player`).
pub(crate) const MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

type PlayCb = Arc<dyn Fn() + Send + Sync>;
type PauseCb = Arc<dyn Fn() + Send + Sync>;
type PlayPauseCb = Arc<dyn Fn() + Send + Sync>;
type StopCb = Arc<dyn Fn() + Send + Sync>;
type NextCb = Arc<dyn Fn() + Send + Sync>;
type PreviousCb = Arc<dyn Fn() + Send + Sync>;
type SeekCb = Arc<dyn Fn(i64) + Send + Sync>;
type SetPositionCb = Arc<dyn Fn(String, i64) + Send + Sync>;
type OpenUriCb = Arc<dyn Fn(String) + Send + Sync>;
type VolumeCb = Arc<dyn Fn(f64) + Send + Sync>;
type ShuffleCb = Arc<dyn Fn(bool) + Send + Sync>;
type LoopStatusCb = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Default)]
struct PlayerCallbacks {
    play: Option<PlayCb>,
    pause: Option<PauseCb>,
    play_pause: Option<PlayPauseCb>,
    stop: Option<StopCb>,
    next: Option<NextCb>,
    previous: Option<PreviousCb>,
    seek: Option<SeekCb>,
    set_position: Option<SetPositionCb>,
    open_uri: Option<OpenUriCb>,
    volume: Option<VolumeCb>,
    shuffle: Option<ShuffleCb>,
    loop_status: Option<LoopStatusCb>,
}

/// Propiedad MPRIS cuyo cambio debe notificarse con `PropertiesChanged`.
#[derive(Clone, Copy)]
enum PropertyChange {
    PlaybackStatus,
    Metadata,
    LoopStatus,
    Shuffle,
    Volume,
}

/// MPRIS Player implementation
#[derive(Clone)]
pub struct PlayerImpl {
    playback_status: Arc<RwLock<String>>,
    loop_status: Arc<RwLock<String>>,
    rate: Arc<RwLock<f64>>,
    shuffle: Arc<RwLock<bool>>,
    metadata: Arc<RwLock<HashMap<String, OwnedVariant>>>,
    volume: Arc<RwLock<f64>>,
    position_us: Arc<RwLock<i64>>,
    can_go_next: Arc<RwLock<bool>>,
    can_go_previous: Arc<RwLock<bool>>,
    can_play: Arc<RwLock<bool>>,
    can_pause: Arc<RwLock<bool>>,
    can_seek: Arc<RwLock<bool>>,
    can_control: Arc<RwLock<bool>>,
    callbacks: Arc<StdRwLock<PlayerCallbacks>>,
    signal_emitter: Arc<StdRwLock<Option<zbus::object_server::SignalEmitter<'static>>>>,
}

impl PlayerImpl {
    pub fn new() -> Self {
        Self {
            playback_status: Arc::new(RwLock::new("Stopped".to_string())),
            loop_status: Arc::new(RwLock::new("None".to_string())),
            rate: Arc::new(RwLock::new(1.0)),
            shuffle: Arc::new(RwLock::new(false)),
            metadata: Arc::new(RwLock::new(HashMap::new())),
            volume: Arc::new(RwLock::new(1.0)),
            position_us: Arc::new(RwLock::new(0)),
            can_go_next: Arc::new(RwLock::new(true)),
            can_go_previous: Arc::new(RwLock::new(true)),
            can_play: Arc::new(RwLock::new(true)),
            can_pause: Arc::new(RwLock::new(true)),
            can_seek: Arc::new(RwLock::new(true)),
            can_control: Arc::new(RwLock::new(true)),
            callbacks: Arc::new(StdRwLock::new(PlayerCallbacks::default())),
            signal_emitter: Arc::new(StdRwLock::new(None)),
        }
    }

    pub fn set_signal_emitter(&self, emitter: zbus::object_server::SignalEmitter<'static>) {
        *self
            .signal_emitter
            .write()
            .expect("signal_emitter lock poisoned") = Some(emitter);
    }

    async fn emit_property_change(&self, which: PropertyChange) {
        let emitter = self
            .signal_emitter
            .read()
            .expect("signal_emitter lock poisoned")
            .clone();
        let Some(emitter) = emitter else {
            tracing::debug!("signal_emitter aún no asociado; se omite PropertiesChanged");
            return;
        };
        let res = match which {
            PropertyChange::PlaybackStatus => self.playback_status_changed(&emitter).await,
            PropertyChange::Metadata => self.metadata_changed(&emitter).await,
            PropertyChange::LoopStatus => self.loop_status_changed(&emitter).await,
            PropertyChange::Shuffle => self.shuffle_changed(&emitter).await,
            PropertyChange::Volume => self.volume_changed(&emitter).await,
        };
        if let Err(e) = res {
            tracing::warn!("no se pudo emitir PropertiesChanged: {e}");
        }
    }

    pub async fn set_playback_status(&self, status: &str) {
        *self.playback_status.write().await = status.to_string();
        self.emit_property_change(PropertyChange::PlaybackStatus)
            .await;
    }

    /// Public API for external callers; emits `PropertiesChanged` for `LoopStatus`.
    #[allow(
        dead_code,
        reason = "public API, may be called by external integrations"
    )]
    pub async fn set_loop_status_value(&self, status: &str) {
        *self.loop_status.write().await = status.to_string();
        self.emit_property_change(PropertyChange::LoopStatus).await;
    }

    pub async fn set_volume_value(&self, vol: f64) {
        *self.volume.write().await = vol.clamp(0.0, 1.0);
        self.emit_property_change(PropertyChange::Volume).await;
    }

    pub async fn set_position_us(&self, pos: i64) {
        *self.position_us.write().await = pos;
    }

    /// Public API for external callers; emits `PropertiesChanged` for `Shuffle`.
    #[allow(
        dead_code,
        reason = "public API, may be called by external integrations"
    )]
    pub async fn set_shuffle_value(&self, enabled: bool) {
        *self.shuffle.write().await = enabled;
        self.emit_property_change(PropertyChange::Shuffle).await;
    }

    pub async fn update_metadata(&self, track: Option<&Track>) {
        {
            let mut metadata = self.metadata.write().await;
            metadata.clear();
            if let Some(t) = track {
                let track_id = format!("/org/mpris/MediaPlayer2/Track/{}", t.id.replace('-', "_"));
                if let Ok(path) = ObjectPath::try_from(track_id.as_str()) {
                    if let Ok(v) = OwnedVariant::try_from(zbus::zvariant::Variant::from(path)) {
                        metadata.insert("mpris:trackid".to_string(), v);
                    }
                }
                if let Ok(v) =
                    OwnedVariant::try_from(zbus::zvariant::Variant::from(t.title.clone()))
                {
                    metadata.insert("xesam:title".to_string(), v);
                }
                if let Ok(v) =
                    OwnedVariant::try_from(zbus::zvariant::Variant::from(vec![t.artist.clone()]))
                {
                    metadata.insert("xesam:artist".to_string(), v);
                }
                if let Ok(v) =
                    OwnedVariant::try_from(zbus::zvariant::Variant::from(t.album.clone()))
                {
                    metadata.insert("xesam:album".to_string(), v);
                }
                if let Ok(v) = OwnedVariant::try_from(zbus::zvariant::Variant::from(t.duration)) {
                    metadata.insert("mpris:length".to_string(), v);
                }
                if let Some(cover_id) = &t.cover_art_id {
                    if let Ok(v) = OwnedVariant::try_from(zbus::zvariant::Variant::from(format!(
                        "subsonic://cover/{cover_id}"
                    ))) {
                        metadata.insert("mpris:artUrl".to_string(), v);
                    }
                }
            } else {
                // "NoTrack" metadata
                if let Ok(path) = ObjectPath::try_from("/org/mpris/MediaPlayer2/TrackList/NoTrack")
                {
                    if let Ok(v) = OwnedVariant::try_from(zbus::zvariant::Variant::from(path)) {
                        metadata.insert("mpris:trackid".to_string(), v);
                    }
                }
            }
        }
        self.emit_property_change(PropertyChange::Metadata).await;
    }

    pub fn set_play_callback(&self, cb: PlayCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.play = Some(cb);
        }
    }
    pub fn set_pause_callback(&self, cb: PauseCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.pause = Some(cb);
        }
    }
    pub fn set_play_pause_callback(&self, cb: PlayPauseCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.play_pause = Some(cb);
        }
    }
    pub fn set_stop_callback(&self, cb: StopCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.stop = Some(cb);
        }
    }
    pub fn set_next_callback(&self, cb: NextCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.next = Some(cb);
        }
    }
    pub fn set_previous_callback(&self, cb: PreviousCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.previous = Some(cb);
        }
    }
    pub fn set_seek_callback(&self, cb: SeekCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.seek = Some(cb);
        }
    }
    pub fn set_set_position_callback(&self, cb: SetPositionCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.set_position = Some(cb);
        }
    }
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn set_open_uri_callback(&self, cb: OpenUriCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.open_uri = Some(cb);
        }
    }
    pub fn set_volume_callback(&self, cb: VolumeCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.volume = Some(cb);
        }
    }
    pub fn set_shuffle_callback(&self, cb: ShuffleCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.shuffle = Some(cb);
        }
    }
    pub fn set_loop_status_callback(&self, cb: LoopStatusCb) {
        if let Ok(mut g) = self.callbacks.write() {
            g.loop_status = Some(cb);
        }
    }

    fn with_callbacks<T>(&self, f: impl FnOnce(&PlayerCallbacks) -> T) -> T {
        let g = self.callbacks.read().expect("callbacks lock poisoned");
        f(&g)
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerImpl {
    #[zbus(property)]
    async fn playback_status(&self) -> String {
        self.playback_status.read().await.clone()
    }

    #[zbus(property)]
    async fn loop_status(&self) -> String {
        self.loop_status.read().await.clone()
    }

    #[zbus(property)]
    async fn set_loop_status(&self, value: String) {
        *self.loop_status.write().await = value.clone();
        let cb = self.with_callbacks(|c| c.loop_status.clone());
        if let Some(cb) = cb {
            cb(value);
        }
    }

    #[zbus(property)]
    async fn rate(&self) -> f64 {
        *self.rate.read().await
    }

    #[zbus(property)]
    fn set_rate(&self, _value: f64) {
        // no-op (fixed rate)
    }

    #[zbus(property)]
    async fn shuffle(&self) -> bool {
        *self.shuffle.read().await
    }

    #[zbus(property)]
    async fn set_shuffle(&self, value: bool) {
        *self.shuffle.write().await = value;
        let cb = self.with_callbacks(|c| c.shuffle.clone());
        if let Some(cb) = cb {
            cb(value);
        }
    }

    #[zbus(property)]
    async fn metadata(&self) -> HashMap<String, OwnedVariant> {
        self.metadata.read().await.clone()
    }

    #[zbus(property)]
    async fn volume(&self) -> f64 {
        *self.volume.read().await
    }

    #[zbus(property)]
    async fn set_volume(&self, value: f64) {
        let clamped = value.clamp(0.0, 1.0);
        *self.volume.write().await = clamped;
        let cb = self.with_callbacks(|c| c.volume.clone());
        if let Some(cb) = cb {
            cb(clamped);
        }
    }

    #[zbus(property)]
    async fn position(&self) -> i64 {
        *self.position_us.read().await
    }

    #[zbus(property)]
    async fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    async fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    async fn can_go_next(&self) -> bool {
        *self.can_go_next.read().await
    }

    #[zbus(property)]
    async fn can_go_previous(&self) -> bool {
        *self.can_go_previous.read().await
    }

    #[zbus(property)]
    async fn can_play(&self) -> bool {
        *self.can_play.read().await
    }

    #[zbus(property)]
    async fn can_pause(&self) -> bool {
        *self.can_pause.read().await
    }

    #[zbus(property)]
    async fn can_seek(&self) -> bool {
        *self.can_seek.read().await
    }

    #[zbus(property)]
    async fn can_control(&self) -> bool {
        *self.can_control.read().await
    }

    async fn next(&self) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.next.clone());
        if let Some(cb) = cb {
            cb();
        }
        Ok(())
    }

    async fn previous(&self) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.previous.clone());
        if let Some(cb) = cb {
            cb();
        }
        Ok(())
    }

    async fn pause(&self) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.pause.clone());
        if let Some(cb) = cb {
            cb();
        }
        self.set_playback_status("Paused").await;
        Ok(())
    }

    async fn play_pause(&self) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.play_pause.clone());
        if let Some(cb) = cb {
            cb();
        }
        Ok(())
    }

    async fn stop(&self) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.stop.clone());
        if let Some(cb) = cb {
            cb();
        }
        self.set_playback_status("Stopped").await;
        Ok(())
    }

    async fn play(&self) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.play.clone());
        if let Some(cb) = cb {
            cb();
        }
        self.set_playback_status("Playing").await;
        Ok(())
    }

    async fn seek(&self, offset: i64) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.seek.clone());
        if let Some(cb) = cb {
            cb(offset);
        }
        Ok(())
    }

    #[zbus(name = "SetPosition")]
    async fn set_position_method(
        &self,
        track_id: ObjectPath<'_>,
        position: i64,
    ) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.set_position.clone());
        if let Some(cb) = cb {
            cb(track_id.to_string(), position);
        }
        Ok(())
    }

    async fn open_uri(&self, uri: &str) -> fdo::Result<()> {
        let cb = self.with_callbacks(|c| c.open_uri.clone());
        if let Some(cb) = cb {
            cb(uri.to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsonic::models::Track;
    use futures_util::StreamExt;
    use std::time::Duration;
    use zbus::object_server::SignalEmitter;
    use zbus::proxy::CacheProperties;
    use zbus::ObjectPath;

    fn make_track() -> Track {
        Track {
            id: "track-1".to_string(),
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            album: "Test Album".to_string(),
            album_id: Some("album-1".to_string()),
            artist_id: Some("artist-1".to_string()),
            duration: 180_000_000,
            track_number: Some(1),
            cover_art_id: Some("cover-1".to_string()),
            path: None,
            bit_rate: Some(320),
            content_type: Some("mp3".to_string()),
        }
    }

    async fn setup() -> Option<(zbus::Connection, std::sync::Arc<PlayerImpl>, String)> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            "org.mpris.MediaPlayer2.danksubsonic.test.p{}.t{}",
            std::process::id(),
            n
        );
        let player = std::sync::Arc::new(PlayerImpl::new());
        if std::env::var("DBUS_SESSION_BUS_ADDRESS").is_err() {
            return None; // realmente no hay bus de sesión
        }
        let conn = zbus::connection::Builder::session()
            .name(name.clone())
            .serve_at("/org/mpris/MediaPlayer2", (*player).clone())
            .build()
            .await
            .expect("no se pudo levantar la conexión de test en el bus de sesión");
        player.set_signal_emitter(SignalEmitter::from_parts(
            conn.clone(),
            ObjectPath::from_static_str_unchecked("/org/mpris/MediaPlayer2"),
        ));
        Some((conn, player, name))
    }

    async fn build_player_proxy(name: &str) -> zbus::Result<zbus::Proxy<'static>> {
        let client = zbus::Connection::session().await?;
        let client: &'static zbus::Connection = Box::leak(Box::new(client));
        zbus::proxy::Builder::new(client)
            .destination(name.to_string())
            .path("/org/mpris/MediaPlayer2")
            .interface("org.mpris.MediaPlayer2.Player")
            .cache_properties(CacheProperties::Yes)
            .build()
            .await
    }

    #[tokio::test]
    async fn set_playback_status_emits_properties_changed() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");
        let mut changes = proxy
            .receive_property_changed::<String>("PlaybackStatus")
            .await;

        player.set_playback_status("Playing").await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "PlaybackStatus" {
                    if let Ok(value) = ev.get().await {
                        if value == "Playing" {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for PlaybackStatus PropertiesChanged");

        assert_eq!(got.as_deref(), Some("Playing"));
    }

    #[tokio::test]
    async fn update_metadata_emits_properties_changed_with_track() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");
        let mut changes = proxy
            .receive_property_changed::<HashMap<String, zbus::zvariant::OwnedVariant>>("Metadata")
            .await;

        let track = make_track();
        player.update_metadata(Some(&track)).await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "Metadata" {
                    if let Ok(map) = ev.get().await {
                        if map.contains_key("xesam:title") {
                            return Some(map);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for Metadata PropertiesChanged containing xesam:title");

        let map = got.expect("metadata event without payload");
        let title = map.get("xesam:title").expect("xesam:title present");
        let dbg = format!("{title:?}");
        assert!(dbg.contains("Test Song"), "unexpected title value: {dbg}");
    }

    #[tokio::test]
    async fn update_metadata_none_emits_properties_changed() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");
        let mut changes = proxy
            .receive_property_changed::<HashMap<String, zbus::zvariant::OwnedVariant>>("Metadata")
            .await;

        player.update_metadata(None).await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "Metadata" {
                    if let Ok(map) = ev.get().await {
                        if map.contains_key("mpris:trackid") {
                            return Some(map);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for Metadata PropertiesChanged for NoTrack");

        let map = got.expect("metadata event without payload");
        let trackid = map.get("mpris:trackid").expect("mpris:trackid present");
        let dbg = format!("{trackid:?}");
        assert!(dbg.contains("NoTrack"), "unexpected trackid: {dbg}");
    }

    #[tokio::test]
    async fn set_loop_status_value_emits_properties_changed() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");
        let mut changes = proxy.receive_property_changed::<String>("LoopStatus").await;

        player.set_loop_status_value("Track").await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "LoopStatus" {
                    if let Ok(value) = ev.get().await {
                        if value == "Track" {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for LoopStatus PropertiesChanged");

        assert_eq!(got.as_deref(), Some("Track"));
    }

    #[tokio::test]
    async fn set_shuffle_value_emits_properties_changed() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");
        let mut changes = proxy.receive_property_changed::<bool>("Shuffle").await;

        player.set_shuffle_value(true).await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "Shuffle" {
                    if let Ok(value) = ev.get().await {
                        if value {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for Shuffle PropertiesChanged");

        assert_eq!(got, Some(true));
    }

    #[tokio::test]
    async fn set_volume_value_emits_properties_changed_and_clamps() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");
        let mut changes = proxy.receive_property_changed::<f64>("Volume").await;

        player.set_volume_value(0.42).await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "Volume" {
                    if let Ok(value) = ev.get().await {
                        if (value - 0.42).abs() < f64::EPSILON {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for Volume PropertiesChanged (0.42)");

        assert!((got.unwrap() - 0.42).abs() < f64::EPSILON);

        // Test clamping: set to 1.7, should emit 1.0
        let mut changes2 = proxy.receive_property_changed::<f64>("Volume").await;

        player.set_volume_value(1.7).await;

        let got2 = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes2.next().await {
                if ev.name() == "Volume" {
                    if let Ok(value) = ev.get().await {
                        if (value - 1.0).abs() < f64::EPSILON {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for Volume PropertiesChanged (clamped to 1.0)");

        assert!((got2.unwrap() - 1.0).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn dbus_set_volume_emits_properties_changed_and_invokes_callback_once() {
        let Some((_conn, player, name)) = setup().await else {
            eprintln!("skipping: no session bus available");
            return;
        };
        let proxy = build_player_proxy(&name)
            .await
            .expect("failed to build proxy");

        // Track callback invocations
        let callback_count = Arc::new(tokio::sync::Mutex::new(0u32));
        let count_clone = callback_count.clone();
        player.set_volume_callback(Arc::new(move |vol: f64| {
            let count = count_clone.clone();
            tokio::spawn(async move {
                let mut guard = count.lock().await;
                *guard += 1;
                tracing::debug!("Volume callback invoked with: {}", vol);
            });
        }));

        // Use D-Bus Properties.Set to change volume
        let connection = zbus::Connection::session().await.unwrap();
        let props_proxy = zbus::Proxy::new(
            &connection,
            name.as_str(),
            "/org/mpris/MediaPlayer2",
            "org.freedesktop.DBus.Properties",
        )
        .await
        .unwrap();

        let variant_value = zbus::Variant::from(0.75_f64);
        props_proxy
            .call_method(
                "Set",
                &("org.mpris.MediaPlayer2.Player", "Volume", variant_value),
            )
            .await
            .unwrap();

        // Wait for PropertiesChanged signal
        let mut changes = proxy.receive_property_changed::<f64>("Volume").await;

        let got = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "Volume" {
                    if let Ok(value) = ev.get().await {
                        if (value - 0.75).abs() < f64::EPSILON {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await
        .expect("timed out waiting for Volume PropertiesChanged via D-Bus Set");

        assert!((got.unwrap() - 0.75).abs() < f64::EPSILON);

        // Verify callback was invoked exactly once
        let count = *callback_count.lock().await;
        assert_eq!(
            count, 1,
            "volume callback should be invoked exactly once, got {}",
            count
        );

        // Anti-duplicate check: ensure no second PropertiesChanged for Volume arrives
        // within a short window after the first one
        let duplicate_check = tokio::time::timeout(Duration::from_millis(300), async {
            while let Some(ev) = changes.next().await {
                if ev.name() == "Volume" {
                    if let Ok(value) = ev.get().await {
                        if (value - 0.75).abs() < f64::EPSILON {
                            return Some(value);
                        }
                    }
                }
            }
            None
        })
        .await;

        assert!(
            duplicate_check.is_err() || duplicate_check.unwrap().is_none(),
            "duplicate PropertiesChanged signal for Volume received within 300ms window"
        );
    }
}
