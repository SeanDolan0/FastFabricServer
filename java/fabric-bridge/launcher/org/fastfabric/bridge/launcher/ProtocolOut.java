package org.fastfabric.bridge.launcher;

import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Thread-safe IPC writer bound directly to the process's original stdout file descriptor so
 * redirected mod output cannot corrupt IPC frames. Supports both line-delimited UTF-8 JSON
 * (default) and 4-byte big-endian length-prefixed Protobuf ({@code -Dhorizon.fabric.ipc=proto}).
 */
final class ProtocolOut implements Closeable {
    private final Object lock = new Object();
    private final BufferedOutputStream rawOut;
    private final PrintStream fallbackErr;
    private final boolean protoMode;
    private boolean closed;

    ProtocolOut(FileDescriptor stdoutFd, PrintStream fallbackErr) {
        this(stdoutFd, fallbackErr, false);
    }

    ProtocolOut(FileDescriptor stdoutFd, PrintStream fallbackErr, boolean protoMode) {
        this.rawOut = new BufferedOutputStream(new FileOutputStream(stdoutFd));
        this.fallbackErr = fallbackErr;
        this.protoMode = protoMode;
    }

    boolean isProtoMode() {
        return protoMode;
    }

    void writeRawJsonLine(String jsonLine) {
        synchronized (lock) {
            if (closed) {
                return;
            }
            try {
                rawOut.write(jsonLine.getBytes(StandardCharsets.UTF_8));
                rawOut.write('\n');
                rawOut.flush();
            } catch (IOException e) {
                fallbackErr.println("[fabric-bridge] failed to write IPC frame: " + e.getMessage());
            }
        }
    }

    void writeEnvelope(ProtoIpc.Envelope envelope) {
        synchronized (lock) {
            if (closed) {
                return;
            }
            try {
                ProtoIpc.writeFrame(rawOut, envelope);
            } catch (IOException e) {
                fallbackErr.println("[fabric-bridge] failed to write proto IPC frame: " + e.getMessage());
            }
        }
    }

    void sendProtoEvent(ProtoIpc.Event.Payload payload) {
        writeEnvelope(new ProtoIpc.Envelope(0L, new ProtoIpc.Event(payload)));
    }

    void sendProtoOk(long id, ProtoIpc.Response.Payload payload) {
        writeEnvelope(new ProtoIpc.Envelope(id, new ProtoIpc.Response(true, null, payload)));
    }

    void sendProtoError(long id, String code, String message, String detailJson) {
        ProtoIpc.ErrorInfo err = new ProtoIpc.ErrorInfo(
                code == null ? "" : code,
                message == null ? "" : message,
                detailJson == null ? "" : detailJson);
        writeEnvelope(new ProtoIpc.Envelope(id, new ProtoIpc.Response(false, err, null)));
    }

    void sendEvent(String event, Map<String, Object> params) {
        Map<String, Object> envelope = new LinkedHashMap<>();
        envelope.put("event", event);
        envelope.put("params", params);
        writeRawJsonLine(JsonCodec.stringify(envelope));
    }

    void sendOk(long id, String rawResultJson) {
        writeRawJsonLine("{\"id\":" + id + ",\"ok\":true,\"result\":" + rawResultJson + "}");
    }

    void sendOk(long id, Map<String, Object> result) {
        Map<String, Object> envelope = new LinkedHashMap<>();
        envelope.put("id", id);
        envelope.put("ok", true);
        envelope.put("result", result);
        writeRawJsonLine(JsonCodec.stringify(envelope));
    }

    void sendError(long id, String code, String message, Object detail) {
        Map<String, Object> err = new LinkedHashMap<>();
        err.put("code", code);
        err.put("message", message);
        err.put("detail", detail);

        Map<String, Object> envelope = new LinkedHashMap<>();
        envelope.put("id", id);
        envelope.put("ok", false);
        envelope.put("error", err);
        writeRawJsonLine(JsonCodec.stringify(envelope));
    }

    void log(String level, String logger, String message, String stream) {
        if (protoMode) {
            sendProtoEvent(new ProtoIpc.LogEvent(
                    level == null ? "" : level,
                    logger == null ? "" : logger,
                    message == null ? "" : message,
                    stream == null ? "" : stream));
            return;
        }
        Map<String, Object> params = new LinkedHashMap<>();
        params.put("level", level);
        params.put("logger", logger);
        params.put("message", message);
        params.put("stream", stream);
        sendEvent("log", params);
    }

    PrintStream redirectStream(String level, String logger, String streamName) {
        return new PrintStream(new LineRedirectOutputStream(level, logger, streamName), true, StandardCharsets.UTF_8);
    }

    @Override
    public void close() {
        synchronized (lock) {
            if (closed) {
                return;
            }
            closed = true;
            try {
                rawOut.flush();
            } catch (IOException ignored) {
                // Best effort on shutdown.
            }
        }
    }

    private final class LineRedirectOutputStream extends OutputStream {
        private final String level;
        private final String logger;
        private final String streamName;
        private final ByteArrayOutputStream buffer = new ByteArrayOutputStream(256);

        LineRedirectOutputStream(String level, String logger, String streamName) {
            this.level = level;
            this.logger = logger;
            this.streamName = streamName;
        }

        @Override
        public synchronized void write(int b) {
            if (b == '\n') {
                flushBuffer();
            } else if (b != '\r') {
                buffer.write(b);
            }
        }

        @Override
        public synchronized void write(byte[] b, int off, int len) {
            int start = off;
            int end = off + len;
            for (int i = off; i < end; i++) {
                byte ch = b[i];
                if (ch == '\n') {
                    buffer.write(b, start, i - start);
                    flushBuffer();
                    start = i + 1;
                } else if (ch == '\r') {
                    buffer.write(b, start, i - start);
                    start = i + 1;
                }
            }
            if (start < end) {
                buffer.write(b, start, end - start);
            }
        }

        @Override
        public synchronized void flush() {
            if (buffer.size() > 0) {
                flushBuffer();
            }
        }

        private void flushBuffer() {
            if (buffer.size() == 0) {
                return;
            }
            String line = buffer.toString(StandardCharsets.UTF_8);
            buffer.reset();
            log(level, logger, line, streamName);
        }
    }
}
