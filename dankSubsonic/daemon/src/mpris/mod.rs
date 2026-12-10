// MPRIS module

pub mod media_player2;
pub mod player;
pub mod playlists;
pub mod tracklist;

pub use media_player2::MediaPlayer2Impl;
pub use player::PlayerImpl;
pub use playlists::PlaylistsImpl;
pub use tracklist::TrackListImpl;
