//! Cross-process zero-copy Rust <-> Java 25 Panama FFM `MemorySegment` interoperability test
//! against the `FFSRING1` binary ring-buffer layout (`batch_ring` + `ring_file`).
//!
//! Generates a small clean-room Java 25 verifier in a temporary directory at test time so no
//! `.java`, `.jar`, or `.class` artifacts are committed. Skips cleanly if `javac` or `java` is
//! not installed.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use horizon_fabric::batch_ring::{
    BatchRecord, BlockDelta, BlockDeltaBatch, EntityPos, EntityPosBatch, PlayerBatchEvent,
    PlayerBatchEventKind, PlayerEventBatch, TickSummary,
};
use horizon_fabric::ring_file::RingFile;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("ffs-ffm-ring-{label}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn find_tool(name: &str) -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let candidate = PathBuf::from(home).join("bin").join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let status = Command::new(name)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    status.success().then(|| PathBuf::from(name))
}

const JAVA_READER_SOURCE: &str = r#"// SPDX-License-Identifier: LGPL-3.0-or-later
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.ByteOrder;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

public final class FfmRingVerifier {
    private static final ValueLayout.OfShort U16 = ValueLayout.JAVA_SHORT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    private static final ValueLayout.OfInt U32 = ValueLayout.JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    private static final ValueLayout.OfLong U64 = ValueLayout.JAVA_LONG_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    private static final ValueLayout.OfFloat F32 = ValueLayout.JAVA_FLOAT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    private static final ValueLayout.OfDouble F64 = ValueLayout.JAVA_DOUBLE_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);

    private static void check(boolean cond, String msg) {
        if (!cond) {
            throw new AssertionError(msg);
        }
    }

    private static long align8(long n) {
        return (n + 7L) & ~7L;
    }

    public static void main(String[] args) throws Exception {
        Path path = Path.of(args[0]);
        try (FileChannel ch = FileChannel.open(path, StandardOpenOption.READ);
             Arena arena = Arena.ofConfined()) {
            MemorySegment seg = ch.map(FileChannel.MapMode.READ_ONLY, 0L, ch.size(), arena);

            byte[] magicBytes = new byte[8];
            for (int i = 0; i < 8; i++) {
                magicBytes[i] = seg.get(ValueLayout.JAVA_BYTE, i);
            }
            String magic = new String(magicBytes, StandardCharsets.US_ASCII);
            check("FFSRING1".equals(magic), "bad magic: " + magic);
            int version = seg.get(U32, 8);
            int flags = seg.get(U32, 12);
            long capacity = seg.get(U64, 16);
            long head = seg.get(U64, 24);
            long tail = seg.get(U64, 32);
            long dropped = seg.get(U64, 40);

            check(version == 1, "bad version: " + version);
            check(flags == 0, "bad flags: " + flags);
            check(capacity == 4096L, "bad capacity: " + capacity);
            check(head > 0L, "head must be > 0");
            check(tail == 0L, "tail must be 0: " + tail);
            check(dropped == 0L, "dropped must be 0: " + dropped);

            long cursor = tail;
            int seen = 0;
            while (cursor < head) {
                long off = 64L + (cursor % capacity);
                int kind = Short.toUnsignedInt(seg.get(U16, off));
                int recLen = seg.get(U32, off + 4L);
                long p = off + 8L;
                if (kind == 0xFFFF) {
                    cursor += align8(8L + Integer.toUnsignedLong(recLen));
                    continue;
                }
                if (kind == 1) { // TickSummary
                    check(recLen == 32, "tick len=" + recLen);
                    check(seg.get(U64, p) == 1001L, "tick");
                    check(seg.get(U64, p + 8L) == 16_666_667L, "dt_nanos");
                    check(seg.get(U32, p + 16L) == 128, "loaded_chunks");
                    check(seg.get(U32, p + 20L) == 4, "player_count");
                    check(seg.get(U32, p + 24L) == 350, "entity_count");
                    seen |= 1;
                } else if (kind == 2) { // BlockDeltaBatch
                    check(seg.get(U32, p) == 0, "dim");
                    check(seg.get(U32, p + 4L) == -12, "chunk_x");
                    check(seg.get(U32, p + 8L) == 34, "chunk_z");
                    check(seg.get(U32, p + 12L) == 2, "delta count");
                    check(Short.toUnsignedInt(seg.get(U16, p + 16L)) == 0x0ABC, "d0 pos");
                    check(seg.get(U32, p + 20L) == 42, "d0 state");
                    check(Short.toUnsignedInt(seg.get(U16, p + 24L)) == 0x0102, "d1 pos");
                    check(seg.get(U32, p + 28L) == 999, "d1 state");
                    seen |= 2;
                } else if (kind == 3) { // EntityPosBatch
                    check(seg.get(U32, p) == 1, "entity count");
                    long e = p + 8L;
                    check(seg.get(U32, e) == 9001, "entity_id");
                    check(Float.compare(seg.get(F32, e + 4L), 90.25f) == 0, "yaw");
                    check(Float.compare(seg.get(F32, e + 8L), -15.5f) == 0, "pitch");
                    check(Double.compare(seg.get(F64, e + 16L), 123.456d) == 0, "x");
                    check(Double.compare(seg.get(F64, e + 24L), 72.0d) == 0, "y");
                    check(Double.compare(seg.get(F64, e + 32L), -987.654d) == 0, "z");
                    seen |= 4;
                } else if (kind == 4) { // PlayerEventBatch
                    check(seg.get(U32, p) == 1, "player event count");
                    long ev = p + 8L;
                    for (int i = 0; i < 16; i++) {
                        check(Byte.toUnsignedInt(seg.get(ValueLayout.JAVA_BYTE, ev + i)) == i + 1, "uuid byte " + i);
                    }
                    check(Byte.toUnsignedInt(seg.get(ValueLayout.JAVA_BYTE, ev + 16L)) == 1, "event kind Join");
                    check(Byte.toUnsignedInt(seg.get(ValueLayout.JAVA_BYTE, ev + 17L)) == 0x05, "event flags");
                    check(seg.get(U32, ev + 20L) == -42, "event value");
                    seen |= 8;
                } else {
                    throw new AssertionError("unexpected record kind: " + kind);
                }
                cursor += align8(8L + Integer.toUnsignedLong(recLen));
            }
            check(seen == 0b1111, "missing record kinds: " + seen);
            System.out.println("FFM_RING_OK head=" + head + " capacity=" + capacity);
        }
    }
}
"#;

#[test]
fn rust_ring_file_reads_cleanly_from_java25_panama_memory_segment() {
    let (Some(javac), Some(java)) = (find_tool("javac"), find_tool("java")) else {
        return;
    };

    let root = temp_dir("java25");
    let ring_path = root.join("ffs-ring.bin");
    let src_path = root.join("FfmRingVerifier.java");
    fs::write(&src_path, JAVA_READER_SOURCE).unwrap();

    let records = vec![
        BatchRecord::TickSummary(TickSummary {
            tick: 1001,
            dt_nanos: 16_666_667,
            loaded_chunks: 128,
            player_count: 4,
            entity_count: 350,
        }),
        BatchRecord::BlockDeltaBatch(BlockDeltaBatch {
            dimension_id: 0,
            chunk_x: -12,
            chunk_z: 34,
            deltas: vec![
                BlockDelta {
                    local_pos: 0x0ABC,
                    state_id: 42,
                },
                BlockDelta {
                    local_pos: 0x0102,
                    state_id: 999,
                },
            ],
        }),
        BatchRecord::EntityPosBatch(EntityPosBatch {
            entities: vec![EntityPos {
                entity_id: 9001,
                yaw: 90.25,
                pitch: -15.5,
                x: 123.456,
                y: 72.0,
                z: -987.654,
            }],
        }),
        BatchRecord::PlayerEventBatch(PlayerEventBatch {
            events: vec![PlayerBatchEvent {
                uuid: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
                kind: PlayerBatchEventKind::Join,
                flags: 0x05,
                value: -42,
            }],
        }),
    ];

    let mut ring = RingFile::create(&ring_path, 4096).expect("create RingFile");
    ring.write_batch(&records).expect("write batch to RingFile");

    let compile = Command::new(&javac)
        .args(["--release", "25", "-d"])
        .arg(&root)
        .arg(&src_path)
        .output()
        .expect("run javac");
    assert!(
        compile.status.success(),
        "javac failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );

    let run = Command::new(&java)
        .args(["--enable-native-access=ALL-UNNAMED", "-cp"])
        .arg(&root)
        .arg("FfmRingVerifier")
        .arg(&ring_path)
        .output()
        .expect("run java FfmRingVerifier");
    assert!(
        run.status.success(),
        "java failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("FFM_RING_OK"),
        "unexpected verifier output: {stdout}"
    );

    let _ = fs::remove_dir_all(&root);
}
