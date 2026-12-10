use md5::{Context, Digest};
use rand::RngCore;

/// Generate a random salt (8 hex characters)
pub fn generate_salt() -> String {
    let mut rng = rand::thread_rng();
    let mut bytes = [0u8; 4];
    rng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Generate token: MD5(password + salt)
pub fn generate_token(password: &str, salt: &str) -> String {
    let mut ctx = Context::new();
    ctx.consume(password.as_bytes());
    ctx.consume(salt.as_bytes());
    let digest: Digest = ctx.compute();
    hex::encode(digest.0)
}

/// Auth parameters for Subsonic API
#[derive(Debug, Clone)]
pub struct AuthParams {
    pub username: String,
    pub token: String,
    pub salt: String,
    pub client: String,
    pub version: String,
    pub format: String,
}

impl AuthParams {
    pub fn new(username: String, password: String, client: String, version: String) -> Self {
        let salt = generate_salt();
        let token = generate_token(&password, &salt);
        Self {
            username,
            token,
            salt,
            client,
            version,
            format: "json".to_string(),
        }
    }

    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn new_with_token(
        username: String,
        token: String,
        salt: String,
        client: String,
        version: String,
    ) -> Self {
        Self {
            username,
            token,
            salt,
            client,
            version,
            format: "json".to_string(),
        }
    }

    /// Get query parameters for URL
    pub fn to_query_pairs(&self) -> Vec<(&str, String)> {
        vec![
            ("u", self.username.clone()),
            ("t", self.token.clone()),
            ("s", self.salt.clone()),
            ("c", self.client.clone()),
            ("v", self.version.clone()),
            ("f", self.format.clone()),
        ]
    }

    /// Get headers for API requests
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn to_headers(&self) -> Vec<(&str, String)> {
        vec![
            ("X-Subsonic-User", self.username.clone()),
            ("X-Subsonic-Token", self.token.clone()),
            ("X-Subsonic-Salt", self.salt.clone()),
            ("X-Subsonic-Client", self.client.clone()),
            ("X-Subsonic-Version", self.version.clone()),
        ]
    }

    /// Refresh token with new salt
    pub fn refresh(&mut self, password: &str) {
        self.salt = generate_salt();
        self.token = generate_token(password, &self.salt);
    }
}

impl Default for AuthParams {
    fn default() -> Self {
        Self::new(
            String::new(),
            String::new(),
            "dankSubsonic".to_string(),
            "1.16.1".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_salt() {
        let salt1 = generate_salt();
        let salt2 = generate_salt();
        assert_eq!(salt1.len(), 8);
        assert_eq!(salt2.len(), 8);
        assert_ne!(salt1, salt2); // Very unlikely to be equal
    }

    #[test]
    fn test_generate_token() {
        let password = "testpassword";
        let salt = "abcdef12";
        let token = generate_token(password, salt);
        assert_eq!(token.len(), 32); // MD5 = 16 bytes = 32 hex chars

        // Same inputs should produce same token
        let token2 = generate_token(password, salt);
        assert_eq!(token, token2);
    }

    #[test]
    fn test_auth_params() {
        let auth = AuthParams::new(
            "user".to_string(),
            "pass".to_string(),
            "test".to_string(),
            "1.0".to_string(),
        );
        assert_eq!(auth.username, "user");
        assert_eq!(auth.salt.len(), 8);
        assert_eq!(auth.token.len(), 32);

        let pairs = auth.to_query_pairs();
        assert_eq!(pairs.len(), 6);

        let headers = auth.to_headers();
        assert_eq!(headers.len(), 5);
    }

    #[test]
    fn test_refresh() {
        let mut auth = AuthParams::new(
            "user".to_string(),
            "pass".to_string(),
            "test".to_string(),
            "1.0".to_string(),
        );
        let old_salt = auth.salt.clone();
        let old_token = auth.token.clone();

        auth.refresh("pass");

        assert_ne!(auth.salt, old_salt);
        assert_ne!(auth.token, old_token);
        assert_eq!(auth.salt.len(), 8);
        assert_eq!(auth.token.len(), 32);
    }
}
