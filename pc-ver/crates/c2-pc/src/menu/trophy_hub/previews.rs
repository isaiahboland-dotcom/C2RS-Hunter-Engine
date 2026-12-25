//! Async 3D model preview cache for the Advanced DHC OS Trophy Hub carousels.
//!
//! Each carousel item is keyed by `(TrophyPreviewKey, PathBuf)` so two adjacent
//! identical-skin trophies each own a distinct `Viewer` instance (avoiding
//! `Globals` uniform buffer overwrites inside the same render pass) while
//! keeping built models warm as the user cycles.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use c2_core::trophy_collection::RoomId;

use super::super::specimens::read_car_file;
use super::super::terminal::viewer::{Subject, Viewer};
use crate::gpu::Gpu;

/// Maximum number of built 3D trophy viewers retained in the LRU cache.
const KEEP: usize = 10;

/// Logical carousel slot identity for a 3D trophy preview.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::menu) enum TrophyPreviewKey {
    Archive(usize),
    Room(RoomId, usize),
}

type CacheKey = (TrophyPreviewKey, PathBuf);

/// Build status of a trophy's 3D preview.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::menu) enum PreviewState {
    Ready,
    Pending,
    Failed,
}

struct BuildJob {
    key: CacheKey,
    rx: Receiver<Option<Subject>>,
}

#[derive(Default)]
pub(in crate::menu) struct TrophyPreviews {
    /// Built viewers, most recently used last.
    cache: Vec<(CacheKey, Viewer)>,
    build: Option<BuildJob>,
    /// Keys whose model failed to load (fall back to 2D picture).
    failed: Vec<CacheKey>,
    /// Build on the calling thread (for single-frame screenshots / tests).
    pub(in crate::menu) inline: bool,
}

impl std::fmt::Debug for TrophyPreviews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrophyPreviews")
            .field("cached", &self.cache.len())
            .field("building", &self.build.is_some())
            .field("failed", &self.failed.len())
            .field("inline", &self.inline)
            .finish()
    }
}

impl TrophyPreviews {
    /// Advances pending background builds, queues the first missing entry from
    /// `want` (most urgent first), and animates/spins the `live` centered item.
    pub(in crate::menu) fn update(
        &mut self,
        gpu: &Gpu,
        dt: f32,
        want: &[(TrophyPreviewKey, PathBuf)],
        live: Option<TrophyPreviewKey>,
    ) {
        self.poll(gpu);
        for (key, path) in want.iter().rev() {
            self.touch(*key, path);
        }
        for (key, path) in want {
            self.ask(gpu, (*key, path.clone()));
        }
        for ((key, _), w) in &mut self.cache {
            if live == Some(*key) {
                w.spin(dt);
                w.animate(gpu, dt);
            } else {
                w.animate(gpu, 0.0);
            }
        }
    }

    /// Returns a mutable reference to the built viewer for `(key, path)`, if ready.
    pub(in crate::menu) fn viewer(
        &mut self,
        key: TrophyPreviewKey,
        path: &Path,
    ) -> Option<&mut Viewer> {
        self.cache
            .iter_mut()
            .find(|((k, p), _)| *k == key && p == path)
            .map(|(_, w)| w)
    }

    /// Current build state of `(key, path)`.
    pub(in crate::menu) fn state(&self, key: TrophyPreviewKey, path: &Path) -> PreviewState {
        if self.cache.iter().any(|((k, p), _)| *k == key && p == path) {
            PreviewState::Ready
        } else if self.failed.iter().any(|(k, p)| *k == key && p == path) {
            PreviewState::Failed
        } else {
            PreviewState::Pending
        }
    }

    /// Drops all cached viewers and pending jobs (called on mutations or exit).
    pub(in crate::menu) fn clear(&mut self) {
        self.cache.clear();
        self.build = None;
        self.failed.clear();
    }

    fn touch(&mut self, key: TrophyPreviewKey, path: &Path) {
        if let Some(pos) = self
            .cache
            .iter()
            .position(|((k, p), _)| *k == key && p == path)
        {
            let entry = self.cache.remove(pos);
            self.cache.push(entry);
        }
    }

    fn ask(&mut self, gpu: &Gpu, key: CacheKey) {
        if self.state(key.0, &key.1) != PreviewState::Pending || self.build.is_some() {
            return;
        }
        if self.inline {
            match read_car_file(&key.1)
                .map(Subject::Animal)
                .and_then(|s| Viewer::new(gpu, s))
            {
                Some(v) => self.keep(key, v),
                None => self.failed.push(key),
            }
            return;
        }
        let path = key.1.clone();
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("dhc-trophy-preview".into())
            .spawn(move || {
                let _ = tx.send(read_car_file(&path).map(Subject::Animal));
            });
        match spawned {
            Ok(_) => self.build = Some(BuildJob { key, rx }),
            Err(e) => {
                tracing::warn!("trophy preview worker: {e}");
                self.failed.push(key);
            }
        }
    }

    fn poll(&mut self, gpu: &Gpu) {
        let Some(job) = &self.build else { return };
        let got = match job.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let key = job.key.clone();
        self.build = None;
        match got.and_then(|s| Viewer::new(gpu, s)) {
            Some(v) => self.keep(key, v),
            None => self.failed.push(key),
        }
    }

    fn keep(&mut self, key: CacheKey, mut viewer: Viewer) {
        // Match the animal carousel framing from `terminal/previews.rs`.
        viewer.back_off(1.25);
        if self.cache.len() >= KEEP {
            self.cache.remove(0);
        }
        self.cache.push((key, viewer));
    }
}
