pub mod auth;
pub mod client;
pub mod models;

use crate::config::Config;
use crate::subsonic::client::SubsonicClient;
use anyhow::Result;

/// Create a SubsonicClient from config
pub fn create_client(config: Config) -> Result<SubsonicClient> {
    SubsonicClient::new(config)
}
