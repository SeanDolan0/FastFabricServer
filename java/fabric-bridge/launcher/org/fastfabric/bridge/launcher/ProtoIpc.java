// SPDX-License-Identifier: LGPL-3.0-or-later
package org.fastfabric.bridge.launcher;

import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Zero-dependency proto3 wire codec for {@code proto/fabric_bridge.proto}
 * ({@code fastfabric.bridge.v1}) with 4-byte big-endian length-prefixed framing.
 */
public final class ProtoIpc {
    public static final int MAX_FRAME_BYTES = 16 * 1024 * 1024;

    private static final int WIRE_VARINT = 0;
    private static final int WIRE_FIXED64 = 1;
    private static final int WIRE_LEN = 2;
    private static final int WIRE_FIXED32 = 5;

    private ProtoIpc() {}

    // --- Framing ---

    public static void writeFrame(OutputStream out, Envelope env) throws IOException {
        writeFrameBytes(out, encodeEnvelope(env));
    }

    public static void writeFrameBytes(OutputStream out, byte[] payload) throws IOException {
        if (payload.length > MAX_FRAME_BYTES) {
            throw new IllegalArgumentException(
                    "IPC frame too large: " + payload.length + " > " + MAX_FRAME_BYTES);
        }
        int len = payload.length;
        out.write((len >>> 24) & 0xFF);
        out.write((len >>> 16) & 0xFF);
        out.write((len >>> 8) & 0xFF);
        out.write(len & 0xFF);
        out.write(payload);
        out.flush();
    }

    /** Returns {@code null} on clean EOF before the length prefix. */
    public static Envelope readFrame(InputStream in) throws IOException {
        byte[] payload = readFrameBytes(in);
        return payload == null ? null : decodeEnvelope(payload);
    }

    /** Returns {@code null} on clean EOF before the length prefix. */
    public static byte[] readFrameBytes(InputStream in) throws IOException {
        int b0 = in.read();
        if (b0 < 0) {
            return null;
        }
        int b1 = readByteOrEof(in);
        int b2 = readByteOrEof(in);
        int b3 = readByteOrEof(in);
        long len = ((long) b0 << 24) | ((long) b1 << 16) | ((long) b2 << 8) | b3;
        if (len > MAX_FRAME_BYTES) {
            throw new IOException("IPC frame exceeds MAX_FRAME_BYTES: " + len + " > " + MAX_FRAME_BYTES);
        }
        byte[] buf = new byte[(int) len];
        int off = 0;
        while (off < buf.length) {
            int n = in.read(buf, off, buf.length - off);
            if (n < 0) {
                throw new EOFException("Truncated IPC frame: read " + off + " of " + buf.length + " bytes");
            }
            off += n;
        }
        return buf;
    }

    private static int readByteOrEof(InputStream in) throws IOException {
        int b = in.read();
        if (b < 0) {
            throw new EOFException("Truncated IPC frame length prefix");
        }
        return b;
    }

    // --- Schema types ---

    public record Envelope(long id, Body body) {
        public sealed interface Body permits Request, Response, Event {}
    }

    public record ErrorInfo(String code, String message, String detailJson) {}

    public record Request(Payload payload) implements Envelope.Body {
        public sealed interface Payload
                permits BootRequest,
                        PingRequest,
                        CallTestHookRequest,
                        ShutdownRequest,
                        CommandExecuteRequest,
                        RegistryQueryRequest,
                        PayloadFrame {}
    }

    public record Response(boolean ok, ErrorInfo error, Payload payload) implements Envelope.Body {
        public sealed interface Payload
                permits BootResponse,
                        PingResponse,
                        CallTestHookResponse,
                        ShutdownResponse,
                        CommandExecuteResponse,
                        RegistryQueryResponse,
                        PayloadFrame {}
    }

    public record Event(Payload payload) implements Envelope.Body {
        public sealed interface Payload
                permits ReadyEvent,
                        LogEvent,
                        ModLoadedEvent,
                        EntrypointEvent,
                        FatalEvent,
                        PlayerEvent,
                        PayloadFrame {}
    }

    public record ReadyEvent(int protocol, String javaVersion, String loaderVersion)
            implements Event.Payload {}

    public record BootRequest(
            String mcVersion,
            int javaVersion,
            String modsDir,
            String bridgeJar,
            String gameDir,
            String side,
            String runtimeMappingNamespace)
            implements Request.Payload {}

    public record LoadedMod(String id, String version, int nestedCount) {}

    public record BootResponse(
            String loaderVersion,
            String mcVersion,
            List<LoadedMod> mods,
            List<String> entrypointsInvoked)
            implements Response.Payload {}

    public record PingRequest(long seq) implements Request.Payload {}

    public record PingResponse(long seq, long uptimeMs) implements Response.Payload {}

    public record CallTestHookRequest(String input) implements Request.Payload {}

    public record CallTestHookResponse(String output, boolean mutated) implements Response.Payload {}

    public record ShutdownRequest(String reason, long timeoutMs) implements Request.Payload {}

    public record ShutdownResponse(boolean clean) implements Response.Payload {}

    public record LogEvent(String level, String logger, String message, String stream)
            implements Event.Payload {}

    public record ModLoadedEvent(String id, String version, int nestedCount)
            implements Event.Payload {}

    public record EntrypointEvent(String stage, String modId, String className)
            implements Event.Payload {}

    public record FatalEvent(String message, String stack) implements Event.Payload {}

    public record CommandExecuteRequest(
            String command, String senderUuid, String senderName, int permissionLevel)
            implements Request.Payload {}

    public record CommandExecuteResponse(boolean handled, int resultCode, List<String> feedback)
            implements Response.Payload {}

    public enum PlayerEventKind {
        UNSPECIFIED(0),
        JOIN(1),
        LEAVE(2),
        RESPAWN(3),
        DIMENSION_CHANGE(4);

        final int number;

        PlayerEventKind(int number) {
            this.number = number;
        }

        static PlayerEventKind fromNumber(int number) {
            return switch (number) {
                case 1 -> JOIN;
                case 2 -> LEAVE;
                case 3 -> RESPAWN;
                case 4 -> DIMENSION_CHANGE;
                default -> UNSPECIFIED;
            };
        }
    }

    public record PlayerEvent(PlayerEventKind kind, String uuid, String name, String dimension)
            implements Event.Payload {}

    public record RegistryQueryRequest(
            String registryKey, String entryId, int rawId, boolean listAll)
            implements Request.Payload {}

    public record RegistryEntry(int rawId, String id) {}

    public record RegistryQueryResponse(
            String registryKey, int attributes, List<RegistryEntry> entries)
            implements Response.Payload {}

    public record PayloadFrame(
            String channel, String phase, String connectionId, byte[] data, boolean serverbound)
            implements Request.Payload, Response.Payload, Event.Payload {
        public PayloadFrame {
            data = data == null ? new byte[0] : data.clone();
        }

        @Override
        public byte[] data() {
            return data.clone();
        }

        @Override
        public boolean equals(Object obj) {
            return obj instanceof PayloadFrame other
                    && serverbound == other.serverbound
                    && java.util.Objects.equals(channel, other.channel)
                    && java.util.Objects.equals(phase, other.phase)
                    && java.util.Objects.equals(connectionId, other.connectionId)
                    && Arrays.equals(data, other.data);
        }

        @Override
        public int hashCode() {
            int h = java.util.Objects.hash(channel, phase, connectionId, serverbound);
            return 31 * h + Arrays.hashCode(data);
        }
    }

    // --- Encoding ---

    public static byte[] encodeEnvelope(Envelope env) {
        Writer w = new Writer();
        w.writeUInt64(1, env.id());
        if (env.body() instanceof Request req) {
            w.writeMessage(2, encodeRequest(req));
        } else if (env.body() instanceof Response resp) {
            w.writeMessage(3, encodeResponse(resp));
        } else if (env.body() instanceof Event ev) {
            w.writeMessage(4, encodeEvent(ev));
        }
        return w.toByteArray();
    }

    private static byte[] encodeError(ErrorInfo err) {
        Writer w = new Writer();
        w.writeString(1, err.code());
        w.writeString(2, err.message());
        w.writeString(3, err.detailJson());
        return w.toByteArray();
    }

    private static byte[] encodeRequest(Request req) {
        Writer w = new Writer();
        Request.Payload p = req.payload();
        if (p instanceof BootRequest b) {
            Writer m = new Writer();
            m.writeString(1, b.mcVersion());
            m.writeUInt32(2, b.javaVersion());
            m.writeString(3, b.modsDir());
            m.writeString(4, b.bridgeJar());
            m.writeString(5, b.gameDir());
            m.writeString(6, b.side());
            m.writeString(7, b.runtimeMappingNamespace());
            w.writeMessage(1, m.toByteArray());
        } else if (p instanceof PingRequest ping) {
            Writer m = new Writer();
            m.writeUInt64(1, ping.seq());
            w.writeMessage(2, m.toByteArray());
        } else if (p instanceof CallTestHookRequest hook) {
            Writer m = new Writer();
            m.writeString(1, hook.input());
            w.writeMessage(3, m.toByteArray());
        } else if (p instanceof ShutdownRequest stop) {
            Writer m = new Writer();
            m.writeString(1, stop.reason());
            m.writeUInt64(2, stop.timeoutMs());
            w.writeMessage(4, m.toByteArray());
        } else if (p instanceof CommandExecuteRequest cmd) {
            Writer m = new Writer();
            m.writeString(1, cmd.command());
            m.writeString(2, cmd.senderUuid());
            m.writeString(3, cmd.senderName());
            m.writeUInt32(4, cmd.permissionLevel());
            w.writeMessage(5, m.toByteArray());
        } else if (p instanceof RegistryQueryRequest q) {
            Writer m = new Writer();
            m.writeString(1, q.registryKey());
            m.writeString(2, q.entryId());
            m.writeInt32(3, q.rawId());
            m.writeBool(4, q.listAll());
            w.writeMessage(6, m.toByteArray());
        } else if (p instanceof PayloadFrame f) {
            w.writeMessage(7, encodePayloadFrame(f));
        }
        return w.toByteArray();
    }

    private static byte[] encodeResponse(Response resp) {
        Writer w = new Writer();
        w.writeBool(1, resp.ok());
        if (resp.error() != null) {
            w.writeMessage(2, encodeError(resp.error()));
        }
        Response.Payload p = resp.payload();
        if (p instanceof BootResponse b) {
            Writer m = new Writer();
            m.writeString(1, b.loaderVersion());
            m.writeString(2, b.mcVersion());
            for (LoadedMod mod : b.mods()) {
                Writer mm = new Writer();
                mm.writeString(1, mod.id());
                mm.writeString(2, mod.version());
                mm.writeUInt32(3, mod.nestedCount());
                m.writeMessageAlways(3, mm.toByteArray());
            }
            for (String stage : b.entrypointsInvoked()) {
                m.writeStringAlways(4, stage);
            }
            w.writeMessage(3, m.toByteArray());
        } else if (p instanceof PingResponse ping) {
            Writer m = new Writer();
            m.writeUInt64(1, ping.seq());
            m.writeUInt64(2, ping.uptimeMs());
            w.writeMessage(4, m.toByteArray());
        } else if (p instanceof CallTestHookResponse hook) {
            Writer m = new Writer();
            m.writeString(1, hook.output());
            m.writeBool(2, hook.mutated());
            w.writeMessage(5, m.toByteArray());
        } else if (p instanceof ShutdownResponse stop) {
            Writer m = new Writer();
            m.writeBool(1, stop.clean());
            w.writeMessage(6, m.toByteArray());
        } else if (p instanceof CommandExecuteResponse cmd) {
            Writer m = new Writer();
            m.writeBool(1, cmd.handled());
            m.writeInt32(2, cmd.resultCode());
            for (String line : cmd.feedback()) {
                m.writeStringAlways(3, line);
            }
            w.writeMessage(7, m.toByteArray());
        } else if (p instanceof RegistryQueryResponse q) {
            Writer m = new Writer();
            m.writeString(1, q.registryKey());
            m.writeUInt32(2, q.attributes());
            for (RegistryEntry e : q.entries()) {
                Writer em = new Writer();
                em.writeInt32(1, e.rawId());
                em.writeString(2, e.id());
                m.writeMessageAlways(3, em.toByteArray());
            }
            w.writeMessage(8, m.toByteArray());
        } else if (p instanceof PayloadFrame f) {
            w.writeMessage(9, encodePayloadFrame(f));
        }
        return w.toByteArray();
    }

    private static byte[] encodeEvent(Event ev) {
        Writer w = new Writer();
        Event.Payload p = ev.payload();
        if (p instanceof ReadyEvent r) {
            Writer m = new Writer();
            m.writeUInt32(1, r.protocol());
            m.writeString(2, r.javaVersion());
            m.writeString(3, r.loaderVersion());
            w.writeMessage(1, m.toByteArray());
        } else if (p instanceof LogEvent l) {
            Writer m = new Writer();
            m.writeString(1, l.level());
            m.writeString(2, l.logger());
            m.writeString(3, l.message());
            m.writeString(4, l.stream());
            w.writeMessage(2, m.toByteArray());
        } else if (p instanceof ModLoadedEvent mod) {
            Writer m = new Writer();
            m.writeString(1, mod.id());
            m.writeString(2, mod.version());
            m.writeUInt32(3, mod.nestedCount());
            w.writeMessage(3, m.toByteArray());
        } else if (p instanceof EntrypointEvent ep) {
            Writer m = new Writer();
            m.writeString(1, ep.stage());
            m.writeString(2, ep.modId());
            m.writeString(3, ep.className());
            w.writeMessage(4, m.toByteArray());
        } else if (p instanceof FatalEvent f) {
            Writer m = new Writer();
            m.writeString(1, f.message());
            m.writeString(2, f.stack());
            w.writeMessage(5, m.toByteArray());
        } else if (p instanceof PlayerEvent pe) {
            Writer m = new Writer();
            m.writeUInt32(1, pe.kind().number);
            m.writeString(2, pe.uuid());
            m.writeString(3, pe.name());
            m.writeString(4, pe.dimension());
            w.writeMessage(6, m.toByteArray());
        } else if (p instanceof PayloadFrame f) {
            w.writeMessage(7, encodePayloadFrame(f));
        }
        return w.toByteArray();
    }

    private static byte[] encodePayloadFrame(PayloadFrame f) {
        Writer m = new Writer();
        m.writeString(1, f.channel());
        m.writeString(2, f.phase());
        m.writeString(3, f.connectionId());
        m.writeBytes(4, f.data());
        m.writeBool(5, f.serverbound());
        return m.toByteArray();
    }

    // --- Decoding ---

    public static Envelope decodeEnvelope(byte[] data) {
        Reader r = new Reader(data);
        long id = 0;
        Envelope.Body body = null;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            int field = tag >>> 3;
            int wire = tag & 7;
            switch (field) {
                case 1 -> id = r.readVarint();
                case 2 -> body = decodeRequest(r.readBytes());
                case 3 -> body = decodeResponse(r.readBytes());
                case 4 -> body = decodeEvent(r.readBytes());
                default -> r.skip(wire);
            }
        }
        return new Envelope(id, body);
    }

    private static ErrorInfo decodeError(byte[] data) {
        Reader r = new Reader(data);
        String code = "";
        String message = "";
        String detail = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            int field = tag >>> 3;
            int wire = tag & 7;
            switch (field) {
                case 1 -> code = r.readString();
                case 2 -> message = r.readString();
                case 3 -> detail = r.readString();
                default -> r.skip(wire);
            }
        }
        return new ErrorInfo(code, message, detail);
    }

    private static Request decodeRequest(byte[] data) {
        Reader r = new Reader(data);
        Request.Payload payload = null;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            int field = tag >>> 3;
            int wire = tag & 7;
            switch (field) {
                case 1 -> payload = decodeBootRequest(r.readBytes());
                case 2 -> payload = decodePingRequest(r.readBytes());
                case 3 -> payload = decodeCallTestHookRequest(r.readBytes());
                case 4 -> payload = decodeShutdownRequest(r.readBytes());
                case 5 -> payload = decodeCommandExecuteRequest(r.readBytes());
                case 6 -> payload = decodeRegistryQueryRequest(r.readBytes());
                case 7 -> payload = decodePayloadFrame(r.readBytes());
                default -> r.skip(wire);
            }
        }
        return new Request(payload);
    }

    private static Response decodeResponse(byte[] data) {
        Reader r = new Reader(data);
        boolean ok = false;
        ErrorInfo error = null;
        Response.Payload payload = null;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            int field = tag >>> 3;
            int wire = tag & 7;
            switch (field) {
                case 1 -> ok = r.readVarint() != 0;
                case 2 -> error = decodeError(r.readBytes());
                case 3 -> payload = decodeBootResponse(r.readBytes());
                case 4 -> payload = decodePingResponse(r.readBytes());
                case 5 -> payload = decodeCallTestHookResponse(r.readBytes());
                case 6 -> payload = decodeShutdownResponse(r.readBytes());
                case 7 -> payload = decodeCommandExecuteResponse(r.readBytes());
                case 8 -> payload = decodeRegistryQueryResponse(r.readBytes());
                case 9 -> payload = decodePayloadFrame(r.readBytes());
                default -> r.skip(wire);
            }
        }
        return new Response(ok, error, payload);
    }

    private static Event decodeEvent(byte[] data) {
        Reader r = new Reader(data);
        Event.Payload payload = null;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            int field = tag >>> 3;
            int wire = tag & 7;
            switch (field) {
                case 1 -> payload = decodeReadyEvent(r.readBytes());
                case 2 -> payload = decodeLogEvent(r.readBytes());
                case 3 -> payload = decodeModLoadedEvent(r.readBytes());
                case 4 -> payload = decodeEntrypointEvent(r.readBytes());
                case 5 -> payload = decodeFatalEvent(r.readBytes());
                case 6 -> payload = decodePlayerEvent(r.readBytes());
                case 7 -> payload = decodePayloadFrame(r.readBytes());
                default -> r.skip(wire);
            }
        }
        return new Event(payload);
    }

    private static BootRequest decodeBootRequest(byte[] data) {
        Reader r = new Reader(data);
        String mc = "", mods = "", bridge = "", game = "", side = "", ns = "";
        int java = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> mc = r.readString();
                case 2 -> java = (int) r.readVarint();
                case 3 -> mods = r.readString();
                case 4 -> bridge = r.readString();
                case 5 -> game = r.readString();
                case 6 -> side = r.readString();
                case 7 -> ns = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new BootRequest(mc, java, mods, bridge, game, side, ns);
    }

    private static BootResponse decodeBootResponse(byte[] data) {
        Reader r = new Reader(data);
        String loader = "", mc = "";
        List<LoadedMod> mods = new ArrayList<>();
        List<String> eps = new ArrayList<>();
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> loader = r.readString();
                case 2 -> mc = r.readString();
                case 3 -> mods.add(decodeLoadedMod(r.readBytes()));
                case 4 -> eps.add(r.readString());
                default -> r.skip(tag & 7);
            }
        }
        return new BootResponse(loader, mc, mods, eps);
    }

    private static LoadedMod decodeLoadedMod(byte[] data) {
        Reader r = new Reader(data);
        String id = "", version = "";
        int nested = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> id = r.readString();
                case 2 -> version = r.readString();
                case 3 -> nested = (int) r.readVarint();
                default -> r.skip(tag & 7);
            }
        }
        return new LoadedMod(id, version, nested);
    }

    private static PingRequest decodePingRequest(byte[] data) {
        Reader r = new Reader(data);
        long seq = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            if ((tag >>> 3) == 1) {
                seq = r.readVarint();
            } else {
                r.skip(tag & 7);
            }
        }
        return new PingRequest(seq);
    }

    private static PingResponse decodePingResponse(byte[] data) {
        Reader r = new Reader(data);
        long seq = 0, uptime = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> seq = r.readVarint();
                case 2 -> uptime = r.readVarint();
                default -> r.skip(tag & 7);
            }
        }
        return new PingResponse(seq, uptime);
    }

    private static CallTestHookRequest decodeCallTestHookRequest(byte[] data) {
        Reader r = new Reader(data);
        String input = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            if ((tag >>> 3) == 1) {
                input = r.readString();
            } else {
                r.skip(tag & 7);
            }
        }
        return new CallTestHookRequest(input);
    }

    private static CallTestHookResponse decodeCallTestHookResponse(byte[] data) {
        Reader r = new Reader(data);
        String output = "";
        boolean mutated = false;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> output = r.readString();
                case 2 -> mutated = r.readVarint() != 0;
                default -> r.skip(tag & 7);
            }
        }
        return new CallTestHookResponse(output, mutated);
    }

    private static ShutdownRequest decodeShutdownRequest(byte[] data) {
        Reader r = new Reader(data);
        String reason = "";
        long timeout = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> reason = r.readString();
                case 2 -> timeout = r.readVarint();
                default -> r.skip(tag & 7);
            }
        }
        return new ShutdownRequest(reason, timeout);
    }

    private static ShutdownResponse decodeShutdownResponse(byte[] data) {
        Reader r = new Reader(data);
        boolean clean = false;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            if ((tag >>> 3) == 1) {
                clean = r.readVarint() != 0;
            } else {
                r.skip(tag & 7);
            }
        }
        return new ShutdownResponse(clean);
    }

    private static ReadyEvent decodeReadyEvent(byte[] data) {
        Reader r = new Reader(data);
        int protocol = 0;
        String java = "", loader = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> protocol = (int) r.readVarint();
                case 2 -> java = r.readString();
                case 3 -> loader = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new ReadyEvent(protocol, java, loader);
    }

    private static LogEvent decodeLogEvent(byte[] data) {
        Reader r = new Reader(data);
        String level = "", logger = "", message = "", stream = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> level = r.readString();
                case 2 -> logger = r.readString();
                case 3 -> message = r.readString();
                case 4 -> stream = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new LogEvent(level, logger, message, stream);
    }

    private static ModLoadedEvent decodeModLoadedEvent(byte[] data) {
        Reader r = new Reader(data);
        String id = "", version = "";
        int nested = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> id = r.readString();
                case 2 -> version = r.readString();
                case 3 -> nested = (int) r.readVarint();
                default -> r.skip(tag & 7);
            }
        }
        return new ModLoadedEvent(id, version, nested);
    }

    private static EntrypointEvent decodeEntrypointEvent(byte[] data) {
        Reader r = new Reader(data);
        String stage = "", modId = "", className = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> stage = r.readString();
                case 2 -> modId = r.readString();
                case 3 -> className = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new EntrypointEvent(stage, modId, className);
    }

    private static FatalEvent decodeFatalEvent(byte[] data) {
        Reader r = new Reader(data);
        String message = "", stack = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> message = r.readString();
                case 2 -> stack = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new FatalEvent(message, stack);
    }

    private static CommandExecuteRequest decodeCommandExecuteRequest(byte[] data) {
        Reader r = new Reader(data);
        String command = "", uuid = "", name = "";
        int perm = 0;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> command = r.readString();
                case 2 -> uuid = r.readString();
                case 3 -> name = r.readString();
                case 4 -> perm = (int) r.readVarint();
                default -> r.skip(tag & 7);
            }
        }
        return new CommandExecuteRequest(command, uuid, name, perm);
    }

    private static CommandExecuteResponse decodeCommandExecuteResponse(byte[] data) {
        Reader r = new Reader(data);
        boolean handled = false;
        int resultCode = 0;
        List<String> feedback = new ArrayList<>();
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> handled = r.readVarint() != 0;
                case 2 -> resultCode = (int) r.readVarint();
                case 3 -> feedback.add(r.readString());
                default -> r.skip(tag & 7);
            }
        }
        return new CommandExecuteResponse(handled, resultCode, feedback);
    }

    private static PlayerEvent decodePlayerEvent(byte[] data) {
        Reader r = new Reader(data);
        PlayerEventKind kind = PlayerEventKind.UNSPECIFIED;
        String uuid = "", name = "", dim = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> kind = PlayerEventKind.fromNumber((int) r.readVarint());
                case 2 -> uuid = r.readString();
                case 3 -> name = r.readString();
                case 4 -> dim = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new PlayerEvent(kind, uuid, name, dim);
    }

    private static RegistryQueryRequest decodeRegistryQueryRequest(byte[] data) {
        Reader r = new Reader(data);
        String regKey = "", entryId = "";
        int rawId = 0;
        boolean listAll = false;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> regKey = r.readString();
                case 2 -> entryId = r.readString();
                case 3 -> rawId = (int) r.readVarint();
                case 4 -> listAll = r.readVarint() != 0;
                default -> r.skip(tag & 7);
            }
        }
        return new RegistryQueryRequest(regKey, entryId, rawId, listAll);
    }

    private static RegistryQueryResponse decodeRegistryQueryResponse(byte[] data) {
        Reader r = new Reader(data);
        String regKey = "";
        int attrs = 0;
        List<RegistryEntry> entries = new ArrayList<>();
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> regKey = r.readString();
                case 2 -> attrs = (int) r.readVarint();
                case 3 -> entries.add(decodeRegistryEntry(r.readBytes()));
                default -> r.skip(tag & 7);
            }
        }
        return new RegistryQueryResponse(regKey, attrs, entries);
    }

    private static RegistryEntry decodeRegistryEntry(byte[] data) {
        Reader r = new Reader(data);
        int rawId = 0;
        String id = "";
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> rawId = (int) r.readVarint();
                case 2 -> id = r.readString();
                default -> r.skip(tag & 7);
            }
        }
        return new RegistryEntry(rawId, id);
    }

    private static PayloadFrame decodePayloadFrame(byte[] data) {
        Reader r = new Reader(data);
        String channel = "", phase = "", conn = "";
        byte[] bytes = new byte[0];
        boolean serverbound = false;
        while (r.hasMore()) {
            int tag = (int) r.readVarint();
            switch (tag >>> 3) {
                case 1 -> channel = r.readString();
                case 2 -> phase = r.readString();
                case 3 -> conn = r.readString();
                case 4 -> bytes = r.readBytes();
                case 5 -> serverbound = r.readVarint() != 0;
                default -> r.skip(tag & 7);
            }
        }
        return new PayloadFrame(channel, phase, conn, bytes, serverbound);
    }

    // --- Low-level proto3 primitives ---

    private static final class Writer {
        private final ByteArrayOutputStream out = new ByteArrayOutputStream(64);

        void writeTag(int field, int wireType) {
            writeVarint(((long) field << 3) | wireType);
        }

        void writeVarint(long value) {
            long v = value;
            while ((v & ~0x7FL) != 0) {
                out.write((int) ((v & 0x7FL) | 0x80L));
                v >>>= 7;
            }
            out.write((int) v);
        }

        void writeUInt64(int field, long value) {
            if (value != 0) {
                writeTag(field, WIRE_VARINT);
                writeVarint(value);
            }
        }

        void writeUInt32(int field, int value) {
            if (value != 0) {
                writeTag(field, WIRE_VARINT);
                writeVarint(Integer.toUnsignedLong(value));
            }
        }

        void writeInt32(int field, int value) {
            if (value != 0) {
                writeTag(field, WIRE_VARINT);
                // Proto3 encodes negative int32 as sign-extended 10-byte varint.
                writeVarint(value);
            }
        }

        void writeBool(int field, boolean value) {
            if (value) {
                writeTag(field, WIRE_VARINT);
                out.write(1);
            }
        }

        void writeString(int field, String value) {
            if (value != null && !value.isEmpty()) {
                writeStringAlways(field, value);
            }
        }

        void writeStringAlways(int field, String value) {
            byte[] bytes = (value == null ? "" : value).getBytes(StandardCharsets.UTF_8);
            writeTag(field, WIRE_LEN);
            writeVarint(bytes.length);
            out.writeBytes(bytes);
        }

        void writeBytes(int field, byte[] bytes) {
            if (bytes != null && bytes.length > 0) {
                writeTag(field, WIRE_LEN);
                writeVarint(bytes.length);
                out.writeBytes(bytes);
            }
        }

        void writeMessage(int field, byte[] encoded) {
            writeMessageAlways(field, encoded);
        }

        void writeMessageAlways(int field, byte[] encoded) {
            writeTag(field, WIRE_LEN);
            writeVarint(encoded.length);
            out.writeBytes(encoded);
        }

        byte[] toByteArray() {
            return out.toByteArray();
        }
    }

    private static final class Reader {
        private final byte[] buf;
        private int pos;

        Reader(byte[] buf) {
            this.buf = buf;
        }

        boolean hasMore() {
            return pos < buf.length;
        }

        long readVarint() {
            long result = 0;
            int shift = 0;
            while (shift < 64) {
                if (pos >= buf.length) {
                    throw new IllegalArgumentException("Truncated varint");
                }
                long b = buf[pos++] & 0xFFL;
                result |= (b & 0x7FL) << shift;
                if ((b & 0x80L) == 0) {
                    return result;
                }
                shift += 7;
            }
            throw new IllegalArgumentException("Varint overflow");
        }

        byte[] readBytes() {
            long lenLong = readVarint();
            if (lenLong < 0 || lenLong > (buf.length - pos)) {
                throw new IllegalArgumentException("Length-delimited field out of bounds: " + lenLong);
            }
            int len = (int) lenLong;
            byte[] slice = Arrays.copyOfRange(buf, pos, pos + len);
            pos += len;
            return slice;
        }

        String readString() {
            return new String(readBytes(), StandardCharsets.UTF_8);
        }

        void skip(int wireType) {
            switch (wireType) {
                case WIRE_VARINT -> readVarint();
                case WIRE_FIXED64 -> advance(8);
                case WIRE_LEN -> readBytes();
                case WIRE_FIXED32 -> advance(4);
                default -> throw new IllegalArgumentException("Unsupported wire type: " + wireType);
            }
        }

        private void advance(int count) {
            if (count > (buf.length - pos)) {
                throw new IllegalArgumentException("Fixed-width field truncated");
            }
            pos += count;
        }
    }
}
