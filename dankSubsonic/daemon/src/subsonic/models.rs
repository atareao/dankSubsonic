use serde::{Deserialize, Deserializer, Serialize};

fn de_opt_i32_from_string_or_int<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrInt {
        Int(i32),
        Str(String),
        Null,
    }

    match StringOrInt::deserialize(deserializer)? {
        StringOrInt::Int(v) => Ok(Some(v)),
        StringOrInt::Str(s) => {
            if s.is_empty() {
                Ok(None)
            } else {
                s.parse::<i32>().map(Some).map_err(serde::de::Error::custom)
            }
        }
        StringOrInt::Null => Ok(None),
    }
}

fn de_opt_u64_from_string_or_int<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrInt {
        Int(u64),
        Str(String),
        Null,
    }

    match StringOrInt::deserialize(deserializer)? {
        StringOrInt::Int(v) => Ok(Some(v)),
        StringOrInt::Str(s) => {
            if s.is_empty() {
                Ok(None)
            } else {
                s.parse::<u64>().map(Some).map_err(serde::de::Error::custom)
            }
        }
        StringOrInt::Null => Ok(None),
    }
}

fn de_opt_i64_from_string_or_int<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrInt {
        Int(i64),
        Str(String),
        Null,
    }

    match StringOrInt::deserialize(deserializer)? {
        StringOrInt::Int(v) => Ok(Some(v)),
        StringOrInt::Str(s) => {
            if s.is_empty() {
                Ok(None)
            } else {
                s.parse::<i64>().map(Some).map_err(serde::de::Error::custom)
            }
        }
        StringOrInt::Null => Ok(None),
    }
}

/// Outer wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicResponseEnvelope {
    #[serde(rename = "subsonic-response")]
    pub subsonic_response: SubsonicResponse,
}

/// Top-level Subsonic response wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubsonicResponse {
    pub status: String,
    pub version: Option<String>,
    #[serde(rename = "type")]
    pub response_type: Option<String>,
    pub server_version: Option<String>,
    pub open_subsonic: Option<bool>,
    #[serde(flatten, default)]
    pub data: SubsonicResponseData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SubsonicResponseData {
    Error {
        error: SubsonicError,
    },
    Indexes {
        indexes: Indexes,
    },
    MusicDirectory {
        directory: MusicDirectory,
    },
    Album {
        album: Album,
    },
    Artist {
        artist: Artist,
    },
    Song {
        #[serde(rename = "song")]
        song: Child,
    },
    Playlist {
        playlist: Playlist,
    },
    Playlists {
        playlists: Playlists,
    },
    SearchResult3 {
        #[serde(rename = "searchResult3")]
        search_result3: SearchResult3,
    },
    PlayQueue {
        #[serde(rename = "playQueue")]
        play_queue: PlayQueue,
    },
    // Navidrome returns getPlayQueue with `entry` at the root of subsonic-response.
    PlayQueueRoot {
        entry: Vec<PlayQueueEntry>,
        #[serde(default)]
        current: Option<String>,
        #[serde(default, deserialize_with = "de_opt_u64_from_string_or_int")]
        position: Option<u64>,
        #[serde(default)]
        username: Option<String>,
        #[serde(default)]
        changed: Option<String>,
        #[serde(default, rename = "changedBy")]
        changed_by: Option<String>,
    },
    NowPlaying {
        #[serde(rename = "nowPlaying")]
        now_playing: NowPlaying,
    },
    Starred2 {
        starred2: Starred2,
    },
    CoverArt {
        cover_art: Vec<CoverArt>,
    },
    Other {
        #[serde(flatten)]
        extra: std::collections::HashMap<String, serde_json::Value>,
    },
}

impl Default for SubsonicResponseData {
    fn default() -> Self {
        SubsonicResponseData::Other {
            extra: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubsonicError {
    pub code: i32,
    pub message: String,
}

/// Indexes (for getIndexes)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Indexes {
    #[serde(default)]
    pub index: Vec<MusicIndex>,
    #[serde(default)]
    pub last_modified: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicIndex {
    pub name: String,
    #[serde(default)]
    pub artist: Vec<Artist>,
}

/// Music Directory (for getMusicDirectory)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicDirectory {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub child: Vec<Child>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Child {
    pub id: String,
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub is_dir: bool,
    pub title: String,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default, deserialize_with = "de_opt_i32_from_string_or_int")]
    pub track: Option<i32>,
    #[serde(default, deserialize_with = "de_opt_i32_from_string_or_int")]
    pub year: Option<i32>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub cover_art: Option<String>,
    #[serde(default, deserialize_with = "de_opt_i64_from_string_or_int")]
    pub size: Option<i64>,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
    #[serde(default, deserialize_with = "de_opt_i32_from_string_or_int")]
    pub duration: Option<i32>,
    #[serde(default, deserialize_with = "de_opt_i32_from_string_or_int")]
    pub bit_rate: Option<i32>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub play_count: i32,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub starred: String,
    #[serde(default)]
    pub album_id: Option<String>,
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(rename = "type", default)]
    pub child_type: Option<String>,
}

/// Album
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_id: String,
    pub cover_art: Option<String>,
    #[serde(default)]
    pub song: Vec<Child>,
    pub song_count: i32,
    pub duration: Option<i32>,
    pub created: Option<String>,
    pub starred: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
}

/// Artist
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub cover_art: Option<String>,
    pub artist_image_url: Option<String>,
    #[serde(default)]
    pub album: Vec<Album>,
    pub album_count: Option<i32>,
}

/// Playlist
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub comment: Option<String>,
    pub owner: String,
    pub public: bool,
    #[serde(default)]
    pub song: Vec<Child>,
    pub song_count: i32,
    pub duration: Option<i32>,
    pub created: Option<String>,
    pub changed: Option<String>,
    pub cover_art: Option<String>,
    pub allowed_users: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlists {
    #[serde(default)]
    pub playlist: Vec<Playlist>,
}

/// Search Result 3
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult3 {
    #[serde(default)]
    pub artist: Vec<Artist>,
    #[serde(default)]
    pub album: Vec<Album>,
    #[serde(default)]
    pub song: Vec<Child>,
    #[serde(default)]
    pub playlist: Vec<Playlist>,
    #[serde(default)]
    pub music_folder: Vec<MusicFolder>,
    #[serde(default)]
    pub video: Vec<Child>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicFolder {
    pub id: String,
    pub name: String,
}

/// Play Queue (Subsonic playQueue payload).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayQueue {
    #[serde(default)]
    pub entry: Vec<PlayQueueEntry>,
    #[serde(default)]
    pub current: Option<String>,
    #[serde(default, deserialize_with = "de_opt_u64_from_string_or_int")]
    pub position: Option<u64>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub changed: Option<String>,
    #[serde(default, rename = "changedBy")]
    pub changed_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayQueueEntry {
    #[serde(flatten)]
    pub child: Child,
}

impl PlayQueueEntry {
    /// Id of the queued track (from the flattened child).
    pub fn id(&self) -> String {
        self.child.id.clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    #[serde(default)]
    pub entry: Vec<PlayQueueEntry>,
}

/// Starred 2
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Starred2 {
    #[serde(default)]
    pub album: Vec<Album>,
    #[serde(default)]
    pub artist: Vec<Artist>,
    #[serde(default)]
    pub song: Vec<Child>,
    #[serde(default)]
    pub playlist: Vec<Playlist>,
}

/// Cover Art
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverArt {
    pub id: String,
    #[serde(default)]
    pub size: i32,
    #[serde(default)]
    pub content_type: String,
    #[serde(rename = "type")]
    pub art_type: Option<String>,
}

/// Helper to extract data from SubsonicResponse
impl SubsonicResponse {
    pub fn is_ok(&self) -> bool {
        self.status == "ok"
    }

    pub fn error(&self) -> Option<&SubsonicError> {
        match &self.data {
            SubsonicResponseData::Error { error } => Some(error),
            _ => None,
        }
    }

    pub fn into_indexes(self) -> Option<Indexes> {
        match self.data {
            SubsonicResponseData::Indexes { indexes } => Some(indexes),
            _ => None,
        }
    }

    pub fn into_music_directory(self) -> Option<MusicDirectory> {
        match self.data {
            SubsonicResponseData::MusicDirectory { directory } => Some(directory),
            _ => None,
        }
    }

    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn into_album(self) -> Option<Album> {
        match self.data {
            SubsonicResponseData::Album { album } => Some(album),
            _ => None,
        }
    }

    pub fn into_playlist(self) -> Option<Playlist> {
        match self.data {
            SubsonicResponseData::Playlist { playlist } => Some(playlist),
            _ => None,
        }
    }

    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn into_artist(self) -> Option<Artist> {
        match self.data {
            SubsonicResponseData::Artist { artist } => Some(artist),
            _ => None,
        }
    }

    pub fn into_song(self) -> Option<Child> {
        match self.data {
            SubsonicResponseData::Song { song } => Some(song),
            _ => None,
        }
    }

    pub fn into_playlists(self) -> Option<Playlists> {
        match self.data {
            SubsonicResponseData::Playlists { playlists } => Some(playlists),
            _ => None,
        }
    }

    pub fn into_search_result3(self) -> Option<SearchResult3> {
        match self.data {
            SubsonicResponseData::SearchResult3 { search_result3 } => Some(search_result3),
            _ => None,
        }
    }

    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn into_now_playing(self) -> Option<NowPlaying> {
        match self.data {
            SubsonicResponseData::NowPlaying { now_playing } => Some(now_playing),
            _ => None,
        }
    }

    pub fn into_play_queue(self) -> Option<PlayQueue> {
        match self.data {
            SubsonicResponseData::PlayQueue { play_queue } => Some(play_queue),
            SubsonicResponseData::PlayQueueRoot {
                entry,
                current,
                position,
                username,
                changed,
                changed_by,
            } => Some(PlayQueue {
                entry,
                current,
                position,
                username,
                changed,
                changed_by,
            }),
            _ => None,
        }
    }

    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn into_cover_art(self) -> Option<Vec<CoverArt>> {
        match self.data {
            SubsonicResponseData::CoverArt { cover_art } => Some(cover_art),
            _ => None,
        }
    }
}

/// Convert Child to a simplified track representation for MPRIS/Queue
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    pub duration: i64, // in microseconds for MPRIS
    pub track_number: Option<u32>,
    pub cover_art_id: Option<String>,
    pub path: Option<String>,
    pub bit_rate: Option<i32>,
    pub content_type: Option<String>,
}

impl From<Child> for Track {
    fn from(child: Child) -> Self {
        Self {
            id: child.id,
            title: child.title,
            artist: child.artist.unwrap_or_default(),
            album: child.album.unwrap_or_default(),
            album_id: child.album_id,
            artist_id: child.artist_id,
            duration: i64::from(child.duration.unwrap_or(0)) * 1_000_000, // seconds to microseconds
            track_number: child.track.map(|t| t as u32),
            cover_art_id: child.cover_art,
            path: child.path,
            bit_rate: child.bit_rate,
            content_type: child.suffix.or(child.content_type),
        }
    }
}

impl From<&Child> for Track {
    fn from(child: &Child) -> Self {
        Self {
            id: child.id.clone(),
            title: child.title.clone(),
            artist: child.artist.clone().unwrap_or_default(),
            album: child.album.clone().unwrap_or_default(),
            album_id: child.album_id.clone(),
            artist_id: child.artist_id.clone(),
            duration: i64::from(child.duration.unwrap_or(0)) * 1_000_000,
            track_number: child.track.map(|t| t as u32),
            cover_art_id: child.cover_art.clone(),
            path: child.path.clone(),
            bit_rate: child.bit_rate,
            content_type: child.suffix.clone().or_else(|| child.content_type.clone()),
        }
    }
}

/// Stream URL response for HTTP API
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamUrlResponse {
    pub url: String,
    pub track: Track,
}

/// Browse response for HTTP API
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseResponse {
    pub items: Vec<BrowseItem>,
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseItem {
    pub id: String,
    pub name: String,
    pub is_dir: bool,
    pub cover_art_id: Option<String>,
    pub item_type: String, // "artist", "album", "song", "playlist", "folder"
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub duration: Option<i32>,
}

impl From<Child> for BrowseItem {
    fn from(child: Child) -> Self {
        let item_type = if child.is_dir { "folder" } else { "song" }.to_string();

        Self {
            id: child.id,
            name: child.title,
            is_dir: child.is_dir,
            cover_art_id: child.cover_art,
            item_type,
            artist: child.artist,
            album: child.album,
            track_number: child.track.map(|t| t as u32),
            duration: child.duration,
        }
    }
}

impl From<Album> for BrowseItem {
    fn from(album: Album) -> Self {
        let name = album.name.clone();
        Self {
            id: album.id,
            name: name.clone(),
            is_dir: false,
            cover_art_id: album.cover_art,
            item_type: "album".to_string(),
            artist: Some(album.artist),
            album: Some(name),
            track_number: None,
            duration: album.duration,
        }
    }
}

impl From<Artist> for BrowseItem {
    fn from(artist: Artist) -> Self {
        let name = artist.name.clone();
        Self {
            id: artist.id,
            name: name.clone(),
            is_dir: false,
            cover_art_id: artist.cover_art,
            item_type: "artist".to_string(),
            artist: Some(name),
            album: None,
            track_number: None,
            duration: None,
        }
    }
}

impl From<Playlist> for BrowseItem {
    fn from(playlist: Playlist) -> Self {
        Self {
            id: playlist.id,
            name: playlist.name,
            is_dir: false,
            cover_art_id: playlist.cover_art,
            item_type: "playlist".to_string(),
            artist: Some(playlist.owner),
            album: None,
            track_number: None,
            duration: playlist.duration,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_play_queue_navidrome_root_entry_shape_position_as_string() {
        // Navidrome may encode numeric queue metadata as strings.
        let json = r#"{
            "status":"ok",
            "version":"1.16.1",
            "entry":[
                {
                    "id":"abc",
                    "title":"Song",
                    "isDir":false,
                    "type":"music"
                }
            ],
            "current":"abc",
            "position":"12345",
            "username":"dux"
        }"#;

        let response: SubsonicResponse =
            serde_json::from_str(json).expect("should parse getPlayQueue response");
        let queue = response
            .into_play_queue()
            .expect("getPlayQueue should produce a PlayQueue");
        assert_eq!(queue.entry.len(), 1);
        assert_eq!(queue.current.as_deref(), Some("abc"));
        assert_eq!(queue.position, Some(12345));
        assert_eq!(queue.username.as_deref(), Some("dux"));
    }

    #[test]
    fn test_get_play_queue_navidrome_root_entry_shape() {
        // Real Navidrome getPlayQueue response: entry is at the root of subsonic-response data
        // (no "playQueue" wrapper). Some numeric fields may be encoded as strings.
        let json = r#"{
            "status":"ok",
            "version":"1.16.1",
            "entry":[
                {
                    "id":"abc",
                    "songId":"abc",
                    "track":"0",
                    "title":"Song",
                    "album":"Al",
                    "artist":"Ar",
                    "duration":"123",
                    "bitRate":"192",
                    "type":"music"
                }
            ]
        }"#;

        let response: SubsonicResponse =
            serde_json::from_str(json).expect("should parse getPlayQueue response");
        assert!(response.is_ok());
        let queue = response
            .into_play_queue()
            .expect("getPlayQueue should produce a PlayQueue");
        assert_eq!(queue.entry.len(), 1);
        assert_eq!(queue.entry[0].id(), "abc");
        assert_eq!(queue.entry[0].child.title, "Song");
        assert_eq!(queue.entry[0].child.artist.as_deref(), Some("Ar"));
        assert_eq!(queue.entry[0].child.album.as_deref(), Some("Al"));
        assert_eq!(queue.entry[0].child.duration, Some(123));
    }

    #[test]
    fn test_get_play_queue_legacy_play_queue_wrapper_shape() {
        // Compatibility: some servers return playQueue.entry
        let json = r#"{
            "status":"ok",
            "version":"1.16.1",
            "playQueue":{
                "entry":[
                    {
                        "id":"s1",
                        "parent":"p1",
                        "isDir":false,
                        "title":"Legacy Song",
                        "album":"Legacy Album",
                        "artist":"Legacy Artist",
                        "duration":200,
                        "type":"music"
                    }
                ]
            }
        }"#;

        let response: SubsonicResponse =
            serde_json::from_str(json).expect("should parse legacy playQueue response");
        let queue = response
            .into_play_queue()
            .expect("legacy playQueue should produce a PlayQueue");
        assert_eq!(queue.entry.len(), 1);
        assert_eq!(queue.entry[0].id(), "s1");
        assert_eq!(queue.entry[0].child.title, "Legacy Song");
    }

    #[test]
    fn test_search3_navidrome_camel_case_envelope() {
        // Real Navidrome search3 response: the payload key is `searchResult3` (camelCase).
        let json = r#"{
            "subsonic-response": {
                "status": "ok",
                "version": "1.16.1",
                "type": "navidrome",
                "serverVersion": "0.54.0",
                "searchResult3": {
                    "artist": [
                        {"id": "a1", "name": "ABBA", "coverArt": null, "artistImageUrl": null, "albumCount": 10}
                    ],
                    "album": [
                        {"id": "al1", "name": "Arrival", "artist": "ABBA", "artistId": "a1", "coverArt": null, "songCount": 10, "duration": 231, "created": null, "starred": null, "year": 1976, "genre": null}
                    ],
                    "song": [
                        {"id": "s1", "title": "Dancing Queen", "artist": "ABBA", "album": "Arrival", "duration": 231}
                    ]
                }
            }
        }"#;

        let envelope: SubsonicResponseEnvelope =
            serde_json::from_str(json).expect("should parse Navidrome search3 envelope");
        let search = envelope
            .subsonic_response
            .into_search_result3()
            .expect("searchResult3 should produce a SearchResult3");
        assert_eq!(search.artist.len(), 1);
        assert_eq!(search.artist[0].name, "ABBA");
        assert_eq!(search.album.len(), 1);
        assert_eq!(search.album[0].name, "Arrival");
        assert_eq!(search.song.len(), 1);
        assert_eq!(search.song[0].title, "Dancing Queen");
    }

    #[test]
    fn test_now_playing_navidrome_camel_case_envelope() {
        // Real Navidrome getNowPlaying response: the payload key is `nowPlaying` (camelCase).
        let json = r#"{
            "subsonic-response": {
                "status": "ok",
                "version": "1.16.1",
                "type": "navidrome",
                "serverVersion": "0.54.0",
                "nowPlaying": {
                    "entry": []
                }
            }
        }"#;

        let envelope: SubsonicResponseEnvelope =
            serde_json::from_str(json).expect("should parse Navidrome nowPlaying envelope");
        let now_playing = envelope
            .subsonic_response
            .into_now_playing()
            .expect("nowPlaying should produce a NowPlaying");
        assert!(now_playing.entry.is_empty());
    }

    #[test]
    fn test_get_song_navidrome_envelope() {
        let json = r#"{
            "subsonic-response": {
                "status": "ok",
                "version": "1.16.1",
                "type": "navidrome",
                "serverVersion": "0.58.0",
                "song": {
                    "id": "s1",
                    "parent": "al1",
                    "isDir": false,
                    "title": "Ring Ring",
                    "album": "Ring Ring",
                    "artist": "Abba",
                    "track": 1,
                    "year": 1973,
                    "coverArt": "al-1",
                    "duration": 184,
                    "bitRate": 320,
                    "suffix": "mp3",
                    "contentType": "audio/mpeg",
                    "path": "Abba/Ring Ring/01 Ring Ring.mp3",
                    "albumId": "al1",
                    "artistId": "ar1",
                    "type": "music"
                }
            }
        }"#;

        let envelope: SubsonicResponseEnvelope =
            serde_json::from_str(json).expect("should parse getSong envelope");
        let song = envelope
            .subsonic_response
            .into_song()
            .expect("song should produce a Child");
        assert_eq!(song.title, "Ring Ring");
        assert_eq!(song.id, "s1");
    }
}
