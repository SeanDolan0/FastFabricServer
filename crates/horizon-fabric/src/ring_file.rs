//! Safe, dependency-free file-backed wrapper over [`BatchRing`] (`FFSRING1` binary layout).
//!
//! Designed for cross-process sharing with a Java 25 Panama FFM consumer (`FileChannel.map` +
//! `java.lang.foreign.MemorySegment`) without requiring `unsafe` or `memmap2`.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::batch_ring::{BatchRecord, BatchRing, HEADER_LEN, RingError};

/// Errors returned by [`RingFile`] operations.
#[derive(Debug)]
pub enum RingFileError {
    Io { path: PathBuf, source: io::Error },
    Ring(RingError),
}

impl fmt::Display for RingFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "ring file I/O error at `{}`: {source}", path.display())
            }
            Self::Ring(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for RingFileError {}

impl From<RingError> for RingFileError {
    fn from(value: RingError) -> Self {
        Self::Ring(value)
    }
}

/// Pre-sized file backing a [`BatchRing`] (`FFSRING1`).
pub struct RingFile {
    path: PathBuf,
    file: File,
    buf: Vec<u8>,
}

impl RingFile {
    /// Create (or truncate) a pre-sized `FFSRING1` file with payload capacity `capacity` bytes.
    pub fn create(path: impl Into<PathBuf>, capacity: usize) -> Result<Self, RingFileError> {
        let path = path.into();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|source| RingFileError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let total_len = HEADER_LEN
            .checked_add(capacity)
            .ok_or(RingError::InvalidCapacity(capacity))?;
        let mut buf = vec![0u8; total_len];
        let _ = BatchRing::init(&mut buf, capacity)?;

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .map_err(|source| RingFileError::Io {
                path: path.clone(),
                source,
            })?;

        let mut this = Self { path, file, buf };
        this.flush()?;
        Ok(this)
    }

    /// Open an existing `FFSRING1` file and validate its 64-byte header.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, RingFileError> {
        let path = path.into();
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|source| RingFileError::Io {
                path: path.clone(),
                source,
            })?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|source| RingFileError::Io {
                path: path.clone(),
                source,
            })?;
        let _ = BatchRing::attach(&mut buf)?;
        Ok(Self { path, file, buf })
    }

    /// Path to the backing ring file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Total backing file length (`HEADER_LEN + capacity`).
    pub fn file_len(&self) -> usize {
        self.buf.len()
    }

    /// Payload ring capacity in bytes.
    pub fn capacity(&self) -> Result<usize, RingFileError> {
        usize::try_from(read_header_u64(&self.buf, 16)?)
            .map_err(|_| RingFileError::Ring(RingError::CorruptHeader("capacity overflows usize")))
    }

    /// Current producer cursor (`head`).
    pub fn head(&self) -> Result<u64, RingFileError> {
        read_header_u64(&self.buf, 24)
    }

    /// Current consumer cursor (`tail`).
    pub fn tail(&self) -> Result<u64, RingFileError> {
        read_header_u64(&self.buf, 32)
    }

    /// Number of records dropped due to backpressure.
    pub fn dropped(&self) -> Result<u64, RingFileError> {
        read_header_u64(&self.buf, 40)
    }

    /// Push a batch of records and flush once with `sync_data()`.
    ///
    /// If any record fails (e.g. `RingFull`), the updated header (including `dropped`) is still
    /// flushed before returning the error.
    pub fn write_batch(&mut self, records: &[BatchRecord]) -> Result<(), RingFileError> {
        let mut scratch = Vec::new();
        let push_result = {
            let mut ring = BatchRing::attach(&mut self.buf)?;
            let mut err = None;
            for record in records {
                if let Err(e) = ring.push_record(record, &mut scratch) {
                    err = Some(e);
                    break;
                }
            }
            err
        };
        self.flush()?;
        if let Some(err) = push_result {
            return Err(RingFileError::Ring(err));
        }
        Ok(())
    }

    /// Reload the file, pop up to `max_records`, persist the advanced `tail`, and return them.
    pub fn read_batch(&mut self, max_records: usize) -> Result<Vec<BatchRecord>, RingFileError> {
        self.reload()?;
        let mut scratch = Vec::new();
        let mut out = Vec::new();
        {
            let mut ring = BatchRing::attach(&mut self.buf)?;
            for _ in 0..max_records {
                match ring.pop_record(&mut scratch)? {
                    Some(record) => out.push(record),
                    None => break,
                }
            }
        }
        if !out.is_empty() {
            self.flush()?;
        }
        Ok(out)
    }

    /// Write the full in-memory buffer to disk and call `sync_data()`.
    pub fn flush(&mut self) -> Result<(), RingFileError> {
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|source| RingFileError::Io {
                path: self.path.clone(),
                source,
            })?;
        self.file
            .write_all(&self.buf)
            .map_err(|source| RingFileError::Io {
                path: self.path.clone(),
                source,
            })?;
        self.file.sync_data().map_err(|source| RingFileError::Io {
            path: self.path.clone(),
            source,
        })
    }

    fn reload(&mut self) -> Result<(), RingFileError> {
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|source| RingFileError::Io {
                path: self.path.clone(),
                source,
            })?;
        self.buf.clear();
        self.file
            .read_to_end(&mut self.buf)
            .map_err(|source| RingFileError::Io {
                path: self.path.clone(),
                source,
            })?;
        let _ = BatchRing::attach(&mut self.buf)?;
        Ok(())
    }
}

fn read_header_u64(buf: &[u8], off: usize) -> Result<u64, RingFileError> {
    let bytes: [u8; 8] = buf
        .get(off..off + 8)
        .ok_or(RingFileError::Ring(RingError::CorruptHeader(
            "truncated header field",
        )))?
        .try_into()
        .map_err(|_| RingFileError::Ring(RingError::CorruptHeader("truncated header field")))?;
    Ok(u64::from_le_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch_ring::{
        BlockDelta, BlockDeltaBatch, EntityPos, EntityPosBatch, PlayerBatchEvent,
        PlayerBatchEventKind, PlayerEventBatch, TickSummary,
    };
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "ffs-ring-file-{label}-{}-{id}.bin",
            std::process::id()
        ))
    }

    #[test]
    fn create_write_open_and_read_batch_round_trips() {
        let path = temp_path("roundtrip");
        let records = vec![
            BatchRecord::TickSummary(TickSummary {
                tick: 42,
                dt_nanos: 12_345_678,
                loaded_chunks: 64,
                player_count: 3,
                entity_count: 19,
            }),
            BatchRecord::BlockDeltaBatch(BlockDeltaBatch {
                dimension_id: 0,
                chunk_x: -4,
                chunk_z: 7,
                deltas: vec![BlockDelta {
                    local_pos: 0x0123,
                    state_id: 99,
                }],
            }),
            BatchRecord::EntityPosBatch(EntityPosBatch {
                entities: vec![EntityPos {
                    entity_id: 777,
                    yaw: 45.5,
                    pitch: -12.25,
                    x: 100.5,
                    y: 64.0,
                    z: -200.75,
                }],
            }),
            BatchRecord::PlayerEventBatch(PlayerEventBatch {
                events: vec![PlayerBatchEvent {
                    uuid: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
                    kind: PlayerBatchEventKind::Join,
                    flags: 0x03,
                    value: -7,
                }],
            }),
        ];

        let mut writer = RingFile::create(&path, 1024).expect("create ring file");
        writer.write_batch(&records).expect("write batch");
        assert!(writer.head().unwrap() > 0);
        assert_eq!(writer.dropped().unwrap(), 0);

        let mut reader = RingFile::open(&path).expect("open ring file");
        let popped = reader.read_batch(16).expect("read batch");
        assert_eq!(popped, records);
        assert_eq!(reader.tail().unwrap(), reader.head().unwrap());
        assert!(reader.read_batch(16).unwrap().is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn backpressure_persists_dropped_counter() {
        let path = temp_path("full");
        let mut writer = RingFile::create(&path, 64).expect("create tiny ring file");
        let tick = BatchRecord::TickSummary(TickSummary {
            tick: 1,
            dt_nanos: 1,
            loaded_chunks: 1,
            player_count: 1,
            entity_count: 1,
        });
        let err = writer
            .write_batch(&[tick.clone(), tick])
            .expect_err("second record must hit RingFull");
        assert!(matches!(
            err,
            RingFileError::Ring(RingError::RingFull { .. })
        ));

        let reader = RingFile::open(&path).expect("open ring file");
        assert_eq!(reader.dropped().unwrap(), 1);
        let _ = fs::remove_file(&path);
    }
}
