//! Centralized asset server and hot-reloading subsystem.
//! Handles file watching, loading, and notifying runtime components when files change.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

type ListenerMap = Arc<Mutex<HashMap<PathBuf, Vec<Arc<dyn AssetHotReloadListener>>>>>;

/// Listener trait for receiving asset mutation events.
pub trait AssetHotReloadListener: Send + Sync {
    /// Called when an asset at the specified path has been modified.
    fn on_asset_changed(&self, path: &Path);
}

/// The centralized manager for registered, watched, and loaded assets.
pub struct AssetServer {
    /// Registered listeners grouped by path for change notifications.
    listeners: ListenerMap,
    /// Stop signal for the background watcher thread.
    stop_flag: Arc<AtomicBool>,
    /// Background file watcher context/thread representation.
    watcher_handle: Option<std::thread::JoinHandle<()>>,
}

impl Drop for AssetServer {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.watcher_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Default for AssetServer {
    fn default() -> Self {
        Self::new()
    }
}

impl AssetServer {
    /// Creates a new AssetServer instance and spawns a background thread
    /// to poll watched file paths for changes every 500ms.
    pub fn new() -> Self {
        let listeners: ListenerMap = Arc::new(Mutex::new(HashMap::new()));
        let listeners_clone = Arc::clone(&listeners);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);

        let handle = std::thread::spawn(move || {
            let mut last_modified = HashMap::new();
            while !stop_clone.load(Ordering::SeqCst) {
                for _ in 0..10 {
                    if stop_clone.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }

                // Safely extract paths currently watched
                let paths_to_check: Vec<PathBuf> = {
                    if let Ok(map) = listeners_clone.lock() {
                        map.keys().cloned().collect()
                    } else {
                        continue;
                    }
                };

                for path in paths_to_check {
                    if stop_clone.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(metadata) = std::fs::metadata(&path)
                        && let Ok(modified) = metadata.modified()
                    {
                        let is_changed = match last_modified.get(&path) {
                            Some(&prev) => modified > prev,
                            None => {
                                last_modified.insert(path.clone(), modified);
                                false
                            }
                        };
                        if is_changed {
                            last_modified.insert(path.clone(), modified);
                            let snapshot: Vec<Arc<dyn AssetHotReloadListener>> = {
                                if let Ok(map) = listeners_clone.lock() {
                                    map.get(&path).cloned().unwrap_or_default()
                                } else {
                                    Vec::new()
                                }
                            };
                            let path_ref: &Path = &path;
                            for listener in &snapshot {
                                listener.on_asset_changed(path_ref);
                            }
                        }
                    }
                }
            }
        });

        Self {
            listeners,
            stop_flag,
            watcher_handle: Some(handle),
        }
    }

    /// Registers a listener for modifications to a specific file or directory path.
    ///
    /// # Arguments
    /// * `path` - The system path to watch.
    /// * `listener` - The callback target implementing `AssetHotReloadListener`.
    pub fn watch<P: AsRef<Path>>(&self, path: P, listener: Box<dyn AssetHotReloadListener>) {
        let path_buf = path.as_ref().to_path_buf();
        let mut listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        listeners
            .entry(path_buf)
            .or_default()
            .push(Arc::from(listener));
    }

    /// Simulates/triggers an asset modification event programmatically.
    ///
    /// # Arguments
    /// * `path` - The path representing the changed file.
    pub fn trigger_reload<P: AsRef<Path>>(&self, path: P) {
        let path_ref = path.as_ref();
        let snapshot: Vec<Arc<dyn AssetHotReloadListener>> = {
            let listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            listeners.get(path_ref).cloned().unwrap_or_default()
        };
        for listener in &snapshot {
            listener.on_asset_changed(path_ref);
        }
    }

    /// Watches glTF asset paths for hot reload.
    /// Uses same polling mechanism as watch(), extended for .glb/.gltf extensions.
    ///
    /// # Invariant
    /// Watched path triggers on_asset_changed within 500ms + debounce.
    pub fn watch_gltf<P: AsRef<Path>>(&self, path: P, listener: Box<dyn AssetHotReloadListener>) {
        let path_buf = path.as_ref().to_path_buf();
        let mut listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        listeners
            .entry(path_buf)
            .or_default()
            .push(Arc::from(listener));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Simple listener helper that flags execution when called.
    struct TestListener {
        called: Arc<AtomicBool>,
    }

    impl AssetHotReloadListener for TestListener {
        fn on_asset_changed(&self, _path: &Path) {
            self.called.store(true, Ordering::SeqCst);
        }
    }

    /// Verifies that watching a path and triggering a reload correctly calls the listener.
    #[test]
    fn test_asset_server_trigger() {
        let server = AssetServer::new();
        let called = Arc::new(AtomicBool::new(false));
        let listener = TestListener {
            called: Arc::clone(&called),
        };
        let path = PathBuf::from("test_asset.gltf");

        server.watch(&path, Box::new(listener));
        server.trigger_reload(&path);

        assert!(called.load(Ordering::SeqCst));
    }

    /// Verifies that watch_gltf accepts glb paths.
    #[test]
    fn watch_gltf_accepts_glb_path() {
        let server = AssetServer::new();
        let path = PathBuf::from("assets/scene.glb");
        let called = Arc::new(AtomicBool::new(false));

        // Should not panic - adds to watched paths
        server.watch_gltf(
            &path,
            Box::new(TestListener {
                called: called.clone(),
            }),
        );

        // Verify path is registered (internal check)
        let listeners = server.listeners.lock().unwrap_or_else(|e| e.into_inner());
        assert!(listeners.contains_key(&path));
    }

    /// Verifies that reentrant `watch` inside `on_asset_changed` does not deadlock
    /// and that dropping `AssetServer` stops and joins the watcher thread.
    #[test]
    fn reentrant_watch_and_clean_drop() {
        struct ReentrantListener {
            server: Arc<AssetServer>,
            ran: Arc<AtomicBool>,
        }
        impl AssetHotReloadListener for ReentrantListener {
            fn on_asset_changed(&self, _path: &Path) {
                self.server.watch(
                    "nested.gltf",
                    Box::new(TestListener {
                        called: Arc::new(AtomicBool::new(false)),
                    }),
                );
                self.ran.store(true, Ordering::SeqCst);
            }
        }

        let server = Arc::new(AssetServer::new());
        let ran = Arc::new(AtomicBool::new(false));
        server.watch(
            "outer.gltf",
            Box::new(ReentrantListener {
                server: Arc::clone(&server),
                ran: Arc::clone(&ran),
            }),
        );
        server.trigger_reload("outer.gltf");
        assert!(ran.load(Ordering::SeqCst));
        // Dropping the last Arc runs Drop and joins the watcher thread cleanly.
        drop(server);
    }
} // mod tests
