//! Binary single-producer, single-consumer (SPSC) batch ring buffer designed for zero-per-entity
//! IPC between Rust and a Java 25 sidecar via Panama FFM (`java.lang.foreign.MemorySegment`).
//!
//! All integers are encoded little-endian and every header/record boundary is 8-byte aligned so
//! Java `ValueLayout` reads align naturally with zero padding surprises.
//!
//! # Layout
//!
//! ## Ring Header (`HEADER_LEN = 64` bytes, cache-line sized)
//! - `0..8`:   magic `b"FFSRING1"`
//! - `8..12`:  version `u32` (`1`)
//! - `12..16`: flags `u32` (`0` reserved)
//! - `16..24`: payload capacity `u64` (power of two, `>= 64`)
//! - `24..32`: producer `head` `u64` (monotonically increasing byte cursor)
//! - `32..40`: consumer `tail` `u64` (monotonically increasing byte cursor)
//! - `40..48`: `dropped` `u64` (records rejected due to backpressure)
//! - `48..64`: reserved zeros
//!
//! ## Record Frame (`RECORD_HEADER_LEN = 8` bytes + aligned payload)
//! - `0..2`: `kind: u16` (`1..=4` typed records, `0xFFFF` wrap-around skip sentinel)
//! - `2..4`: `flags: u16`
//! - `4..8`: `len: u32` (unpadded payload byte length; slot size is `align8(8 + len)`)

use std::fmt;

/// Magic signature identifying an initialized batch ring buffer.
pub const MAGIC: &[u8; 8] = b"FFSRING1";
/// Current binary layout version.
pub const VERSION: u32 = 1;
/// Cache-line-sized ring header length in bytes.
pub const HEADER_LEN: usize = 64;
/// Minimum valid payload capacity in bytes (must be a power of two).
pub const MIN_CAPACITY: usize = 64;
/// Per-record header length in bytes.
pub const RECORD_HEADER_LEN: usize = 8;

/// Record kind for [`TickSummary`].
pub const KIND_TICK_SUMMARY: u16 = 1;
/// Record kind for [`BlockDeltaBatch`].
pub const KIND_BLOCK_DELTA_BATCH: u16 = 2;
/// Record kind for [`EntityPosBatch`].
pub const KIND_ENTITY_POS_BATCH: u16 = 3;
/// Record kind for [`PlayerEventBatch`].
pub const KIND_PLAYER_EVENT_BATCH: u16 = 4;
/// Sentinel record kind padding the tail of the ring on wrap-around.
pub const KIND_SKIP_SENTINEL: u16 = 0xFFFF;

const OFF_MAGIC: usize = 0;
const OFF_VERSION: usize = 8;
const OFF_FLAGS: usize = 12;
const OFF_CAPACITY: usize = 16;
const OFF_HEAD: usize = 24;
const OFF_TAIL: usize = 32;
const OFF_DROPPED: usize = 40;

const TICK_SUMMARY_LEN: usize = 32;
const BLOCK_DELTA_HEADER_LEN: usize = 16;
const BLOCK_DELTA_ENTRY_LEN: usize = 8;
const ENTITY_POS_HEADER_LEN: usize = 8;
const ENTITY_POS_ENTRY_LEN: usize = 40;
const PLAYER_EVENT_HEADER_LEN: usize = 8;
const PLAYER_EVENT_ENTRY_LEN: usize = 24;

/// Errors returned by ring-buffer initialization, validation, push, or pop operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RingError {
    /// Backing buffer is shorter than `HEADER_LEN + capacity` or cannot hold `MIN_CAPACITY`.
    BufferTooSmall { actual: usize, minimum: usize },
    /// Payload capacity is zero, below `MIN_CAPACITY`, above `u32::MAX`, or not a power of two.
    InvalidCapacity(usize),
    /// Magic bytes do not equal [`MAGIC`].
    BadMagic([u8; 8]),
    /// Format version does not equal [`VERSION`].
    UnsupportedVersion { found: u32, expected: u32 },
    /// Header `capacity` does not match the backing buffer size or is misaligned.
    CorruptHeader(&'static str),
    /// Record frame header or length is malformed or extends past the producer cursor.
    CorruptFrame(&'static str),
    /// Record payload is malformed, truncated, or has an unexpected kind.
    CorruptPayload(&'static str),
    /// Ring has insufficient contiguous free space; the record was dropped and `dropped` incremented.
    RingFull { needed: usize, available: usize },
    /// Single record exceeds the ring's total payload capacity.
    RecordTooLarge { needed: usize, capacity: usize },
    /// Payload length exceeds `u32::MAX`.
    LengthOverflow(usize),
}

impl fmt::Display for RingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooSmall { actual, minimum } => {
                write!(f, "ring buffer too small: {actual} bytes (need {minimum})")
            }
            Self::InvalidCapacity(cap) => {
                write!(
                    f,
                    "invalid ring capacity {cap}: must be a power of two >= {MIN_CAPACITY}"
                )
            }
            Self::BadMagic(found) => write!(f, "invalid ring magic: {found:?}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(f, "unsupported ring version {found} (expected {expected})")
            }
            Self::CorruptHeader(msg) => write!(f, "corrupt ring header: {msg}"),
            Self::CorruptFrame(msg) => write!(f, "corrupt ring frame: {msg}"),
            Self::CorruptPayload(msg) => write!(f, "corrupt ring payload: {msg}"),
            Self::RingFull { needed, available } => {
                write!(
                    f,
                    "ring buffer full (needed {needed} bytes, {available} available)"
                )
            }
            Self::RecordTooLarge { needed, capacity } => {
                write!(
                    f,
                    "record slot ({needed} bytes) exceeds ring capacity ({capacity} bytes)"
                )
            }
            Self::LengthOverflow(len) => write!(f, "payload length {len} exceeds u32::MAX"),
        }
    }
}

impl std::error::Error for RingError {}

/// Decoded header of a popped record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordHeader {
    pub kind: u16,
    pub flags: u16,
    pub len: u32,
}

/// Per-tick summary pushed once per server tick (`kind = 1`, 32 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickSummary {
    pub tick: u64,
    pub dt_nanos: u64,
    pub loaded_chunks: u32,
    pub player_count: u32,
    pub entity_count: u32,
}

/// Single block state change inside a chunk section (`local_pos` encodes `(y<<8)|(z<<4)|x`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDelta {
    pub local_pos: u16,
    pub state_id: u32,
}

/// Compact batch of block updates within one chunk (`kind = 2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDeltaBatch {
    pub dimension_id: u32,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub deltas: Vec<BlockDelta>,
}

/// Single entity position and rotation sample (naturally 8-byte aligned for FFM reads).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityPos {
    pub entity_id: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Batch of entity transform updates (`kind = 3`).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityPosBatch {
    pub entities: Vec<EntityPos>,
}

/// Compact player lifecycle event kind inside [`PlayerEventBatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PlayerBatchEventKind {
    Join = 1,
    Leave = 2,
    Respawn = 3,
    DimensionChange = 4,
    Death = 5,
}

impl PlayerBatchEventKind {
    fn from_u8(raw: u8) -> Result<Self, RingError> {
        match raw {
            1 => Ok(Self::Join),
            2 => Ok(Self::Leave),
            3 => Ok(Self::Respawn),
            4 => Ok(Self::DimensionChange),
            5 => Ok(Self::Death),
            _ => Err(RingError::CorruptPayload("unknown player event kind")),
        }
    }
}

/// Single player event entry inside [`PlayerEventBatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBatchEvent {
    pub uuid: [u8; 16],
    pub kind: PlayerBatchEventKind,
    pub flags: u8,
    pub value: i32,
}

/// Batch of player lifecycle events (`kind = 4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerEventBatch {
    pub events: Vec<PlayerBatchEvent>,
}

/// Owned, decoded hot-path batch record.
#[derive(Debug, Clone, PartialEq)]
pub enum BatchRecord {
    TickSummary(TickSummary),
    BlockDeltaBatch(BlockDeltaBatch),
    EntityPosBatch(EntityPosBatch),
    PlayerEventBatch(PlayerEventBatch),
}

const fn align8(n: usize) -> Option<usize> {
    match n.checked_add(7) {
        Some(v) => Some(v & !7),
        None => None,
    }
}

fn read_u16_le(buf: &[u8], off: usize) -> Result<u16, RingError> {
    let bytes: [u8; 2] = buf
        .get(off..off + 2)
        .ok_or(RingError::CorruptPayload("truncated u16"))?
        .try_into()
        .map_err(|_| RingError::CorruptPayload("truncated u16"))?;
    Ok(u16::from_le_bytes(bytes))
}

fn read_u32_le(buf: &[u8], off: usize) -> Result<u32, RingError> {
    let bytes: [u8; 4] = buf
        .get(off..off + 4)
        .ok_or(RingError::CorruptPayload("truncated u32"))?
        .try_into()
        .map_err(|_| RingError::CorruptPayload("truncated u32"))?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_i32_le(buf: &[u8], off: usize) -> Result<i32, RingError> {
    Ok(read_u32_le(buf, off)? as i32)
}

fn read_u64_le(buf: &[u8], off: usize) -> Result<u64, RingError> {
    let bytes: [u8; 8] = buf
        .get(off..off + 8)
        .ok_or(RingError::CorruptPayload("truncated u64"))?
        .try_into()
        .map_err(|_| RingError::CorruptPayload("truncated u64"))?;
    Ok(u64::from_le_bytes(bytes))
}

fn read_f32_le(buf: &[u8], off: usize) -> Result<f32, RingError> {
    Ok(f32::from_bits(read_u32_le(buf, off)?))
}

fn read_f64_le(buf: &[u8], off: usize) -> Result<f64, RingError> {
    Ok(f64::from_bits(read_u64_le(buf, off)?))
}

impl TickSummary {
    /// Encode into a caller-provided buffer (appends 32 bytes).
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.dt_nanos.to_le_bytes());
        out.extend_from_slice(&self.loaded_chunks.to_le_bytes());
        out.extend_from_slice(&self.player_count.to_le_bytes());
        out.extend_from_slice(&self.entity_count.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }

    /// Decode an exact 32-byte payload.
    pub fn decode(payload: &[u8]) -> Result<Self, RingError> {
        if payload.len() != TICK_SUMMARY_LEN {
            return Err(RingError::CorruptPayload("TickSummary length mismatch"));
        }
        Ok(Self {
            tick: read_u64_le(payload, 0)?,
            dt_nanos: read_u64_le(payload, 8)?,
            loaded_chunks: read_u32_le(payload, 16)?,
            player_count: read_u32_le(payload, 20)?,
            entity_count: read_u32_le(payload, 24)?,
        })
    }
}

impl BlockDeltaBatch {
    /// Encode into a caller-provided buffer.
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), RingError> {
        let count = u32::try_from(self.deltas.len())
            .map_err(|_| RingError::LengthOverflow(self.deltas.len()))?;
        out.reserve(BLOCK_DELTA_HEADER_LEN + self.deltas.len() * BLOCK_DELTA_ENTRY_LEN);
        out.extend_from_slice(&self.dimension_id.to_le_bytes());
        out.extend_from_slice(&self.chunk_x.to_le_bytes());
        out.extend_from_slice(&self.chunk_z.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        for d in &self.deltas {
            out.extend_from_slice(&d.local_pos.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&d.state_id.to_le_bytes());
        }
        Ok(())
    }

    /// Decode a `BlockDeltaBatch` payload with strict length checks.
    pub fn decode(payload: &[u8]) -> Result<Self, RingError> {
        if payload.len() < BLOCK_DELTA_HEADER_LEN {
            return Err(RingError::CorruptPayload(
                "BlockDeltaBatch header truncated",
            ));
        }
        let dimension_id = read_u32_le(payload, 0)?;
        let chunk_x = read_i32_le(payload, 4)?;
        let chunk_z = read_i32_le(payload, 8)?;
        let count = read_u32_le(payload, 12)? as usize;
        let expected = count
            .checked_mul(BLOCK_DELTA_ENTRY_LEN)
            .and_then(|n| n.checked_add(BLOCK_DELTA_HEADER_LEN))
            .ok_or(RingError::CorruptPayload("BlockDeltaBatch size overflow"))?;
        if payload.len() != expected {
            return Err(RingError::CorruptPayload("BlockDeltaBatch length mismatch"));
        }
        let mut deltas = Vec::with_capacity(count);
        for i in 0..count {
            let off = BLOCK_DELTA_HEADER_LEN + i * BLOCK_DELTA_ENTRY_LEN;
            deltas.push(BlockDelta {
                local_pos: read_u16_le(payload, off)?,
                state_id: read_u32_le(payload, off + 4)?,
            });
        }
        Ok(Self {
            dimension_id,
            chunk_x,
            chunk_z,
            deltas,
        })
    }
}

impl EntityPosBatch {
    /// Encode into a caller-provided buffer.
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), RingError> {
        let count = u32::try_from(self.entities.len())
            .map_err(|_| RingError::LengthOverflow(self.entities.len()))?;
        out.reserve(ENTITY_POS_HEADER_LEN + self.entities.len() * ENTITY_POS_ENTRY_LEN);
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for e in &self.entities {
            out.extend_from_slice(&e.entity_id.to_le_bytes());
            out.extend_from_slice(&e.yaw.to_bits().to_le_bytes());
            out.extend_from_slice(&e.pitch.to_bits().to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&e.x.to_bits().to_le_bytes());
            out.extend_from_slice(&e.y.to_bits().to_le_bytes());
            out.extend_from_slice(&e.z.to_bits().to_le_bytes());
        }
        Ok(())
    }

    /// Decode an `EntityPosBatch` payload with strict length checks.
    pub fn decode(payload: &[u8]) -> Result<Self, RingError> {
        if payload.len() < ENTITY_POS_HEADER_LEN {
            return Err(RingError::CorruptPayload("EntityPosBatch header truncated"));
        }
        let count = read_u32_le(payload, 0)? as usize;
        let expected = count
            .checked_mul(ENTITY_POS_ENTRY_LEN)
            .and_then(|n| n.checked_add(ENTITY_POS_HEADER_LEN))
            .ok_or(RingError::CorruptPayload("EntityPosBatch size overflow"))?;
        if payload.len() != expected {
            return Err(RingError::CorruptPayload("EntityPosBatch length mismatch"));
        }
        let mut entities = Vec::with_capacity(count);
        for i in 0..count {
            let off = ENTITY_POS_HEADER_LEN + i * ENTITY_POS_ENTRY_LEN;
            entities.push(EntityPos {
                entity_id: read_u32_le(payload, off)?,
                yaw: read_f32_le(payload, off + 4)?,
                pitch: read_f32_le(payload, off + 8)?,
                x: read_f64_le(payload, off + 16)?,
                y: read_f64_le(payload, off + 24)?,
                z: read_f64_le(payload, off + 32)?,
            });
        }
        Ok(Self { entities })
    }
}

impl PlayerEventBatch {
    /// Encode into a caller-provided buffer.
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), RingError> {
        let count = u32::try_from(self.events.len())
            .map_err(|_| RingError::LengthOverflow(self.events.len()))?;
        out.reserve(PLAYER_EVENT_HEADER_LEN + self.events.len() * PLAYER_EVENT_ENTRY_LEN);
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for ev in &self.events {
            out.extend_from_slice(&ev.uuid);
            out.push(ev.kind as u8);
            out.push(ev.flags);
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&ev.value.to_le_bytes());
        }
        Ok(())
    }

    /// Decode a `PlayerEventBatch` payload with strict length checks.
    pub fn decode(payload: &[u8]) -> Result<Self, RingError> {
        if payload.len() < PLAYER_EVENT_HEADER_LEN {
            return Err(RingError::CorruptPayload(
                "PlayerEventBatch header truncated",
            ));
        }
        let count = read_u32_le(payload, 0)? as usize;
        let expected = count
            .checked_mul(PLAYER_EVENT_ENTRY_LEN)
            .and_then(|n| n.checked_add(PLAYER_EVENT_HEADER_LEN))
            .ok_or(RingError::CorruptPayload("PlayerEventBatch size overflow"))?;
        if payload.len() != expected {
            return Err(RingError::CorruptPayload(
                "PlayerEventBatch length mismatch",
            ));
        }
        let mut events = Vec::with_capacity(count);
        for i in 0..count {
            let off = PLAYER_EVENT_HEADER_LEN + i * PLAYER_EVENT_ENTRY_LEN;
            let uuid: [u8; 16] = payload
                .get(off..off + 16)
                .ok_or(RingError::CorruptPayload("truncated player uuid"))?
                .try_into()
                .map_err(|_| RingError::CorruptPayload("truncated player uuid"))?;
            events.push(PlayerBatchEvent {
                uuid,
                kind: PlayerBatchEventKind::from_u8(payload[off + 16])?,
                flags: payload[off + 17],
                value: read_i32_le(payload, off + 20)?,
            });
        }
        Ok(Self { events })
    }
}

/// Safe, zero-allocation SPSC batch ring operating over a caller-owned byte slice.
///
/// The backing slice may live on the heap, in shared memory, or in an `mmap` region without
/// changing a single byte of the format.
pub struct BatchRing<'a> {
    buf: &'a mut [u8],
    capacity: usize,
}

impl<'a> BatchRing<'a> {
    /// Initialize a fresh ring buffer inside `buf` with payload capacity `capacity`.
    ///
    /// `capacity` must be a power of two `>= MIN_CAPACITY`, and `buf.len()` must be at least
    /// `HEADER_LEN + capacity`.
    pub fn init(buf: &'a mut [u8], capacity: usize) -> Result<Self, RingError> {
        validate_capacity(capacity)?;
        let minimum = HEADER_LEN
            .checked_add(capacity)
            .ok_or(RingError::InvalidCapacity(capacity))?;
        if buf.len() < minimum {
            return Err(RingError::BufferTooSmall {
                actual: buf.len(),
                minimum,
            });
        }
        buf[..HEADER_LEN].fill(0);
        buf[OFF_MAGIC..OFF_MAGIC + 8].copy_from_slice(MAGIC);
        buf[OFF_VERSION..OFF_VERSION + 4].copy_from_slice(&VERSION.to_le_bytes());
        buf[OFF_FLAGS..OFF_FLAGS + 4].copy_from_slice(&0u32.to_le_bytes());
        buf[OFF_CAPACITY..OFF_CAPACITY + 8].copy_from_slice(&(capacity as u64).to_le_bytes());
        Ok(Self { buf, capacity })
    }

    /// Attach to an already-initialized ring buffer, strictly validating its header.
    pub fn attach(buf: &'a mut [u8]) -> Result<Self, RingError> {
        let minimum = HEADER_LEN + MIN_CAPACITY;
        if buf.len() < minimum {
            return Err(RingError::BufferTooSmall {
                actual: buf.len(),
                minimum,
            });
        }
        let magic: [u8; 8] = buf[OFF_MAGIC..OFF_MAGIC + 8]
            .try_into()
            .map_err(|_| RingError::CorruptHeader("truncated magic"))?;
        if &magic != MAGIC {
            return Err(RingError::BadMagic(magic));
        }
        let version = read_u32_le(buf, OFF_VERSION)?;
        if version != VERSION {
            return Err(RingError::UnsupportedVersion {
                found: version,
                expected: VERSION,
            });
        }
        let capacity_u64 = read_u64_le(buf, OFF_CAPACITY)?;
        let capacity = usize::try_from(capacity_u64)
            .map_err(|_| RingError::CorruptHeader("capacity overflows usize"))?;
        validate_capacity(capacity)?;
        let required = HEADER_LEN
            .checked_add(capacity)
            .ok_or(RingError::CorruptHeader("header + capacity overflows"))?;
        if buf.len() < required {
            return Err(RingError::BufferTooSmall {
                actual: buf.len(),
                minimum: required,
            });
        }
        let head = read_u64_le(buf, OFF_HEAD)?;
        let tail = read_u64_le(buf, OFF_TAIL)?;
        if head % 8 != 0 || tail % 8 != 0 {
            return Err(RingError::CorruptHeader("head/tail not 8-byte aligned"));
        }
        let used = head.wrapping_sub(tail);
        if used > capacity as u64 {
            return Err(RingError::CorruptHeader("used bytes exceed capacity"));
        }
        Ok(Self { buf, capacity })
    }

    /// Payload region capacity in bytes (power of two).
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Monotonically increasing producer cursor in bytes.
    pub fn head(&self) -> u64 {
        read_u64_le(self.buf, OFF_HEAD).expect("header validated")
    }

    /// Monotonically increasing consumer cursor in bytes.
    pub fn tail(&self) -> u64 {
        read_u64_le(self.buf, OFF_TAIL).expect("header validated")
    }

    /// Total records dropped due to [`RingError::RingFull`] backpressure.
    pub fn dropped(&self) -> u64 {
        read_u64_le(self.buf, OFF_DROPPED).expect("header validated")
    }

    /// Bytes currently occupied in the ring (including any unconsumed skip sentinel).
    pub fn used_bytes(&self) -> usize {
        self.head().wrapping_sub(self.tail()) as usize
    }

    /// Total bytes available in the ring (may require a skip sentinel on wrap-around).
    pub fn free_bytes(&self) -> usize {
        self.capacity.saturating_sub(self.used_bytes())
    }

    fn set_head(&mut self, value: u64) {
        self.buf[OFF_HEAD..OFF_HEAD + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn set_tail(&mut self, value: u64) {
        self.buf[OFF_TAIL..OFF_TAIL + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn inc_dropped(&mut self) {
        let next = self.dropped().saturating_add(1);
        self.buf[OFF_DROPPED..OFF_DROPPED + 8].copy_from_slice(&next.to_le_bytes());
    }

    /// Push a raw record with caller-supplied `kind`, `flags`, and `payload`.
    ///
    /// On [`RingError::RingFull`], increments `dropped` and leaves `head` and payload bytes
    /// untouched (never writes partial records).
    pub fn push_raw(&mut self, kind: u16, flags: u16, payload: &[u8]) -> Result<(), RingError> {
        if kind == KIND_SKIP_SENTINEL {
            return Err(RingError::CorruptFrame("skip sentinel is reserved"));
        }
        let len_u32 =
            u32::try_from(payload.len()).map_err(|_| RingError::LengthOverflow(payload.len()))?;
        let unpadded = RECORD_HEADER_LEN
            .checked_add(payload.len())
            .ok_or(RingError::LengthOverflow(payload.len()))?;
        let slot = align8(unpadded).ok_or(RingError::LengthOverflow(payload.len()))?;
        if slot > self.capacity {
            return Err(RingError::RecordTooLarge {
                needed: slot,
                capacity: self.capacity,
            });
        }

        let head = self.head();
        let tail = self.tail();
        let used = head.wrapping_sub(tail) as usize;
        let available = self.capacity.saturating_sub(used);
        let mask = (self.capacity - 1) as u64;
        let mut write_off = (head & mask) as usize;
        let tail_space = self.capacity - write_off;

        if tail_space < slot {
            // Need a wrap-around skip sentinel covering `tail_space` bytes + `slot` at offset 0.
            let total_needed = tail_space.saturating_add(slot);
            if total_needed > available {
                self.inc_dropped();
                return Err(RingError::RingFull {
                    needed: total_needed,
                    available,
                });
            }
            let skip_len = (tail_space - RECORD_HEADER_LEN) as u32;
            let abs_skip = HEADER_LEN + write_off;
            self.buf[abs_skip..abs_skip + 2].copy_from_slice(&KIND_SKIP_SENTINEL.to_le_bytes());
            self.buf[abs_skip + 2..abs_skip + 4].copy_from_slice(&0u16.to_le_bytes());
            self.buf[abs_skip + 4..abs_skip + 8].copy_from_slice(&skip_len.to_le_bytes());
            self.set_head(head.wrapping_add(tail_space as u64));
            write_off = 0;
        } else if slot > available {
            self.inc_dropped();
            return Err(RingError::RingFull {
                needed: slot,
                available,
            });
        }

        let abs = HEADER_LEN + write_off;
        self.buf[abs..abs + 2].copy_from_slice(&kind.to_le_bytes());
        self.buf[abs + 2..abs + 4].copy_from_slice(&flags.to_le_bytes());
        self.buf[abs + 4..abs + 8].copy_from_slice(&len_u32.to_le_bytes());
        self.buf[abs + RECORD_HEADER_LEN..abs + RECORD_HEADER_LEN + payload.len()]
            .copy_from_slice(payload);
        // Zero trailing alignment bytes for determinism.
        let pad_start = abs + RECORD_HEADER_LEN + payload.len();
        let pad_end = abs + slot;
        if pad_end > pad_start {
            self.buf[pad_start..pad_end].fill(0);
        }
        let cur_head = self.head();
        self.set_head(cur_head.wrapping_add(slot as u64));
        Ok(())
    }

    /// Pop the next record into `out` (reusing its allocation), skipping any wrap-around
    /// sentinel automatically. Returns `Ok(None)` when empty.
    pub fn pop_into(&mut self, out: &mut Vec<u8>) -> Result<Option<RecordHeader>, RingError> {
        let mask = (self.capacity - 1) as u64;
        loop {
            let head = self.head();
            let tail = self.tail();
            if head == tail {
                return Ok(None);
            }
            let used = head.wrapping_sub(tail) as usize;
            if used > self.capacity {
                return Err(RingError::CorruptHeader("used bytes exceed capacity"));
            }
            let read_off = (tail & mask) as usize;
            let tail_space = self.capacity - read_off;
            if tail_space < RECORD_HEADER_LEN || used < RECORD_HEADER_LEN {
                return Err(RingError::CorruptFrame("truncated record header"));
            }
            let abs = HEADER_LEN + read_off;
            let kind = read_u16_le(self.buf, abs)?;
            let flags = read_u16_le(self.buf, abs + 2)?;
            let len = read_u32_le(self.buf, abs + 4)?;
            let unpadded = RECORD_HEADER_LEN
                .checked_add(len as usize)
                .ok_or(RingError::CorruptFrame("record length overflow"))?;

            if kind == KIND_SKIP_SENTINEL {
                if unpadded != tail_space || unpadded % 8 != 0 || unpadded > used {
                    return Err(RingError::CorruptFrame("invalid skip sentinel length"));
                }
                self.set_tail(tail.wrapping_add(unpadded as u64));
                continue;
            }

            let slot = align8(unpadded).ok_or(RingError::CorruptFrame("record slot overflow"))?;
            if slot > tail_space || slot > used {
                return Err(RingError::CorruptFrame("record exceeds ring or producer"));
            }
            out.clear();
            out.extend_from_slice(
                &self.buf[abs + RECORD_HEADER_LEN..abs + RECORD_HEADER_LEN + len as usize],
            );
            self.set_tail(tail.wrapping_add(slot as u64));
            return Ok(Some(RecordHeader { kind, flags, len }));
        }
    }

    /// Encode and push a typed [`BatchRecord`], reusing `scratch`.
    pub fn push_record(
        &mut self,
        record: &BatchRecord,
        scratch: &mut Vec<u8>,
    ) -> Result<(), RingError> {
        scratch.clear();
        let kind = match record {
            BatchRecord::TickSummary(v) => {
                v.encode_into(scratch);
                KIND_TICK_SUMMARY
            }
            BatchRecord::BlockDeltaBatch(v) => {
                v.encode_into(scratch)?;
                KIND_BLOCK_DELTA_BATCH
            }
            BatchRecord::EntityPosBatch(v) => {
                v.encode_into(scratch)?;
                KIND_ENTITY_POS_BATCH
            }
            BatchRecord::PlayerEventBatch(v) => {
                v.encode_into(scratch)?;
                KIND_PLAYER_EVENT_BATCH
            }
        };
        self.push_raw(kind, 0, scratch)
    }

    /// Pop and decode the next typed [`BatchRecord`], reusing `scratch`.
    pub fn pop_record(&mut self, scratch: &mut Vec<u8>) -> Result<Option<BatchRecord>, RingError> {
        let Some(header) = self.pop_into(scratch)? else {
            return Ok(None);
        };
        let record = match header.kind {
            KIND_TICK_SUMMARY => BatchRecord::TickSummary(TickSummary::decode(scratch)?),
            KIND_BLOCK_DELTA_BATCH => {
                BatchRecord::BlockDeltaBatch(BlockDeltaBatch::decode(scratch)?)
            }
            KIND_ENTITY_POS_BATCH => BatchRecord::EntityPosBatch(EntityPosBatch::decode(scratch)?),
            KIND_PLAYER_EVENT_BATCH => {
                BatchRecord::PlayerEventBatch(PlayerEventBatch::decode(scratch)?)
            }
            _ => return Err(RingError::CorruptPayload("unknown record kind")),
        };
        Ok(Some(record))
    }
}

fn validate_capacity(capacity: usize) -> Result<(), RingError> {
    if capacity < MIN_CAPACITY || !capacity.is_power_of_two() || capacity > (u32::MAX as usize) {
        return Err(RingError::InvalidCapacity(capacity));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_validation_rejects_corrupt_magic_version_and_capacity() {
        let mut too_small = vec![0u8; HEADER_LEN + MIN_CAPACITY - 1];
        assert!(matches!(
            BatchRing::init(&mut too_small, MIN_CAPACITY),
            Err(RingError::BufferTooSmall { .. })
        ));

        let mut buf = vec![0u8; HEADER_LEN + 192];
        assert!(matches!(
            BatchRing::init(&mut buf, 192),
            Err(RingError::InvalidCapacity(192))
        ));
        assert!(matches!(
            BatchRing::init(&mut buf, 32),
            Err(RingError::InvalidCapacity(32))
        ));

        let mut good = vec![0u8; HEADER_LEN + 128];
        let _ = BatchRing::init(&mut good, 128).unwrap();

        let mut bad_magic = good.clone();
        bad_magic[0] ^= 0xFF;
        assert!(matches!(
            BatchRing::attach(&mut bad_magic),
            Err(RingError::BadMagic(_))
        ));

        let mut bad_ver = good.clone();
        bad_ver[OFF_VERSION..OFF_VERSION + 4].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            BatchRing::attach(&mut bad_ver),
            Err(RingError::UnsupportedVersion {
                found: 2,
                expected: 1
            })
        ));

        let mut bad_align = good;
        bad_align[OFF_HEAD..OFF_HEAD + 8].copy_from_slice(&3u64.to_le_bytes());
        assert!(matches!(
            BatchRing::attach(&mut bad_align),
            Err(RingError::CorruptHeader(_))
        ));
    }

    #[test]
    fn wrap_around_skip_sentinel_and_attach_preserve_order() {
        let mut buf = vec![0u8; HEADER_LEN + 128];
        let mut ring = BatchRing::init(&mut buf, 128).unwrap();
        let mut scratch = Vec::new();

        // Push 88-byte payload -> slot 96 bytes (head=96).
        ring.push_raw(1, 0, &[0xAA; 88]).unwrap();
        // Pop it (tail=96, head=96, write_off=96, tail_space=32).
        let h = ring.pop_into(&mut scratch).unwrap().unwrap();
        assert_eq!((h.kind, h.len), (1, 88));
        assert_eq!(scratch, vec![0xAA; 88]);

        // Push 32-byte payload -> slot 40 bytes; does NOT fit in tail_space=32,
        // so producer writes skip sentinel (32 bytes) and wraps to offset 0 (slot 40).
        ring.push_raw(2, 7, &[0xBB; 32]).unwrap();
        assert_eq!(ring.head(), 128 + 40);
        assert_eq!(ring.tail(), 96);

        // Re-attach from raw slice simulating cross-process / FFM handoff.
        let mut attached = BatchRing::attach(&mut buf).unwrap();
        let h2 = attached.pop_into(&mut scratch).unwrap().unwrap();
        assert_eq!((h2.kind, h2.flags, h2.len), (2, 7, 32));
        assert_eq!(scratch, vec![0xBB; 32]);
        assert!(attached.pop_into(&mut scratch).unwrap().is_none());
        assert_eq!(attached.head(), attached.tail());
    }

    #[test]
    fn backpressure_drops_atomically_and_increments_counter() {
        let mut buf = vec![0u8; HEADER_LEN + 64];
        let mut ring = BatchRing::init(&mut buf, 64).unwrap();
        let mut scratch = Vec::new();

        // Fill ring exactly: 56 payload + 8 header = 64 bytes.
        ring.push_raw(1, 0, &[1u8; 56]).unwrap();
        assert_eq!(ring.free_bytes(), 0);
        assert_eq!(ring.dropped(), 0);

        let head_before = ring.head();
        assert!(matches!(
            ring.push_raw(2, 0, &[2u8; 8]),
            Err(RingError::RingFull { .. })
        ));
        assert_eq!(ring.head(), head_before);
        assert_eq!(ring.dropped(), 1);

        // Oversized single record returns RecordTooLarge (distinct from transient RingFull).
        assert!(matches!(
            ring.push_raw(2, 0, &[3u8; 64]),
            Err(RingError::RecordTooLarge { .. })
        ));

        // Existing record remains completely intact.
        let h = ring.pop_into(&mut scratch).unwrap().unwrap();
        assert_eq!(h.kind, 1);
        assert_eq!(scratch, vec![1u8; 56]);
        assert_eq!(ring.dropped(), 1);
    }

    #[test]
    fn corrupt_frame_and_payload_are_rejected_without_panicking() {
        let mut buf = vec![0u8; HEADER_LEN + 64];
        let mut ring = BatchRing::init(&mut buf, 64).unwrap();
        ring.push_raw(KIND_TICK_SUMMARY, 0, &[0u8; TICK_SUMMARY_LEN])
            .unwrap();

        // Corrupt record length past capacity.
        let mut bad_len = buf.clone();
        bad_len[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&999u32.to_le_bytes());
        let mut attached = BatchRing::attach(&mut bad_len).unwrap();
        let mut scratch = Vec::new();
        assert!(matches!(
            attached.pop_into(&mut scratch),
            Err(RingError::CorruptFrame(_))
        ));

        // Corrupt skip sentinel length (must equal remaining tail_space).
        let mut bad_skip = buf;
        bad_skip[HEADER_LEN..HEADER_LEN + 2].copy_from_slice(&KIND_SKIP_SENTINEL.to_le_bytes());
        bad_skip[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&8u32.to_le_bytes());
        let mut attached = BatchRing::attach(&mut bad_skip).unwrap();
        assert!(matches!(
            attached.pop_into(&mut scratch),
            Err(RingError::CorruptFrame(_))
        ));

        // Corrupt TickSummary length.
        assert!(matches!(
            TickSummary::decode(&[0u8; 16]),
            Err(RingError::CorruptPayload(_))
        ));
    }

    #[test]
    fn all_four_typed_batch_records_round_trip_and_align() {
        let mut buf = vec![0u8; HEADER_LEN + 1024];
        let mut ring = BatchRing::init(&mut buf, 1024).unwrap();
        let mut scratch = Vec::new();

        let records = vec![
            BatchRecord::TickSummary(TickSummary {
                tick: 12_345,
                dt_nanos: 49_800_000,
                loaded_chunks: 441,
                player_count: 17,
                entity_count: 320,
            }),
            BatchRecord::BlockDeltaBatch(BlockDeltaBatch {
                dimension_id: 0,
                chunk_x: -12,
                chunk_z: 34,
                deltas: vec![
                    BlockDelta {
                        local_pos: 0x0123,
                        state_id: 42,
                    },
                    BlockDelta {
                        local_pos: 0x0FED,
                        state_id: 37_839,
                    },
                ],
            }),
            BatchRecord::EntityPosBatch(EntityPosBatch {
                entities: vec![
                    EntityPos {
                        entity_id: 101,
                        yaw: -45.5,
                        pitch: 12.25,
                        x: 128.5,
                        y: 64.0,
                        z: -256.75,
                    },
                    EntityPos {
                        entity_id: 202,
                        yaw: 180.0,
                        pitch: 0.0,
                        x: -0.5,
                        y: -60.0,
                        z: 9999.125,
                    },
                ],
            }),
            BatchRecord::PlayerEventBatch(PlayerEventBatch {
                events: vec![
                    PlayerBatchEvent {
                        uuid: [1; 16],
                        kind: PlayerBatchEventKind::Join,
                        flags: 0,
                        value: 0,
                    },
                    PlayerBatchEvent {
                        uuid: [2; 16],
                        kind: PlayerBatchEventKind::DimensionChange,
                        flags: 1,
                        value: -1,
                    },
                ],
            }),
        ];

        for rec in &records {
            ring.push_record(rec, &mut scratch).unwrap();
        }
        assert_eq!(ring.head() % 8, 0);

        for expected in &records {
            let got = ring.pop_record(&mut scratch).unwrap().unwrap();
            assert_eq!(&got, expected);
        }
        assert!(ring.pop_record(&mut scratch).unwrap().is_none());
    }

    #[test]
    fn ten_thousand_entity_updates_pack_into_one_batch() {
        let count = 10_000usize;
        let entities: Vec<EntityPos> = (0..count)
            .map(|i| EntityPos {
                entity_id: i as u32,
                yaw: (i % 360) as f32,
                pitch: ((i % 180) as f32) - 90.0,
                x: i as f64 * 0.25,
                y: 64.0 + (i % 16) as f64,
                z: -(i as f64 * 0.5),
            })
            .collect();
        let batch = BatchRecord::EntityPosBatch(EntityPosBatch { entities });

        // 10,000 * 40 + 8 = 400,008 bytes -> fits easily inside 512 KiB ring in ONE frame!
        let mut buf = vec![0u8; HEADER_LEN + 512 * 1024];
        let mut ring = BatchRing::init(&mut buf, 512 * 1024).unwrap();
        let mut scratch = Vec::new();
        ring.push_record(&batch, &mut scratch).unwrap();
        assert_eq!(
            scratch.len(),
            ENTITY_POS_HEADER_LEN + count * ENTITY_POS_ENTRY_LEN
        );
        assert_eq!(ring.dropped(), 0);

        let popped = ring.pop_record(&mut scratch).unwrap().unwrap();
        assert_eq!(popped, batch);
        assert!(ring.pop_record(&mut scratch).unwrap().is_none());
    }
}
