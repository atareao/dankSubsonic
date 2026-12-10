use crate::config::Config;
use crate::image_mime::{mime_to_extension, sniff_image_mime};
use anyhow::{Context, Result};
use lru::LruCache;
use reqwest::Client;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::fs;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

/// Known image file extensions, ordered by priority (jpg first for legacy compatibility)
const CANDIDATE_EXTENSIONS: &[&str] = &["jpg", "png", "webp", "gif", "avif", "bin"];

/// Cover art cache with LRU eviction and disk persistence
pub struct CoverCache {
    /// In-memory LRU cache: key -> (file_path, last_access)
    memory_cache: Arc<RwLock<LruCache<String, CacheEntry>>>,
    /// Disk cache directory
    cache_dir: PathBuf,
    /// HTTP client for downloading covers
    http_client: Client,
    /// Max cache size in bytes (default 200MB)
    max_size_bytes: u64,
    /// TTL in seconds (default 30 days)
    ttl_seconds: u64,
    /// Current cache size in bytes
    current_size: Arc<RwLock<u64>>,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    file_path: PathBuf,
    last_access: SystemTime,
    size_bytes: u64,
    #[allow(dead_code)]
    created: SystemTime,
}

impl CoverCache {
    /// Create a new cover cache
    pub fn new(config: &Config) -> Result<Self> {
        Self::new_with_limits_internal(config, 200 * 1024 * 1024, 30 * 24 * 60 * 60, true)
    }

    /// Create a new cover cache with custom limits (for testing)
    #[cfg(test)]
    pub(crate) fn new_with_limits(
        config: &Config,
        max_size_bytes: u64,
        ttl_seconds: u64,
    ) -> Result<Self> {
        Self::new_with_limits_internal(config, max_size_bytes, ttl_seconds, false)
    }

    fn new_with_limits_internal(
        config: &Config,
        max_size_bytes: u64,
        ttl_seconds: u64,
        load_from_disk: bool,
    ) -> Result<Self> {
        let cache_dir = config.cache_dir_path();

        // Create cache directory
        std::fs::create_dir_all(&cache_dir)
            .with_context(|| format!("Failed to create cache directory: {:?}", cache_dir))?;

        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .gzip(true)
            .build()
            .context("Failed to build HTTP client")?;

        let cache = Self {
            memory_cache: Arc::new(RwLock::new(LruCache::new(
                std::num::NonZeroUsize::new(1000).unwrap(),
            ))),
            cache_dir,
            http_client,
            max_size_bytes,
            ttl_seconds,
            current_size: Arc::new(RwLock::new(0)),
        };

        // Load existing cache from disk (only for production, not tests)
        if load_from_disk {
            let cache_clone = cache.clone();
            tokio::spawn(async move {
                if let Err(e) = cache_clone.load_from_disk().await {
                    warn!("Failed to load cover cache from disk: {}", e);
                }
            });
        }

        Ok(cache)
    }

    /// Generate cache key for a cover
    pub fn cache_key(cover_id: &str, size: u32) -> String {
        format!("cover_{}_{}", cover_id, size)
    }

    /// Generate cache key with quality hint
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn cache_key_with_quality(cover_id: &str, size: u32, quality: &str) -> String {
        format!("cover_{}_{}_{}", cover_id, size, quality)
    }

    /// Return the cached cover path if present in memory or on disk
    /// (without any network access), or an error when it is not cached
    /// (or has expired).
    pub async fn get_cached(&self, cover_id: &str, size: u32) -> Result<PathBuf> {
        let key = Self::cache_key(cover_id, size);

        // Check memory cache first
        {
            let mut cache = self.memory_cache.write().await;
            if let Some(entry) = cache.get_mut(&key) {
                // Check TTL
                if entry.created.elapsed().unwrap_or(Duration::MAX)
                    < Duration::from_secs(self.ttl_seconds)
                {
                    entry.last_access = SystemTime::now();
                    debug!("Cover cache hit (memory): {}", key);
                    return Ok(entry.file_path.clone());
                } else {
                    // Expired, remove from memory cache and decrement size
                    let size_bytes = entry.size_bytes;
                    cache.pop(&key);
                    let mut current_size = self.current_size.write().await;
                    *current_size = current_size.saturating_sub(size_bytes);
                }
            }
        }

        // Check disk cache by probing known extensions
        for ext in CANDIDATE_EXTENSIONS {
            let file_path = self.cache_dir.join(format!("{}.{}", key, ext));
            if file_path.exists() {
                let metadata = fs::metadata(&file_path).await?;
                let created = metadata.created()?;

                if created.elapsed().unwrap_or(Duration::MAX)
                    < Duration::from_secs(self.ttl_seconds)
                {
                    // Add to memory cache
                    let entry = CacheEntry {
                        file_path: file_path.clone(),
                        last_access: SystemTime::now(),
                        size_bytes: metadata.len(),
                        created,
                    };

                    self.add_to_memory_cache(key.clone(), entry).await;
                    debug!("Cover cache hit (disk): {} (ext: {})", key, ext);
                    return Ok(file_path);
                } else {
                    // Expired, delete
                    let _ = fs::remove_file(&file_path).await;
                }
            }
        }

        Err(anyhow::anyhow!("Cover not in cache: {}", key))
    }

    /// Get cover art, downloading if necessary
    pub async fn get_cover(
        &self,
        cover_id: &str,
        size: u32,
        download_url: &str,
    ) -> Result<PathBuf> {
        if let Ok(path) = self.get_cached(cover_id, size).await {
            return Ok(path);
        }

        let key = Self::cache_key(cover_id, size);

        // Download cover - the function now returns the actual file path with correct extension
        debug!("Downloading cover: {} -> {}", download_url, key);
        let file_path = self.download_cover(&key, download_url).await?;

        // Add to cache
        let metadata = fs::metadata(&file_path).await?;
        let entry = CacheEntry {
            file_path: file_path.clone(),
            last_access: SystemTime::now(),
            size_bytes: metadata.len(),
            created: metadata.created()?,
        };

        self.add_to_memory_cache(key, entry).await;

        Ok(file_path)
    }

    /// Download cover art from URL, detecting format and using correct extension
    async fn download_cover(&self, key: &str, url: &str) -> Result<PathBuf> {
        let response = self
            .http_client
            .get(url)
            .send()
            .await
            .with_context(|| format!("Failed to download cover from {}", url))?;

        if !response.status().is_success() {
            return Err(anyhow::anyhow!(
                "Failed to download cover: HTTP {}",
                response.status()
            ));
        }

        let bytes = response
            .bytes()
            .await
            .context("Failed to read cover response")?;

        // Detect MIME type from magic bytes and map to extension
        let mime = sniff_image_mime(&bytes);
        let ext = mime_to_extension(mime);

        // Determine final file path with correct extension
        let file_path = self.cache_dir.join(format!("{}.{}", key, ext));

        // Remove any sibling files with same key but different extension.
        //
        // INVARIANT: `download_cover` is only called when the key is NOT alive in memory.
        // This is guaranteed because `get_cover` calls `download_cover` only after
        // `get_cached` fails (i.e., no valid entry in memory or on disk). If the key
        // were alive in memory, removing the sibling file here would NOT adjust
        // `current_size`, leading to incorrect size accounting.
        //
        // A `debug_assert!` could verify this but would require locking the cache;
        // the current call pattern makes it unnecessary.
        for candidate_ext in CANDIDATE_EXTENSIONS {
            if *candidate_ext != ext {
                let sibling_path = self.cache_dir.join(format!("{}.{}", key, candidate_ext));
                if sibling_path.exists() {
                    let _ = fs::remove_file(&sibling_path).await;
                    debug!("Removed sibling cover file: {:?}", sibling_path);
                }
            }
        }

        // Write to temp file first, then rename for atomicity
        let temp_path = file_path.with_extension("tmp");
        fs::write(&temp_path, &bytes)
            .await
            .with_context(|| format!("Failed to write cover to {:?}", temp_path))?;

        fs::rename(&temp_path, &file_path)
            .await
            .with_context(|| format!("Failed to rename cover file to {:?}", file_path))?;

        // Enforce size limit (add_to_memory_cache handles size accounting)
        self.enforce_size_limit().await;

        info!(
            "Downloaded cover: {} ({} bytes, {} -> {})",
            key,
            bytes.len(),
            mime,
            ext
        );
        Ok(file_path)
    }

    /// Add entry to memory cache
    async fn add_to_memory_cache(&self, key: String, entry: CacheEntry) {
        let mut files_to_remove = Vec::new();

        {
            let mut cache = self.memory_cache.write().await;

            // Check if adding would exceed size limit
            let mut current_size = self.current_size.write().await;
            if *current_size + entry.size_bytes > self.max_size_bytes {
                // Evict entries until we have space
                while let Some((_, evicted)) = cache.pop_lru() {
                    *current_size = current_size.saturating_sub(evicted.size_bytes);
                    files_to_remove.push(evicted.file_path);
                    if *current_size + entry.size_bytes <= self.max_size_bytes {
                        break;
                    }
                }
            }

            // If replacing an existing entry, subtract its size first
            if let Some(old) = cache.put(key, entry.clone()) {
                *current_size = current_size.saturating_sub(old.size_bytes);
            }
            *current_size += entry.size_bytes;
        }

        // Remove evicted files from disk after releasing locks
        for path in files_to_remove {
            let _ = fs::remove_file(&path).await;
        }
    }

    /// Enforce cache size limit by evicting LRU entries
    async fn enforce_size_limit(&self) {
        let mut files_to_remove = Vec::new();

        {
            let mut cache = self.memory_cache.write().await;
            let mut current_size = self.current_size.write().await;

            while *current_size > self.max_size_bytes {
                if let Some((_, evicted)) = cache.pop_lru() {
                    *current_size = current_size.saturating_sub(evicted.size_bytes);
                    files_to_remove.push(evicted.file_path);
                } else {
                    break;
                }
            }
        }

        // Remove evicted files from disk after releasing locks
        for path in files_to_remove {
            let _ = fs::remove_file(&path).await;
        }
    }

    /// Load cache entries from disk on startup
    async fn load_from_disk(&self) -> Result<()> {
        let mut entries = fs::read_dir(&self.cache_dir).await?;

        // First pass: collect all valid files grouped by key, tracking the best (highest priority) extension
        // CANDIDATE_EXTENSIONS is ordered by priority (jpg first for legacy compatibility)
        use std::collections::HashMap;
        type BestFile = (PathBuf, u64, SystemTime, usize); // path, size, created, priority_index
        let mut best_by_key: HashMap<String, BestFile> = HashMap::new();
        let mut expired_files = Vec::new();

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");

            // Only process files with known extensions
            if let Some(priority) = CANDIDATE_EXTENSIONS.iter().position(|&e| e == ext) {
                let metadata = entry.metadata().await?;
                let created = metadata.created()?;

                if created.elapsed().unwrap_or(Duration::MAX)
                    < Duration::from_secs(self.ttl_seconds)
                {
                    // Derive key from file stem (filename without extension)
                    let key = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();

                    if !key.is_empty() {
                        // Keep the file with the highest priority (lowest index in CANDIDATE_EXTENSIONS)
                        let is_better = best_by_key
                            .get(&key)
                            .map(|(_, _, _, existing_priority)| priority < *existing_priority)
                            .unwrap_or(true);

                        if is_better {
                            // If there was a previous best, mark it for deletion
                            if let Some((old_path, _, _, _)) = best_by_key.get(&key) {
                                let _ = fs::remove_file(old_path).await;
                                debug!(
                                    "Removed duplicate cover file (lower priority): {:?}",
                                    old_path
                                );
                            }
                            best_by_key.insert(key, (path, metadata.len(), created, priority));
                        } else {
                            // This file has lower priority, delete it
                            let _ = fs::remove_file(&path).await;
                            debug!("Removed duplicate cover file (lower priority): {:?}", path);
                        }
                    }
                } else {
                    // Expired, delete
                    expired_files.push(path);
                }
            }
        }

        // Delete expired files
        for path in expired_files {
            let _ = fs::remove_file(&path).await;
        }

        // Second pass: add the best file for each key to memory cache
        let mut loaded = 0u64;
        for (key, (path, size, created, _priority)) in best_by_key {
            let cache_entry = CacheEntry {
                file_path: path,
                last_access: SystemTime::now(),
                size_bytes: size,
                created,
            };

            self.add_to_memory_cache(key, cache_entry).await;
            loaded += 1;
        }

        info!("Loaded {} cover cache entries from disk", loaded);

        // Enforce size limit after loading all entries
        self.enforce_size_limit().await;

        Ok(())
    }

    /// Get cache statistics
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub async fn stats(&self) -> CacheStats {
        let memory_cache = self.memory_cache.read().await;
        let current_size = *self.current_size.read().await;

        CacheStats {
            entries: memory_cache.len(),
            size_bytes: current_size,
            max_size_bytes: self.max_size_bytes,
        }
    }

    /// Clear all cache entries
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub async fn clear(&self) -> Result<()> {
        let mut cache = self.memory_cache.write().await;
        cache.clear();
        *self.current_size.write().await = 0;

        let mut entries = fs::read_dir(&self.cache_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if CANDIDATE_EXTENSIONS.contains(&ext) {
                let _ = fs::remove_file(path).await;
            }
        }

        Ok(())
    }
}

/// Cache statistics
// API conservada para uso externo.
#[allow(dead_code)]
#[derive(Debug, Clone, serde::Serialize)]
pub struct CacheStats {
    pub entries: usize,
    pub size_bytes: u64,
    pub max_size_bytes: u64,
}

impl Clone for CoverCache {
    fn clone(&self) -> Self {
        Self {
            memory_cache: self.memory_cache.clone(),
            cache_dir: self.cache_dir.clone(),
            http_client: self.http_client.clone(),
            max_size_bytes: self.max_size_bytes,
            ttl_seconds: self.ttl_seconds,
            current_size: self.current_size.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn test_config(cache_dir: PathBuf) -> Config {
        Config {
            cache_dir: cache_dir.to_string_lossy().to_string(),
            ..Config::default()
        }
    }

    async fn spawn_one_shot_image_server() -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("local addr");
        let handle = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                // Read the request (best-effort) so the client can send fully.
                let _ = socket.read(&mut buf).await;
                let body = b"fake-jpeg-bytes";
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.write_all(body).await;
                let _ = socket.flush().await;
                let _ = socket.shutdown().await;
            }
        });
        (format!("http://{}/cover.jpg", addr), handle)
    }

    #[tokio::test]
    async fn get_cover_uncached_returns_within_timeout() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new(&config).expect("create cache");

        let (url, server) = spawn_one_shot_image_server().await;

        let result = tokio::time::timeout(
            Duration::from_secs(5),
            cache.get_cover("deadlock-test", 64, &url),
        )
        .await;

        let path = result
            .expect("get_cover deadlocked / timed out")
            .expect("get_cover failed");
        assert!(path.exists());

        server.await.expect("server task");
        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn get_cover_cached_on_disk_does_not_download() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new(&config).expect("create cache");

        let cover_id = "cached";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"already-on-disk";
        tokio::fs::write(&file_path, contents)
            .await
            .expect("write cached cover");

        // Empty URL: if code tries to download, it will fail; we expect disk hit.
        let result =
            tokio::time::timeout(Duration::from_secs(2), cache.get_cover(cover_id, size, "")).await;

        let path = result
            .expect("get_cover timed out (unexpected download?)")
            .expect("get_cover should serve cached file");
        assert_eq!(path, file_path);
        let served = tokio::fs::read(&path).await.expect("read served");
        assert_eq!(served, contents);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn enforce_size_limit_removes_disk_file() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        // Use a very small limit to force eviction
        let cache =
            CoverCache::new_with_limits(&config, 100, 30 * 24 * 60 * 60).expect("create cache");

        let cover_id = "evict-test";
        let size = 256u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"x".repeat(150); // Larger than the 100-byte limit
        tokio::fs::write(&file_path, &contents)
            .await
            .expect("write cached cover");

        // Add to cache via get_cached (disk hit path)
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached from disk");

        // Now add another entry that will force eviction
        let cover_id2 = "evict-test-2";
        let size2 = 256u32;
        let key2 = CoverCache::cache_key(cover_id2, size2);
        let file_path2 = cache_dir.join(format!("{}.jpg", key2));
        let contents2 = b"y".repeat(150);
        tokio::fs::write(&file_path2, &contents2)
            .await
            .expect("write second cached cover");

        let _ = cache
            .get_cached(cover_id2, size2)
            .await
            .expect("get_cached second entry");

        // Give some time for the background enforcement to run
        tokio::time::sleep(Duration::from_millis(100)).await;

        // The first file should have been evicted and removed from disk
        assert!(
            !file_path.exists(),
            "first file should have been removed from disk"
        );
        // The second file should still exist
        assert!(file_path2.exists(), "second file should still exist");

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn disk_hit_counts_size_once() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new_with_limits(&config, 200 * 1024 * 1024, 30 * 24 * 60 * 60)
            .expect("create cache");

        let cover_id = "disk-hit";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"disk-hit-content";
        tokio::fs::write(&file_path, contents)
            .await
            .expect("write cached cover");

        // Initial size should be 0
        let stats_before = cache.stats().await;
        assert_eq!(stats_before.size_bytes, 0);

        // get_cached should hit disk and add to memory cache
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached from disk");

        // Size should now include the entry exactly once
        let stats_after = cache.stats().await;
        assert_eq!(stats_after.size_bytes, contents.len() as u64);

        // Second get_cached should not double-count
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached again");
        let stats_after2 = cache.stats().await;
        assert_eq!(stats_after2.size_bytes, contents.len() as u64);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn ttl_expiry_decrements_size() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        // Very short TTL (1 second)
        let cache =
            CoverCache::new_with_limits(&config, 200 * 1024 * 1024, 1).expect("create cache");

        let cover_id = "ttl-test";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"ttl-content";
        tokio::fs::write(&file_path, contents)
            .await
            .expect("write cached cover");

        // Add to memory cache via get_cached
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached from disk");

        let stats_after_add = cache.stats().await;
        assert_eq!(stats_after_add.size_bytes, contents.len() as u64);

        // Wait for TTL to expire
        tokio::time::sleep(Duration::from_secs(2)).await;

        // Request again - should expire and remove from memory
        let result = cache.get_cached(cover_id, size).await;
        assert!(result.is_err(), "should fail after TTL expiry");

        // Size should be decremented
        let stats_after_expiry = cache.stats().await;
        assert_eq!(stats_after_expiry.size_bytes, 0);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn clear_resets_size() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new_with_limits(&config, 200 * 1024 * 1024, 30 * 24 * 60 * 60)
            .expect("create cache");

        let cover_id = "clear-test";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"clear-content";
        tokio::fs::write(&file_path, contents)
            .await
            .expect("write cached cover");

        // Add to cache
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached from disk");

        let stats_before = cache.stats().await;
        assert_eq!(stats_before.size_bytes, contents.len() as u64);
        assert_eq!(stats_before.entries, 1);

        // Clear the cache
        cache.clear().await.expect("clear cache");

        let stats_after = cache.stats().await;
        assert_eq!(stats_after.size_bytes, 0);
        assert_eq!(stats_after.entries, 0);

        // Disk file should also be removed
        assert!(!file_path.exists(), "disk file should be removed by clear");

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn oversize_entry_terminates() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        // Limit smaller than the entry
        let cache =
            CoverCache::new_with_limits(&config, 50, 30 * 24 * 60 * 60).expect("create cache");

        let cover_id = "oversize";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"x".repeat(100); // 100 bytes, larger than 50-byte limit
        tokio::fs::write(&file_path, &contents)
            .await
            .expect("write oversized cover");

        // Add to cache
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached from disk");

        // enforce_size_limit should terminate without infinite loop
        // Use timeout as safeguard
        let result = tokio::time::timeout(Duration::from_secs(2), async {
            cache.enforce_size_limit().await;
        })
        .await;

        assert!(result.is_ok(), "enforce_size_limit should terminate");

        // The entry should be evicted (size exceeds limit)
        let stats = cache.stats().await;
        assert_eq!(stats.size_bytes, 0);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn replace_entry_adjusts_size() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        // Use a large limit so we don't trigger eviction
        let cache = CoverCache::new_with_limits(&config, 200 * 1024 * 1024, 30 * 24 * 60 * 60)
            .expect("create cache");

        let cover_id = "replace-test";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);
        let file_path = cache_dir.join(format!("{}.jpg", key));

        // First entry: 50 bytes
        let contents1 = b"x".repeat(50);
        tokio::fs::write(&file_path, &contents1)
            .await
            .expect("write first cover");

        // Add first entry to cache
        let entry1 = CacheEntry {
            file_path: file_path.clone(),
            last_access: SystemTime::now(),
            size_bytes: contents1.len() as u64,
            created: SystemTime::now(),
        };
        cache.add_to_memory_cache(key.clone(), entry1).await;

        let stats_after_first = cache.stats().await;
        assert_eq!(stats_after_first.size_bytes, 50);

        // Replace with second entry: 100 bytes (different size)
        let contents2 = b"y".repeat(100);
        tokio::fs::write(&file_path, &contents2)
            .await
            .expect("write second cover");

        let entry2 = CacheEntry {
            file_path: file_path.clone(),
            last_access: SystemTime::now(),
            size_bytes: contents2.len() as u64,
            created: SystemTime::now(),
        };
        cache.add_to_memory_cache(key, entry2).await;

        // Size should reflect ONLY the last entry (100), not the sum (150)
        let stats_after_replace = cache.stats().await;
        assert_eq!(stats_after_replace.size_bytes, 100);
        assert_eq!(stats_after_replace.entries, 1);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    // ==================== NEW TESTS FOR cover-cache-format-extension ====================

    #[tokio::test]
    async fn download_webp_writes_webp_extension() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new(&config).expect("create cache");

        // WebP magic bytes: RIFF....WEBP
        let webp_bytes = b"RIFF\x00\x00\x00\x00WEBP";
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("local addr");
        let server_handle = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = socket.read(&mut buf).await;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/webp\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    webp_bytes.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.write_all(webp_bytes).await;
                let _ = socket.flush().await;
                let _ = socket.shutdown().await;
            }
        });
        let url = format!("http://{}/cover.webp", addr);

        let result = tokio::time::timeout(
            Duration::from_secs(5),
            cache.get_cover("webp-test", 64, &url),
        )
        .await;

        let path = result
            .expect("get_cover deadlocked / timed out")
            .expect("get_cover failed");

        // The file should have .webp extension, not .jpg
        assert!(
            path.extension().and_then(|s| s.to_str()) == Some("webp"),
            "Expected .webp extension, got {:?}",
            path.extension()
        );
        assert!(path.exists());

        server_handle.await.expect("server task");
        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn get_cached_finds_file_by_any_known_extension() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new(&config).expect("create cache");

        let cover_id = "multi-ext";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);

        // Create a file with .webp extension
        let file_path = cache_dir.join(format!("{}.webp", key));
        let contents = b"webp-content";
        tokio::fs::write(&file_path, contents)
            .await
            .expect("write cached cover");

        // get_cached should find it via probing
        let result = cache.get_cached(cover_id, size).await;
        assert!(result.is_ok(), "should find .webp file via probing");
        let path = result.unwrap();
        assert_eq!(path, file_path);

        let served = tokio::fs::read(&path).await.expect("read served");
        assert_eq!(served, contents);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn get_cached_still_finds_legacy_jpg() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new(&config).expect("create cache");

        let cover_id = "legacy-jpg";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);

        // Create a file with .jpg extension (legacy)
        let file_path = cache_dir.join(format!("{}.jpg", key));
        let contents = b"legacy-jpg-content";
        tokio::fs::write(&file_path, contents)
            .await
            .expect("write cached cover");

        // get_cached should find it via probing (jpg is first in CANDIDATE_EXTENSIONS)
        let result = cache.get_cached(cover_id, size).await;
        assert!(result.is_ok(), "should find legacy .jpg file via probing");
        let path = result.unwrap();
        assert_eq!(path, file_path);

        let served = tokio::fs::read(&path).await.expect("read served");
        assert_eq!(served, contents);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn load_from_disk_loads_multiple_extensions() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());

        // Create cache directory first (new_with_limits_internal does this, but we need it before writing files)
        std::fs::create_dir_all(&cache_dir).expect("create cache dir");

        // Create files with different extensions
        let key1 = CoverCache::cache_key("id1", 128);
        let key2 = CoverCache::cache_key("id2", 256);
        let key3 = CoverCache::cache_key("id3", 512);

        tokio::fs::write(cache_dir.join(format!("{}.jpg", key1)), b"jpg-content")
            .await
            .expect("write jpg");
        tokio::fs::write(cache_dir.join(format!("{}.webp", key2)), b"webp-content")
            .await
            .expect("write webp");
        tokio::fs::write(cache_dir.join(format!("{}.png", key3)), b"png-content")
            .await
            .expect("write png");

        // Trigger load_from_disk by creating a new cache instance (which loads on startup)
        // We use new_with_limits with load_from_disk=true
        let cache = CoverCache::new_with_limits_internal(
            &config,
            200 * 1024 * 1024,
            30 * 24 * 60 * 60,
            true,
        )
        .expect("create cache with disk load");

        // Wait a bit for the background load task to complete
        tokio::time::sleep(Duration::from_millis(100)).await;

        // All three should be in memory cache with correct keys
        let stats = cache.stats().await;
        assert_eq!(stats.entries, 3, "should load all three extensions");

        // Verify each can be retrieved
        assert!(cache.get_cached("id1", 128).await.is_ok());
        assert!(cache.get_cached("id2", 256).await.is_ok());
        assert!(cache.get_cached("id3", 512).await.is_ok());

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn clear_removes_all_known_extensions() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        let cache = CoverCache::new(&config).expect("create cache");

        let key = CoverCache::cache_key("clear-ext", 128);

        // Create files with different extensions
        tokio::fs::write(cache_dir.join(format!("{}.jpg", key)), b"jpg-content")
            .await
            .expect("write jpg");
        tokio::fs::write(cache_dir.join(format!("{}.webp", key)), b"webp-content")
            .await
            .expect("write webp");
        tokio::fs::write(cache_dir.join(format!("{}.bin", key)), b"bin-content")
            .await
            .expect("write bin");

        // Add one to memory cache
        let _ = cache
            .get_cached("clear-ext", 128)
            .await
            .expect("get_cached");

        // Clear the cache
        cache.clear().await.expect("clear cache");

        // All files should be removed
        assert!(
            !cache_dir.join(format!("{}.jpg", key)).exists(),
            ".jpg should be removed"
        );
        assert!(
            !cache_dir.join(format!("{}.webp", key)).exists(),
            ".webp should be removed"
        );
        assert!(
            !cache_dir.join(format!("{}.bin", key)).exists(),
            ".bin should be removed"
        );

        // Memory cache should be empty
        let stats = cache.stats().await;
        assert_eq!(stats.entries, 0);
        assert_eq!(stats.size_bytes, 0);

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn rewrite_format_removes_sibling() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());
        // Use very short TTL to simulate expiration
        let cache =
            CoverCache::new_with_limits(&config, 200 * 1024 * 1024, 1).expect("create cache");

        let cover_id = "rewrite-test";
        let size = 128u32;
        let key = CoverCache::cache_key(cover_id, size);

        // First, create a .jpg file (legacy)
        let jpg_path = cache_dir.join(format!("{}.jpg", key));
        tokio::fs::write(&jpg_path, b"legacy-jpg")
            .await
            .expect("write jpg");

        // Add to cache via get_cached
        let _ = cache
            .get_cached(cover_id, size)
            .await
            .expect("get_cached jpg");

        // Wait for TTL to expire
        tokio::time::sleep(Duration::from_secs(2)).await;

        // Now download a WebP version (same key, different format) - cache entry expired
        let webp_bytes = b"RIFF\x00\x00\x00\x00WEBP";
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("local addr");
        let server_handle = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = socket.read(&mut buf).await;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/webp\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    webp_bytes.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.write_all(webp_bytes).await;
                let _ = socket.flush().await;
                let _ = socket.shutdown().await;
            }
        });
        let url = format!("http://{}/cover.webp", addr);

        // Now get_cover should download and write as .webp (since cache expired)
        let path = cache
            .get_cover(cover_id, size, &url)
            .await
            .expect("get_cover webp");

        // The new file should be .webp
        assert_eq!(
            path.extension().and_then(|s| s.to_str()),
            Some("webp"),
            "Expected .webp extension for new download"
        );

        // The old .jpg should be gone (sibling removal)
        assert!(!jpg_path.exists(), "legacy .jpg sibling should be removed");

        server_handle.await.expect("server task");
        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }

    #[tokio::test]
    async fn load_from_disk_dedupes_same_key() {
        let cache_dir =
            std::env::temp_dir().join(format!("dank-cache-test-{}", uuid::Uuid::new_v4()));
        let config = test_config(cache_dir.clone());

        // Create cache directory first
        std::fs::create_dir_all(&cache_dir).expect("create cache dir");

        // Create TWO files with the SAME key but different extensions
        let key = CoverCache::cache_key("dedupe-test", 64);
        let jpg_path = cache_dir.join(format!("{}.jpg", key));
        let webp_path = cache_dir.join(format!("{}.webp", key));

        tokio::fs::write(&jpg_path, b"jpg-content")
            .await
            .expect("write jpg");
        tokio::fs::write(&webp_path, b"webp-content")
            .await
            .expect("write webp");

        // Trigger load_from_disk by creating a new cache instance (which loads on startup)
        // We use new_with_limits_internal with load_from_disk=true
        let cache = CoverCache::new_with_limits_internal(
            &config,
            200 * 1024 * 1024,
            30 * 24 * 60 * 60,
            true,
        )
        .expect("create cache with disk load");

        // Wait a bit for the background load task to complete
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Verify (a) memory_cache has a single entry for that key
        let stats = cache.stats().await;
        assert_eq!(
            stats.entries, 1,
            "memory cache should have exactly one entry for the deduplicated key"
        );

        // Verify (b) on disk only ONE file remains (the one with higher priority extension)
        // CANDIDATE_EXTENSIONS = ["jpg", "png", "webp", "gif", "avif", "bin"]
        // jpg has higher priority than webp, so jpg should be kept
        let jpg_exists = jpg_path.exists();
        let webp_exists = webp_path.exists();

        assert!(
            jpg_exists != webp_exists,
            "exactly one file should remain on disk, but jpg_exists={}, webp_exists={}",
            jpg_exists,
            webp_exists
        );

        // The kept file should be the one with higher priority (jpg)
        assert!(
            jpg_exists,
            "jpg should be kept (higher priority in CANDIDATE_EXTENSIONS)"
        );
        assert!(!webp_exists, "webp should be removed (lower priority)");

        let _ = tokio::fs::remove_dir_all(cache_dir).await;
    }
}
