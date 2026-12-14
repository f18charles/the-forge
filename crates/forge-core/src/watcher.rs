use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub struct WatcherHandle {
    _watcher: RecommendedWatcher,
    _thread: std::thread::JoinHandle<()>,
}

impl WatcherHandle {
    pub fn spawn(root: PathBuf, tx: broadcast::Sender<forge_protocol::CoreEvent>) -> Option<Self> {
        let (raw_tx, raw_rx) = channel::<notify::Result<Event>>();
        let mut watcher = RecommendedWatcher::new(raw_tx, Config::default()).ok()?;
        watcher.watch(&root, RecursiveMode::Recursive).ok()?;
        let thread = std::thread::spawn(move || {
            let mut pending: Vec<String> = Vec::new();
            let mut last_emit = Instant::now();
            loop {
                match raw_rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(Ok(event)) => {
                        for p in event.paths {
                            if let Some(rel) = rel_of(&root, &p) {
                                if should_ignore(&rel) {
                                    continue;
                                }
                                if !pending.contains(&rel) {
                                    pending.push(rel);
                                }
                            }
                        }
                    }
                    Ok(Err(_)) => {}
                    Err(_) => {
                        if !pending.is_empty() && last_emit.elapsed() >= Duration::from_millis(150)
                        {
                            let _ = tx.send(forge_protocol::CoreEvent::FsChanged(
                                forge_protocol::FsChanged {
                                    paths: std::mem::take(&mut pending),
                                },
                            ));
                            last_emit = Instant::now();
                        }
                    }
                }
            }
        });
        Some(Self {
            _watcher: watcher,
            _thread: thread,
        })
    }
}

fn rel_of(root: &Path, p: &Path) -> Option<String> {
    p.strip_prefix(root)
        .ok()
        .map(|r| r.to_string_lossy().replace('\\', "/"))
}

fn should_ignore(rel: &str) -> bool {
    rel.starts_with(".git/")
        || rel.starts_with("target/")
        || rel.starts_with("node_modules/")
        || rel == ".forge/forge.db"
        || rel.starts_with(".forge/forge.db-")
        || rel == ".forge/audit.log"
}

// Keep Arc imported for future use in the crate; documented via this note.
#[allow(dead_code)]
fn _unused(_a: Arc<()>) {}
