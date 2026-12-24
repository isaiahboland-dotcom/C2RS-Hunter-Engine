//! An area's `.MAP` and `.RSC` are read in pieces from a pack: a 3DS may
//! have no free block as large as either file (docs/DECISIONS.md, `.RSC`
//! read in pieces).
#![cfg(feature = "std")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use c2_core::area::{TimeOfDay, NO_OBJECT};
use c2_core::load;
use c2_formats::map::{self, Map, CELLS, HALF_CELLS};
use c2_formats::rsc::{self, Rsc};
use c2_vfs::{Backend, Entry, MemBackend, Vfs, VfsError};

/// The files of a [`MemBackend`], served as a pack serves them; `largest`
/// is the most bytes asked for at once.
struct Pack {
    files: MemBackend,
    largest: Arc<AtomicUsize>,
}

struct PackEntry<'a>(Box<dyn Entry + 'a>, &'a AtomicUsize);

impl Entry for PackEntry<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn read_exact_at(&mut self, offset: usize, out: &mut [u8]) -> Result<(), VfsError> {
        self.1.fetch_max(out.len(), Ordering::Relaxed);
        self.0.read_exact_at(offset, out)
    }
}

impl Backend for Pack {
    fn files(&self) -> Vec<String> {
        self.files.files()
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        let data = self.files.read(path)?;
        self.largest.fetch_max(data.len(), Ordering::Relaxed);
        Ok(data)
    }
    fn open_entry(&self, path: &str) -> Result<Box<dyn Entry + '_>, VfsError> {
        Ok(Box::new(PackEntry(
            self.files.open_entry(path)?,
            &self.largest,
        )))
    }
}

fn files() -> MemBackend {
    let map = Map {
        height: vec![10; CELLS],
        texture1: vec![0; CELLS],
        texture2: vec![0; CELLS],
        objects: vec![NO_OBJECT; CELLS],
        flags: vec![0; CELLS],
        light: [vec![1; CELLS], vec![2; CELLS], vec![3; CELLS]],
        water: vec![0; CELLS],
        object_height: vec![0; CELLS],
        fogs: vec![0; HALF_CELLS],
        ambient: vec![0; HALF_CELLS],
    };
    let rsc = Rsc {
        fade_rgb: [[1; 3]; 3],
        trans_rgb: [[2; 3]; 3],
        textures: (0..8).map(|t| vec![t; 128 * 128]).collect(),
        objects: vec![],
        skies: [vec![4; 256 * 256], vec![5; 256 * 256], vec![6; 256 * 256]],
        sky_map: vec![7; 128 * 128],
        fogs: vec![],
        random_sounds: vec![vec![8; 200_001]],
        ambients: vec![],
        waters: vec![],
    };
    let mut mem = MemBackend::new();
    mem.insert("HUNTDAT/AREAS/AREA1.MAP", map::write(&map));
    mem.insert("HUNTDAT/AREAS/AREA1.RSC", rsc::write(&rsc));
    mem
}

#[test]
fn an_area_loads_from_a_pack_without_a_whole_file_read() {
    let largest = Arc::new(AtomicUsize::new(0));
    let mut pack = Vfs::new();
    pack.push(
        "pack",
        Box::new(Pack {
            files: files(),
            largest: largest.clone(),
        }),
    );
    let mut memory = Vfs::new();
    memory.push("memory", Box::new(files()));
    for lean in [false, true] {
        let load = |vfs| {
            load::area_with(vfs, "AREA1", TimeOfDay::Dusk, lean).unwrap_or_else(|e| panic!("{e}"))
        };
        let (a, b) = (load(&pack), load(&memory));
        // Compared without `assert_eq!`, which would print megabytes.
        assert!(a.map == b.map, "map, lean: {lean}");
        assert!(a.rsc == b.rsc, "resources, lean: {lean}");
    }
    assert!(largest.load(Ordering::Relaxed) <= map::PIECE);
}
