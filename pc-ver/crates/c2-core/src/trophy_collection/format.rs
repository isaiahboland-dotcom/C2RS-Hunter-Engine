//! Versioned little-endian binary format (`C2TR`) for [`TrophyCollection`].
//!
//! Version 2 adds an optional [`StagedSave`] (the write-ahead copy of the
//! hunter's `.sav`, see `save_file::trophies`) and a checksum of the whole
//! file. Version 1 files are still read. What can't be read is an error,
//! never a guess.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    PendingTrophy, RoomId, Trophy, TrophyArchive, TrophyCollection, TrophyPlatform, TrophyRoom,
    ROOM_SLOTS,
};

const MAGIC: &[u8; 4] = b"C2TR";
const VERSION: u16 = 2;
/// The first version, without staged save and checksum.
const VERSION_1: u16 = 1;
/// Header flag: the save this belonged to was deleted as damaged, and the
/// slot's next hunter takes the collection over.
const FLAG_ADOPT: u16 = 1;
/// The least a room and a trophy take in a file.
const ROOM_BYTES: usize = 12 + ROOM_SLOTS;
const TROPHY_BYTES: usize = 56;

/// A file as it stood: its size and a hash of its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    pub len: u32,
    pub hash: u64,
}

impl Fingerprint {
    pub fn of(bytes: &[u8]) -> Self {
        Fingerprint {
            len: bytes.len() as u32,
            hash: fnv1a(bytes),
        }
    }
}

/// 64-bit FNV-1a.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A `.sav` still to be written, kept in the collection's file until it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedSave {
    /// The whole new file.
    pub save: Vec<u8>,
    /// The `.sav` it replaces (`None`: there was none).
    pub base: Option<Fingerprint>,
}

/// A collection's file, read.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionFile {
    pub collection: TrophyCollection,
    pub staged: Option<StagedSave>,
    /// The slot's next hunter takes the collection over.
    pub adopt: bool,
    /// Written by the first version of the format.
    pub first_version: bool,
}

struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }

    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    fn trophy(&mut self, t: &Trophy) {
        for v in [
            t.ctype, t.weapon, t.phase, t.height, t.weight, t.score, t.date, t.time,
        ] {
            self.i32(v);
        }
        self.f32(t.scale);
        self.f32(t.range);
        for v in t.reserved {
            self.i32(v);
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| String::from("trophy collection offset overflow"))?;
        if end > self.data.len() {
            return Err(format!(
                "truncated trophy collection at offset {}",
                self.pos
            ));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, String> {
        let b = self.take(8)?;
        let mut le = [0; 8];
        le.copy_from_slice(b);
        Ok(u64::from_le_bytes(le))
    }

    /// A count of things that each take at least `size` bytes: more than the
    /// file has left is refused before anything is reserved for them.
    fn count(&mut self, n: u32, size: usize) -> Result<usize, String> {
        let left = self.data.len() - self.pos;
        usize::try_from(n)
            .ok()
            .filter(|n| n.checked_mul(size).is_some_and(|need| need <= left))
            .ok_or_else(|| format!("trophy collection count {n} is more than the file holds"))
    }

    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Result<f32, String> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn string(&mut self) -> Result<String, String> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        core::str::from_utf8(bytes)
            .map(String::from)
            .map_err(|_| String::from("invalid UTF-8 room name in trophy collection"))
    }

    fn trophy(&mut self) -> Result<Trophy, String> {
        let ctype = self.i32()?;
        if ctype == 0 {
            return Err(String::from("empty trophy in trophy collection"));
        }
        let weapon = self.i32()?;
        let phase = self.i32()?;
        let height = self.i32()?;
        let weight = self.i32()?;
        let score = self.i32()?;
        let date = self.i32()?;
        let time = self.i32()?;
        let scale = self.f32()?;
        let range = self.f32()?;
        let reserved = [self.i32()?, self.i32()?, self.i32()?, self.i32()?];
        Ok(Trophy {
            ctype,
            weapon,
            phase,
            height,
            weight,
            score,
            date,
            time,
            scale,
            range,
            reserved,
        })
    }

    fn room(&mut self) -> Result<TrophyRoom, String> {
        let id: RoomId = self.u32()?;
        let name = self.string()?;
        let slot_count = self.u32()? as usize;
        if slot_count != ROOM_SLOTS {
            return Err(format!(
                "unexpected slot count {slot_count} in room {id} (expected {ROOM_SLOTS})"
            ));
        }
        let mut trophies = Vec::with_capacity(ROOM_SLOTS);
        for _ in 0..ROOM_SLOTS {
            match self.u8()? {
                0 => trophies.push(None),
                1 => trophies.push(Some(self.trophy()?)),
                other => return Err(format!("invalid slot tag {other} in room {id}")),
            }
        }
        Ok(TrophyRoom { id, name, trophies })
    }

    fn staged(&mut self) -> Result<Option<StagedSave>, String> {
        if !self.flag()? {
            return Ok(None);
        }
        let len = self.u32()? as usize;
        let save = self.take(len)?.to_vec();
        if c2_formats::sav::parse(&save).is_err() {
            return Err(String::from("the save staged in it can't be read"));
        }
        let base = if self.flag()? {
            Some(Fingerprint {
                len: self.u32()?,
                hash: self.u64()?,
            })
        } else {
            None
        };
        Ok(Some(StagedSave { save, base }))
    }

    fn flag(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("invalid tag {other} in trophy collection")),
        }
    }

    fn finish(self) -> Result<(), String> {
        if self.pos != self.data.len() {
            return Err(format!(
                "trailing bytes in trophy collection ({} extra)",
                self.data.len() - self.pos
            ));
        }
        Ok(())
    }
}

impl CollectionFile {
    /// The file of `collection` with `staged` still to be written.
    pub fn encode(collection: &TrophyCollection, staged: Option<&StagedSave>) -> Vec<u8> {
        Self::encode_flagged(collection, staged, false)
    }

    /// [`encode`](Self::encode); `adopt`: the slot's next hunter takes the
    /// collection over.
    pub fn encode_flagged(
        collection: &TrophyCollection,
        staged: Option<&StagedSave>,
        adopt: bool,
    ) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(MAGIC);
        w.u16(VERSION);
        w.u16(if adopt { FLAG_ADOPT } else { 0 });
        w.u32(collection.active_room_id);
        w.u32(collection.next_room_id);
        w.u32(collection.rooms.len() as u32);
        w.u32(collection.archive.trophies.len() as u32);
        w.u32(collection.pending_overflow.len() as u32);

        for room in &collection.rooms {
            w.u32(room.id);
            let name_bytes = room.name.as_bytes();
            w.u32(name_bytes.len() as u32);
            w.bytes(name_bytes);
            w.u32(ROOM_SLOTS as u32);
            for slot_idx in 0..ROOM_SLOTS {
                match room.trophies.get(slot_idx).and_then(|s| s.as_ref()) {
                    Some(t) => {
                        w.u8(1);
                        w.trophy(t);
                    }
                    None => w.u8(0),
                }
            }
        }

        for t in &collection.archive.trophies {
            w.trophy(t);
        }

        for p in &collection.pending_overflow {
            w.trophy(&p.trophy);
        }

        match staged {
            Some(staged) => {
                w.u8(1);
                w.u32(staged.save.len() as u32);
                w.bytes(&staged.save);
                match staged.base {
                    Some(base) => {
                        w.u8(1);
                        w.u32(base.len);
                        w.u64(base.hash);
                    }
                    None => w.u8(0),
                }
            }
            None => w.u8(0),
        }
        let sum = fnv1a(&w.buf);
        w.u64(sum);
        w.buf
    }

    /// Reads a collection's file for `platform`. More archived trophies than
    /// its cap are accepted (a file from a platform with a larger one).
    pub fn decode(data: &[u8], platform: TrophyPlatform) -> Result<Self, String> {
        let mut r = Reader::new(data);
        if r.take(4)? != MAGIC {
            return Err(String::from("not a C2TR trophy collection file"));
        }
        let version = r.u16()?;
        match version {
            VERSION => {
                let (body, sum) = data
                    .split_last_chunk::<8>()
                    .ok_or_else(|| String::from("truncated trophy collection"))?;
                if fnv1a(body) != u64::from_le_bytes(*sum) {
                    return Err(String::from("trophy collection checksum does not match"));
                }
                r.data = body;
            }
            VERSION_1 => {}
            _ => return Err(format!("unsupported trophy collection version {version}")),
        }
        let flags = r.u16()?;
        let active_room_id = r.u32()?;
        let next_room_id = r.u32()?;
        let (rooms, archived, pending) = (r.u32()?, r.u32()?, r.u32()?);
        let room_count = r.count(rooms, ROOM_BYTES)?;
        let archive_count = r.count(archived, TROPHY_BYTES)?;
        let pending_count = r.count(pending, TROPHY_BYTES)?;

        if room_count == 0 {
            return Err(String::from("trophy collection has no rooms"));
        }

        let mut rooms: Vec<TrophyRoom> = Vec::with_capacity(room_count);
        for _ in 0..room_count {
            let room = r.room()?;
            if rooms.iter().any(|other| other.id == room.id) {
                return Err(format!("duplicate trophy room id {}", room.id));
            }
            rooms.push(room);
        }

        if !rooms.iter().any(|room| room.id == active_room_id) {
            return Err(format!(
                "active trophy room id {active_room_id} is not present"
            ));
        }
        let last_id = rooms.iter().map(|room| room.id).max().unwrap_or_default();

        let mut archive = TrophyArchive::new(platform);
        archive.trophies.reserve_exact(archive_count);
        for _ in 0..archive_count {
            archive.trophies.push(r.trophy()?);
        }

        let mut pending_overflow = Vec::with_capacity(pending_count);
        for _ in 0..pending_count {
            pending_overflow.push(PendingTrophy {
                trophy: r.trophy()?,
            });
        }

        let staged = if version == VERSION {
            r.staged()?
        } else {
            None
        };
        r.finish()?;

        Ok(CollectionFile {
            collection: TrophyCollection {
                platform,
                rooms,
                active_room_id,
                next_room_id: next_room_id.max(last_id.saturating_add(1)),
                archive,
                pending_overflow,
            },
            staged,
            adopt: version == VERSION && flags & FLAG_ADOPT != 0,
            first_version: version == VERSION_1,
        })
    }
}
