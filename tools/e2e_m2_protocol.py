#!/usr/bin/env python3
"""Headless Minecraft 26.4.1 (protocol 779) configuration-phase client for M2 Fabric testing.

Supports connecting to a live dedicated server (`--host` / `--port`) in `vanilla` or `fabric`
mode, or running `--self-test` against an ephemeral loopback mock protocol-779 TCP server.
Zero external dependencies (Python 3 standard library only).
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass, field
import socket
import struct
import sys
import threading
import uuid
import zlib

PROTOCOL_VERSION = 779
MAX_FRAME_BYTES = (1 << 21) - 1  # 2,097,151 B (VarInt21 frame limit)
MAX_UNCOMPRESSED_BYTES = 8_388_608  # 8 MiB

# Packet IDs from crates/horizon-protocol/src/ids.rs (protocol 779 / 26.4.1)
PKT_HS_INTENTION = 0x00
PKT_LOGIN_CB_DISCONNECT = 0x00
PKT_LOGIN_CB_LOGIN_FINISHED = 0x02
PKT_LOGIN_CB_SETUP_COMPRESSION = 0x03
PKT_LOGIN_SB_HELLO = 0x00
PKT_LOGIN_SB_LOGIN_ACKNOWLEDGED = 0x03

PKT_CFG_CB_CUSTOM_PAYLOAD = 0x01
PKT_CFG_CB_DISCONNECT = 0x02
PKT_CFG_CB_FINISH_CONFIGURATION = 0x03
PKT_CFG_CB_KEEP_ALIVE = 0x04
PKT_CFG_CB_PING = 0x05
PKT_CFG_CB_REGISTRY_DATA = 0x07
PKT_CFG_CB_UPDATE_TAGS = 0x0E
PKT_CFG_CB_SELECT_KNOWN_PACKS = 0x0F

PKT_CFG_SB_CUSTOM_PAYLOAD = 0x02
PKT_CFG_SB_FINISH_CONFIGURATION = 0x03
PKT_CFG_SB_KEEP_ALIVE = 0x04
PKT_CFG_SB_PONG = 0x05
PKT_CFG_SB_SELECT_KNOWN_PACKS = 0x07

# Fabric 26.4.1 wire constants (crates/horizon-fabric/src/wire.rs)
FABRIC_PING_ID = 0x00FA_B71C  # 16_430_876
COMMON_VERSION_SUPPORTED = [1]
REGISTRY_ATTR_OPTIONAL = 0x01
MAX_CHANNELS = 8_192
MAX_CHANNEL_NAME_LEN = 128
SAFE_S2C_SPLIT_SIZE = 1_048_576
DEFAULT_MAX_REASSEMBLED_BYTES = 8 * 1024 * 1024

CH_REGISTER = "minecraft:register"
CH_UNREGISTER = "minecraft:unregister"
CH_COMMON_VERSION = "c:version"
CH_COMMON_REGISTER = "c:register"
CH_FABRIC_SPLIT = "fabric:split"
CH_FABRIC_REGISTRY_SYNC = "fabric:registry/sync"
CH_FABRIC_REGISTRY_SYNC_COMPLETE = "fabric:registry/sync/complete"


class ProtocolError(RuntimeError):
    pass


# --- VarInt, string, and minimal nameless-NBT codecs ---


def encode_varint(value: int) -> bytes:
    u = value & 0xFFFF_FFFF
    out = bytearray()
    while True:
        byte = u & 0x7F
        u >>= 7
        if u:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def decode_varint(buf: bytes, offset: int = 0) -> tuple[int, int]:
    result = 0
    shift = 0
    pos = offset
    for i in range(5):
        if pos >= len(buf):
            raise ProtocolError("truncated varint")
        b = buf[pos]
        pos += 1
        if i == 4 and (b & 0xF0):
            raise ProtocolError("varint too long (>32 bits)")
        result |= (b & 0x7F) << shift
        if not (b & 0x80):
            if result & 0x8000_0000:
                result -= 0x1_0000_0000
            return result, pos
        shift += 7
    raise ProtocolError("varint exceeded 5 bytes")


def encode_string(text: str) -> bytes:
    raw = text.encode("utf-8")
    return encode_varint(len(raw)) + raw


def decode_string(buf: bytes, offset: int = 0, max_len: int = 32_767) -> tuple[str, int]:
    n, pos = decode_varint(buf, offset)
    if n < 0 or n > max_len * 4:
        raise ProtocolError(f"invalid string byte length {n}")
    end = pos + n
    if end > len(buf):
        raise ProtocolError("truncated string")
    text = buf[pos:end].decode("utf-8")
    if len(text) > max_len:
        raise ProtocolError(f"string length {len(text)} exceeds limit {max_len}")
    return text, end


def encode_nbt_text(text: str) -> bytes:
    """Encode a minimal nameless TAG_String component (protocol 779 TrustedNbt)."""
    raw = text.encode("utf-8")
    return b"\x08" + struct.pack(">H", len(raw)) + raw


def _read_nbt_payload(tag_type: int, buf: bytes, pos: int) -> tuple[object, int]:
    if tag_type == 0:
        return None, pos
    if tag_type == 1:
        return struct.unpack_from(">b", buf, pos)[0], pos + 1
    if tag_type == 2:
        return struct.unpack_from(">h", buf, pos)[0], pos + 2
    if tag_type == 3:
        return struct.unpack_from(">i", buf, pos)[0], pos + 4
    if tag_type == 4:
        return struct.unpack_from(">q", buf, pos)[0], pos + 8
    if tag_type == 5:
        return struct.unpack_from(">f", buf, pos)[0], pos + 4
    if tag_type == 6:
        return struct.unpack_from(">d", buf, pos)[0], pos + 8
    if tag_type == 7:
        (n,) = struct.unpack_from(">i", buf, pos)
        pos += 4
        return buf[pos : pos + n], pos + n
    if tag_type == 8:
        (n,) = struct.unpack_from(">H", buf, pos)
        pos += 2
        return buf[pos : pos + n].decode("utf-8", errors="replace"), pos + n
    if tag_type == 9:
        elem_type = buf[pos]
        (n,) = struct.unpack_from(">i", buf, pos + 1)
        pos += 5
        items = []
        for _ in range(n):
            v, pos = _read_nbt_payload(elem_type, buf, pos)
            items.append(v)
        return items, pos
    if tag_type == 10:
        obj: dict[str, object] = {}
        while pos < len(buf):
            t = buf[pos]
            pos += 1
            if t == 0:
                break
            (name_len,) = struct.unpack_from(">H", buf, pos)
            pos += 2
            name = buf[pos : pos + name_len].decode("utf-8", errors="replace")
            pos += name_len
            val, pos = _read_nbt_payload(t, buf, pos)
            obj[name] = val
        return obj, pos
    if tag_type == 11:
        (n,) = struct.unpack_from(">i", buf, pos)
        pos += 4
        return list(struct.unpack_from(f">{n}i", buf, pos)), pos + 4 * n
    if tag_type == 12:
        (n,) = struct.unpack_from(">i", buf, pos)
        pos += 4
        return list(struct.unpack_from(f">{n}q", buf, pos)), pos + 8 * n
    raise ProtocolError(f"unsupported NBT tag type {tag_type}")


def decode_nbt_text(buf: bytes) -> str:
    if not buf:
        return ""
    tag_type = buf[0]
    val, _ = _read_nbt_payload(tag_type, buf, 1)
    if isinstance(val, str):
        return val
    if isinstance(val, dict):
        if "text" in val and isinstance(val["text"], str):
            return val["text"]
        if "translate" in val and isinstance(val["translate"], str):
            return val["translate"]
    return str(val)


# --- Fabric 26.4.1 wire codecs ---


def _opt_ns(ns: str) -> str:
    return "" if ns == "minecraft" else ns


def _expand_ns(ns: str) -> str:
    return "minecraft" if ns == "" else ns


def encode_registration_payload(channels: list[str]) -> bytes:
    if len(channels) > MAX_CHANNELS:
        raise ProtocolError(f"too many channels: {len(channels)} > {MAX_CHANNELS}")
    for ch in channels:
        if len(ch) > MAX_CHANNEL_NAME_LEN:
            raise ProtocolError(f"channel too long: {ch}")
    return "\0".join(channels).encode("utf-8")


def decode_registration_payload(data: bytes) -> list[str]:
    if not data:
        return []
    text = data.decode("utf-8")
    channels = [part for part in text.split("\0") if part]
    if len(channels) > MAX_CHANNELS:
        raise ProtocolError(f"too many channels: {len(channels)}")
    return channels


def encode_common_version(versions: list[int]) -> bytes:
    out = bytearray(encode_varint(len(versions)))
    for v in versions:
        out.extend(encode_varint(v))
    return bytes(out)


def decode_common_version(data: bytes) -> list[int]:
    count, pos = decode_varint(data, 0)
    if count < 0 or count > 128:
        raise ProtocolError(f"invalid c:version count {count}")
    versions = []
    for _ in range(count):
        v, pos = decode_varint(data, pos)
        versions.append(v)
    if pos != len(data):
        raise ProtocolError("trailing bytes in c:version")
    return versions


def encode_common_register(version: int, protocol: str, channels: list[str]) -> bytes:
    if len(channels) > MAX_CHANNELS:
        raise ProtocolError(f"too many channels: {len(channels)}")
    out = bytearray(encode_varint(version))
    out.extend(encode_string(protocol))
    out.extend(encode_varint(len(channels)))
    for ch in channels:
        out.extend(encode_string(ch))
    return bytes(out)


def decode_common_register(data: bytes) -> tuple[int, str, list[str]]:
    version, pos = decode_varint(data, 0)
    protocol, pos = decode_string(data, pos, 32)
    count, pos = decode_varint(data, pos)
    if count < 0 or count > MAX_CHANNELS:
        raise ProtocolError(f"invalid c:register channel count {count}")
    channels = []
    for _ in range(count):
        ch, pos = decode_string(data, pos, MAX_CHANNEL_NAME_LEN)
        channels.append(ch)
    if pos != len(data):
        raise ProtocolError("trailing bytes in c:register")
    return version, protocol, channels


@dataclass
class RegistrySyncSection:
    attributes: int
    entries: dict[str, int] = field(default_factory=dict)

    @property
    def is_optional(self) -> bool:
        return (self.attributes & REGISTRY_ATTR_OPTIONAL) != 0


def encode_registry_sync(registries: dict[str, RegistrySyncSection]) -> bytes:
    by_reg_ns: dict[str, list[tuple[str, RegistrySyncSection]]] = {}
    for reg_id, section in sorted(registries.items()):
        ns, path = reg_id.split(":", 1)
        by_reg_ns.setdefault(_opt_ns(ns), []).append((path, section))

    out = bytearray(encode_varint(len(by_reg_ns)))
    for reg_ns, regs in sorted(by_reg_ns.items()):
        out.extend(encode_string(reg_ns))
        out.extend(encode_varint(len(regs)))
        for reg_path, section in regs:
            out.extend(encode_string(reg_path))
            out.append(section.attributes & 0xFF)

            by_entry_ns: dict[str, list[tuple[int, str]]] = {}
            for entry_id, raw_id in section.entries.items():
                ens, epath = entry_id.split(":", 1)
                by_entry_ns.setdefault(_opt_ns(ens), []).append((raw_id, epath))

            out.extend(encode_varint(len(by_entry_ns)))
            last_id = 0
            for entry_ns, items in sorted(by_entry_ns.items()):
                items.sort(key=lambda pair: (pair[0], pair[1]))
                runs: list[list[tuple[int, str]]] = []
                for item in items:
                    if runs and runs[-1][-1][0] + 1 == item[0]:
                        runs[-1].append(item)
                    else:
                        runs.append([item])
                out.extend(encode_string(entry_ns))
                out.extend(encode_varint(len(runs)))
                for run in runs:
                    first_id = run[0][0]
                    out.extend(encode_varint(first_id - last_id))
                    out.extend(encode_varint(len(run)))
                    for raw_id, path in run:
                        out.extend(encode_string(path))
                        last_id = raw_id
    return bytes(out)


def decode_registry_sync(data: bytes) -> dict[str, RegistrySyncSection]:
    reg_ns_count, pos = decode_varint(data, 0)
    if reg_ns_count < 0:
        raise ProtocolError("negative registry namespace count")

    registries: dict[str, RegistrySyncSection] = {}
    for _ in range(reg_ns_count):
        reg_ns_raw, pos = decode_string(data, pos)
        reg_ns = _expand_ns(reg_ns_raw)
        reg_count, pos = decode_varint(data, pos)
        if reg_count < 0:
            raise ProtocolError("negative registry count")
        for _ in range(reg_count):
            reg_path, pos = decode_string(data, pos)
            if pos >= len(data):
                raise ProtocolError("truncated registry attributes byte")
            attrs = data[pos]
            pos += 1
            entry_ns_count, pos = decode_varint(data, pos)
            if entry_ns_count < 0:
                raise ProtocolError("negative entry namespace count")
            entries: dict[str, int] = {}
            last_id = 0
            for _ in range(entry_ns_count):
                entry_ns_raw, pos = decode_string(data, pos)
                entry_ns = _expand_ns(entry_ns_raw)
                run_count, pos = decode_varint(data, pos)
                if run_count < 0:
                    raise ProtocolError("negative run count")
                for _ in range(run_count):
                    delta, pos = decode_varint(data, pos)
                    run_len, pos = decode_varint(data, pos)
                    if run_len <= 0:
                        raise ProtocolError(f"invalid run length {run_len}")
                    first_id = last_id + delta
                    for i in range(run_len):
                        epath, pos = decode_string(data, pos)
                        raw_id = first_id + i
                        entries[f"{entry_ns}:{epath}"] = raw_id
                        last_id = raw_id
            registries[f"{reg_ns}:{reg_path}"] = RegistrySyncSection(attributes=attrs, entries=entries)
    if pos != len(data):
        raise ProtocolError(f"trailing bytes in fabric:registry/sync ({len(data) - pos})")
    return registries


def split_payload(data: bytes, max_chunk: int = SAFE_S2C_SPLIT_SIZE) -> list[bytes]:
    """Split a payload into `fabric:split` chunks: first chunk carries total VarInt length."""
    if max_chunk < 6:
        raise ProtocolError("max_chunk too small for fabric:split")
    header = encode_varint(len(data))
    chunks: list[bytes] = []
    first_take = min(len(data), max_chunk - len(header))
    chunks.append(header + data[:first_take])
    offset = first_take
    while offset < len(data):
        end = min(len(data), offset + max_chunk)
        chunks.append(data[offset:end])
        offset = end
    return chunks


class PayloadReassembler:
    def __init__(self, max_bytes: int = DEFAULT_MAX_REASSEMBLED_BYTES):
        self.max_bytes = max_bytes
        self._expected: int | None = None
        self._buf = bytearray()

    def push(self, chunk: bytes) -> bytes | None:
        if self._expected is None:
            total, pos = decode_varint(chunk, 0)
            if total < 0 or total > self.max_bytes:
                raise ProtocolError(f"split payload total {total} exceeds cap {self.max_bytes}")
            self._expected = total
            body = chunk[pos:]
        else:
            body = chunk
        if len(self._buf) + len(body) > self._expected:
            raise ProtocolError("split payload exceeded declared length")
        self._buf.extend(body)
        if len(self._buf) == self._expected:
            complete = bytes(self._buf)
            self._expected = None
            self._buf.clear()
            return complete
        return None


# --- Framed TCP stream ---


class PacketConn:
    def __init__(self, sock: socket.socket):
        self.sock = sock
        self.compression_threshold = -1

    def _recv_exact(self, n: int) -> bytes:
        buf = bytearray()
        while len(buf) < n:
            chunk = self.sock.recv(n - len(buf))
            if not chunk:
                raise EOFError("socket closed")
            buf.extend(chunk)
        return bytes(buf)

    def _recv_varint(self) -> int:
        result = 0
        shift = 0
        for i in range(5):
            b = self._recv_exact(1)[0]
            if i == 4 and (b & 0xF0):
                raise ProtocolError("frame varint too long")
            result |= (b & 0x7F) << shift
            if not (b & 0x80):
                return result
            shift += 7
        raise ProtocolError("frame varint exceeded 5 bytes")

    def send_packet(self, packet_id: int, body: bytes = b"") -> None:
        payload = encode_varint(packet_id) + body
        if self.compression_threshold >= 0:
            if len(payload) >= self.compression_threshold:
                compressed = zlib.compress(payload)
                inner = encode_varint(len(payload)) + compressed
            else:
                inner = encode_varint(0) + payload
        else:
            inner = payload
        if len(inner) > MAX_FRAME_BYTES:
            raise ProtocolError(f"outgoing frame {len(inner)} exceeds MAX_FRAME_BYTES ({MAX_FRAME_BYTES})")
        self.sock.sendall(encode_varint(len(inner)) + inner)

    def recv_packet(self) -> tuple[int, bytes]:
        frame_len = self._recv_varint()
        if frame_len < 0 or frame_len > MAX_FRAME_BYTES:
            raise ProtocolError(f"incoming frame length {frame_len} out of bounds")
        raw = self._recv_exact(frame_len)
        if self.compression_threshold >= 0:
            data_len, pos = decode_varint(raw, 0)
            if data_len == 0:
                payload = raw[pos:]
            else:
                if data_len > MAX_UNCOMPRESSED_BYTES:
                    raise ProtocolError(f"uncompressed length {data_len} exceeds cap")
                payload = zlib.decompress(raw[pos:])
                if len(payload) != data_len:
                    raise ProtocolError("decompressed length mismatch")
        else:
            payload = raw
        pkt_id, pos = decode_varint(payload, 0)
        return pkt_id, payload[pos:]


@dataclass
class ClientResult:
    finished: bool
    disconnect_reason: str | None = None
    seen_fabric_ping: bool = False
    server_channels: list[str] = field(default_factory=list)
    common_versions: list[int] = field(default_factory=list)
    registries: dict[str, RegistrySyncSection] = field(default_factory=dict)
    split_chunks_received: int = 0
    sent_sync_complete: bool = False


def run_client(
    host: str,
    port: int,
    mode: str,
    username: str = "M2Probe",
    channels: list[str] | None = None,
    timeout: float = 10.0,
) -> ClientResult:
    channels = list(channels) if channels is not None else [CH_COMMON_VERSION, CH_COMMON_REGISTER, CH_FABRIC_REGISTRY_SYNC]
    sock = socket.create_connection((host, port), timeout=timeout)
    sock.settimeout(timeout)
    conn = PacketConn(sock)
    result = ClientResult(finished=False)
    reassembler = PayloadReassembler()

    try:
        # 1. Handshake (intent = 2 = LOGIN)
        hs = encode_varint(PROTOCOL_VERSION) + encode_string(host) + struct.pack(">H", port) + encode_varint(2)
        conn.send_packet(PKT_HS_INTENTION, hs)

        # 2. Login Start (offline UUID)
        player_uuid = uuid.uuid5(uuid.NAMESPACE_DNS, f"OfflinePlayer:{username}")
        conn.send_packet(PKT_LOGIN_SB_HELLO, encode_string(username) + player_uuid.bytes)

        pending_compression = -1
        while True:
            pkt_id, body = conn.recv_packet()
            if pkt_id == PKT_LOGIN_CB_SETUP_COMPRESSION:
                # MC 26.4.1 (protocol 779): store threshold now; apply after LoginAcknowledged.
                pending_compression, _ = decode_varint(body, 0)
            elif pkt_id == PKT_LOGIN_CB_DISCONNECT:
                reason, _ = decode_string(body, 0, 262_144)
                result.disconnect_reason = reason
                return result
            elif pkt_id == PKT_LOGIN_CB_LOGIN_FINISHED:
                conn.send_packet(PKT_LOGIN_SB_LOGIN_ACKNOWLEDGED)
                if pending_compression >= 0:
                    conn.compression_threshold = pending_compression
                break
            else:
                raise ProtocolError(f"unexpected login packet id={pkt_id}")

        # 3. Configuration phase
        if mode == "fabric":
            conn.send_packet(
                PKT_CFG_SB_CUSTOM_PAYLOAD,
                encode_string(CH_REGISTER) + encode_registration_payload(channels),
            )
            conn.send_packet(
                PKT_CFG_SB_CUSTOM_PAYLOAD,
                encode_string(CH_COMMON_VERSION) + encode_common_version(COMMON_VERSION_SUPPORTED),
            )
            conn.send_packet(
                PKT_CFG_SB_CUSTOM_PAYLOAD,
                encode_string(CH_COMMON_REGISTER) + encode_common_register(1, "configuration", channels),
            )

        while True:
            pkt_id, body = conn.recv_packet()
            if pkt_id == PKT_CFG_CB_KEEP_ALIVE:
                conn.send_packet(PKT_CFG_SB_KEEP_ALIVE, body)
            elif pkt_id == PKT_CFG_CB_PING:
                (ping_id,) = struct.unpack(">i", body[:4])
                if ping_id == FABRIC_PING_ID:
                    result.seen_fabric_ping = True
                conn.send_packet(PKT_CFG_SB_PONG, struct.pack(">i", ping_id))
            elif pkt_id == PKT_CFG_CB_SELECT_KNOWN_PACKS:
                conn.send_packet(PKT_CFG_SB_SELECT_KNOWN_PACKS, encode_varint(0))
            elif pkt_id in (
                6,  # RESET_CHAT
                PKT_CFG_CB_REGISTRY_DATA,
                10,  # POST_EFFECTS
                13,  # UPDATE_ENABLED_FEATURES
                PKT_CFG_CB_UPDATE_TAGS,
                16,  # CUSTOM_REPORT_DETAILS
                17,  # SERVER_LINKS
                18,  # CLEAR_DIALOG
                21,  # COMMANDS
            ):
                continue
            elif pkt_id == PKT_CFG_CB_DISCONNECT:
                result.disconnect_reason = decode_nbt_text(body)
                return result
            elif pkt_id == PKT_CFG_CB_CUSTOM_PAYLOAD:
                channel, pos = decode_string(body, 0, MAX_CHANNEL_NAME_LEN)
                data = body[pos:]
                if channel == CH_REGISTER:
                    result.server_channels.extend(decode_registration_payload(data))
                elif channel == CH_COMMON_VERSION:
                    result.common_versions = decode_common_version(data)
                elif channel == CH_FABRIC_SPLIT:
                    result.split_chunks_received += 1
                    assembled = reassembler.push(data)
                    if assembled is not None:
                        inner_ch, inner_pos = decode_string(assembled, 0, MAX_CHANNEL_NAME_LEN)
                        inner_data = assembled[inner_pos:]
                        if inner_ch == CH_FABRIC_REGISTRY_SYNC:
                            result.registries = decode_registry_sync(inner_data)
                            conn.send_packet(
                                PKT_CFG_SB_CUSTOM_PAYLOAD,
                                encode_string(CH_FABRIC_REGISTRY_SYNC_COMPLETE),
                            )
                            result.sent_sync_complete = True
                elif channel == CH_FABRIC_REGISTRY_SYNC:
                    result.registries = decode_registry_sync(data)
                    conn.send_packet(
                        PKT_CFG_SB_CUSTOM_PAYLOAD,
                        encode_string(CH_FABRIC_REGISTRY_SYNC_COMPLETE),
                    )
                    result.sent_sync_complete = True
            elif pkt_id == PKT_CFG_CB_FINISH_CONFIGURATION:
                conn.send_packet(PKT_CFG_SB_FINISH_CONFIGURATION)
                result.finished = True
                return result
            else:
                raise ProtocolError(f"unexpected configuration packet id={pkt_id}")
    finally:
        sock.close()


# --- In-process mock protocol-779 server for --self-test ---


def _run_mock_server(
    srv: socket.socket,
    registries: dict[str, RegistrySyncSection],
    compression_threshold: int = -1,
    split_sync: bool = False,
) -> None:
    try:
        client_sock, _ = srv.accept()
    except OSError:
        return
    with client_sock:
        client_sock.settimeout(10.0)
        conn = PacketConn(client_sock)

        # Handshake
        pkt_id, body = conn.recv_packet()
        assert pkt_id == PKT_HS_INTENTION
        proto, pos = decode_varint(body, 0)
        assert proto == PROTOCOL_VERSION
        _host, pos = decode_string(body, pos, 1024)
        _port, intent_pos = struct.unpack_from(">H", body, pos)[0], pos + 2
        intent, _ = decode_varint(body, intent_pos)
        assert intent == 2

        # Login Start
        pkt_id, body = conn.recv_packet()
        assert pkt_id == PKT_LOGIN_SB_HELLO
        name, pos = decode_string(body, 0, 16)
        u_bytes = body[pos : pos + 16]

        if compression_threshold >= 0:
            conn.send_packet(PKT_LOGIN_CB_SETUP_COMPRESSION, encode_varint(compression_threshold))

        # LoginFinished (GameProfile + session uuid + options u8) — uncompressed in MC 26.4.1.
        profile = u_bytes + encode_string(name) + encode_varint(0)
        options = b"\x01" if compression_threshold >= 0 else b"\x00"
        conn.send_packet(PKT_LOGIN_CB_LOGIN_FINISHED, profile + u_bytes + options)

        pkt_id, _ = conn.recv_packet()
        assert pkt_id == PKT_LOGIN_SB_LOGIN_ACKNOWLEDGED
        if compression_threshold >= 0:
            conn.compression_threshold = compression_threshold

        # Configuration: mirror Fabric server start sequence
        conn.send_packet(
            PKT_CFG_CB_CUSTOM_PAYLOAD,
            encode_string(CH_REGISTER) + encode_registration_payload([CH_COMMON_VERSION, CH_COMMON_REGISTER]),
        )
        conn.send_packet(
            PKT_CFG_CB_CUSTOM_PAYLOAD,
            encode_string(CH_COMMON_VERSION) + encode_common_version([1]),
        )
        conn.send_packet(PKT_CFG_CB_PING, struct.pack(">i", FABRIC_PING_ID))
        conn.send_packet(PKT_CFG_CB_SELECT_KNOWN_PACKS, encode_varint(0))

        is_fabric = False
        sync_sent = False
        sync_done = False

        while True:
            pkt_id, body = conn.recv_packet()
            if pkt_id == PKT_CFG_SB_SELECT_KNOWN_PACKS:
                continue
            elif pkt_id == PKT_CFG_SB_CUSTOM_PAYLOAD:
                ch, pos = decode_string(body, 0, MAX_CHANNEL_NAME_LEN)
                data = body[pos:]
                if ch in (CH_COMMON_VERSION, CH_COMMON_REGISTER):
                    is_fabric = True
                elif ch == CH_FABRIC_REGISTRY_SYNC_COMPLETE:
                    assert data == b""
                    sync_done = True
                    conn.send_packet(PKT_CFG_CB_FINISH_CONFIGURATION)
            elif pkt_id == PKT_CFG_SB_PONG:
                (ping_id,) = struct.unpack(">i", body[:4])
                if ping_id == FABRIC_PING_ID:
                    if not is_fabric:
                        has_required_modded = any(
                            (not s.is_optional) and any(not k.startswith("minecraft:") for k in s.entries)
                            for s in registries.values()
                        )
                        if has_required_modded:
                            conn.send_packet(
                                PKT_CFG_CB_DISCONNECT,
                                encode_nbt_text("Missing required modded registry entries"),
                            )
                            return
                        conn.send_packet(PKT_CFG_CB_FINISH_CONFIGURATION)
                    elif not sync_sent:
                        encoded_sync = encode_registry_sync(registries)
                        if split_sync or len(encoded_sync) > SAFE_S2C_SPLIT_SIZE:
                            wrapped = encode_string(CH_FABRIC_REGISTRY_SYNC) + encoded_sync
                            for chunk in split_payload(wrapped, SAFE_S2C_SPLIT_SIZE):
                                conn.send_packet(
                                    PKT_CFG_CB_CUSTOM_PAYLOAD,
                                    encode_string(CH_FABRIC_SPLIT) + chunk,
                                )
                        else:
                            conn.send_packet(
                                PKT_CFG_CB_CUSTOM_PAYLOAD,
                                encode_string(CH_FABRIC_REGISTRY_SYNC) + encoded_sync,
                            )
                        sync_sent = True
            elif pkt_id == PKT_CFG_SB_FINISH_CONFIGURATION:
                if is_fabric:
                    assert sync_done
                return


def _with_mock_server(
    registries: dict[str, RegistrySyncSection],
    compression_threshold: int = -1,
    split_sync: bool = False,
):
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("127.0.0.1", 0))
    srv.listen(1)
    port = srv.getsockname()[1]
    t = threading.Thread(
        target=_run_mock_server,
        args=(srv, registries, compression_threshold, split_sync),
        daemon=True,
    )
    t.start()
    return srv, port, t


def run_self_test() -> int:
    optional_regs = {
        "minecraft:item": RegistrySyncSection(
            attributes=REGISTRY_ATTR_OPTIONAL,
            entries={"minecraft:air": 0, "minecraft:stone": 1, "demo:widget": 2},
        )
    }
    required_regs = {
        "minecraft:item": RegistrySyncSection(
            attributes=0x00,
            entries={"minecraft:air": 0, "minecraft:stone": 1, "demo:required_block": 2},
        )
    }

    # 1. Vanilla allowed when only OPTIONAL modded registries exist
    srv, port, t = _with_mock_server(optional_regs)
    try:
        res = run_client("127.0.0.1", port, "vanilla")
        assert res.finished and res.disconnect_reason is None, res
        assert res.seen_fabric_ping
    finally:
        t.join(timeout=5.0)
        srv.close()
    print("PASS: self-test 1 (vanilla accepted on OPTIONAL modded registry)")

    # 2. Vanilla rejected when non-OPTIONAL modded registry exists
    srv, port, t = _with_mock_server(required_regs)
    try:
        res = run_client("127.0.0.1", port, "vanilla")
        assert not res.finished and res.disconnect_reason and "required" in res.disconnect_reason.lower(), res
    finally:
        t.join(timeout=5.0)
        srv.close()
    print("PASS: self-test 2 (vanilla rejected on required modded registry)")

    # 3. Fabric happy path (uncompressed)
    srv, port, t = _with_mock_server(required_regs)
    try:
        res = run_client("127.0.0.1", port, "fabric")
        assert res.finished and res.sent_sync_complete and res.seen_fabric_ping, res
        assert res.common_versions == [1], res
        assert res.registries == required_regs, res
    finally:
        t.join(timeout=5.0)
        srv.close()
    print("PASS: self-test 3 (fabric happy path + bulk-delta decode + sync complete)")

    # 4. Fabric large > 2,097,151 B RegistrySyncPayload split & reassembled
    pad = "p" * 80
    big_entries = {f"demo:item_{i:05d}_{pad}": i for i in range(25_000)}
    big_regs = {"minecraft:item": RegistrySyncSection(attributes=0x00, entries=big_entries)}
    big_encoded_len = len(encode_registry_sync(big_regs))
    assert big_encoded_len > MAX_FRAME_BYTES, f"expected > {MAX_FRAME_BYTES}, got {big_encoded_len}"

    srv, port, t = _with_mock_server(big_regs, split_sync=True)
    try:
        res = run_client("127.0.0.1", port, "fabric", timeout=20.0)
        assert res.finished and res.sent_sync_complete, res
        assert res.split_chunks_received >= 3, res.split_chunks_received
        assert res.registries == big_regs
    finally:
        t.join(timeout=10.0)
        srv.close()
    print(f"PASS: self-test 4 (fabric split > MAX_FRAME: {big_encoded_len} B in {res.split_chunks_received} chunks)")

    # 5. Fabric with zlib compression enabled (threshold = 256)
    srv, port, t = _with_mock_server(required_regs, compression_threshold=256)
    try:
        res = run_client("127.0.0.1", port, "fabric")
        assert res.finished and res.sent_sync_complete and res.registries == required_regs, res
    finally:
        t.join(timeout=5.0)
        srv.close()
    print("PASS: self-test 5 (fabric with zlib compression threshold=256)")

    print("ALL M2 PROTOCOL CLIENT SELF-TESTS PASSED")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="run in-process mock protocol-779 suite")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=25565)
    parser.add_argument("--mode", choices=("vanilla", "fabric"), default="fabric")
    parser.add_argument("--username", default="M2Probe")
    parser.add_argument("--timeout", type=float, default=10.0)
    parser.add_argument("--expect-reject", action="store_true")
    parser.add_argument("--expect-contains", default=None)
    parser.add_argument("--expect-registry", action="append", default=[])
    parser.add_argument(
        "--allow-empty-sync",
        action="store_true",
        help="allow fabric mode to finish without fabric:registry/sync when server has no synced registries",
    )
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    res = run_client(args.host, args.port, args.mode, username=args.username, timeout=args.timeout)
    if args.expect_reject:
        if res.finished or res.disconnect_reason is None:
            print(f"FAIL: expected disconnect, got {res}", file=sys.stderr)
            return 1
        if args.expect_contains and args.expect_contains.lower() not in res.disconnect_reason.lower():
            print(f"FAIL: disconnect reason {res.disconnect_reason!r} missing {args.expect_contains!r}", file=sys.stderr)
            return 1
        print(f"PASS: rejected as expected ({res.disconnect_reason})")
        return 0

    if not res.finished:
        print(f"FAIL: expected FinishConfiguration, got {res}", file=sys.stderr)
        return 1
    if args.mode == "fabric" and not res.seen_fabric_ping:
        print(f"FAIL: fabric client never saw 0x00FA_B71C ping probe: {res}", file=sys.stderr)
        return 1
    if args.mode == "fabric" and not res.sent_sync_complete and not args.allow_empty_sync:
        print(f"FAIL: fabric client never sent sync complete: {res}", file=sys.stderr)
        return 1
    for reg in args.expect_registry:
        if reg not in res.registries:
            print(f"FAIL: expected registry {reg!r} missing from {sorted(res.registries)}", file=sys.stderr)
            return 1
    print(
        f"PASS: mode={args.mode} finished={res.finished} ping={res.seen_fabric_ping} "
        f"versions={res.common_versions} channels={res.server_channels} "
        f"registries={sorted(res.registries)} splits={res.split_chunks_received} sync_complete={res.sent_sync_complete}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
