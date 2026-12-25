//! Versioned little-endian binary format (`C2TR`) for [`TrophyCollection`].

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    PendingTrophy, RoomId, Trophy, TrophyArchive, TrophyCollection, TrophyPlatform, TrophyRoom,
    ROOM_SLOTS,
};

const MAGIC: &[u8; 4] = b"C2TR";
const VERSION: u16 = 1;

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

impl TrophyCollection {
    /// Serializes this collection to the versioned `C2TR` binary format.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(MAGIC);
        w.u16(VERSION);
        w.u16(0); // reserved flags
        w.u32(self.active_room_id);
        w.u32(self.next_room_id);
        w.u32(self.rooms.len() as u32);
        w.u32(self.archive.trophies.len() as u32);
        w.u32(self.pending_overflow.len() as u32);

        for room in &self.rooms {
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

        for t in &self.archive.trophies {
            w.trophy(t);
        }

        for p in &self.pending_overflow {
            w.trophy(&p.trophy);
        }

        w.buf
    }

    /// Parses a `C2TR` binary blob into a [`TrophyCollection`] bound to `platform`.
    pub fn from_bytes(data: &[u8], platform: TrophyPlatform) -> Result<Self, String> {
        let mut r = Reader::new(data);
        let magic = r.take(4)?;
        if magic != MAGIC {
            return Err(String::from("not a C2TR trophy collection file"));
        }
        let version = r.u16()?;
        if version != VERSION {
            return Err(format!("unsupported trophy collection version {version}"));
        }
        let _flags = r.u16()?;
        let active_room_id = r.u32()?;
        let next_room_id = r.u32()?;
        let room_count = r.u32()? as usize;
        let archive_count = r.u32()? as usize;
        let pending_count = r.u32()? as usize;

        if room_count == 0 {
            return Err(String::from("trophy collection has no rooms"));
        }

        let mut rooms = Vec::with_capacity(room_count);
        let mut seen_ids: Vec<RoomId> = Vec::with_capacity(room_count);
        for _ in 0..room_count {
            let id = r.u32()?;
            if seen_ids.contains(&id) {
                return Err(format!("duplicate trophy room id {id}"));
            }
            seen_ids.push(id);
            let name = r.string()?;
            let slot_count = r.u32()? as usize;
            if slot_count != ROOM_SLOTS {
                return Err(format!(
                    "unexpected slot count {slot_count} in room {id} (expected {ROOM_SLOTS})"
                ));
            }
            let mut trophies = Vec::with_capacity(ROOM_SLOTS);
            for _ in 0..ROOM_SLOTS {
                let tag = r.u8()?;
                match tag {
                    0 => trophies.push(None),
                    1 => trophies.push(Some(r.trophy()?)),
                    other => {
                        return Err(format!("invalid slot tag {other} in room {id}"));
                    }
                }
            }
            rooms.push(TrophyRoom { id, name, trophies });
        }

        if !seen_ids.contains(&active_room_id) {
            return Err(format!(
                "active trophy room id {active_room_id} is not present"
            ));
        }

        let mut archive = TrophyArchive::new(platform);
        for _ in 0..archive_count {
            archive.trophies.push(r.trophy()?);
        }

        let mut pending_overflow = Vec::with_capacity(pending_count);
        for _ in 0..pending_count {
            pending_overflow.push(PendingTrophy {
                trophy: r.trophy()?,
            });
        }

        r.finish()?;

        Ok(Self {
            platform,
            rooms,
            active_room_id,
            next_room_id,
            archive,
            pending_overflow,
        })
    }
}
