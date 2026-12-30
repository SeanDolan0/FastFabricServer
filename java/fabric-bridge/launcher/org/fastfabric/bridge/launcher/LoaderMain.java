package org.fastfabric.bridge.launcher;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileDescriptor;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogManager;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import net.fabricmc.api.EnvType;
import net.fabricmc.loader.impl.FabricLoaderImpl;
import net.fabricmc.loader.impl.launch.knot.Knot;
import net.fabricmc.loader.impl.util.log.Log;
import net.fabricmc.loader.impl.util.log.LogCategory;
import net.fabricmc.loader.impl.util.log.LogHandler;
import net.fabricmc.loader.impl.util.log.LogLevel;

/**
 * IPC sidecar entrypoint running on the JVM application classpath ({@code launcher.jar}).
 *
 * <p>Saves the real stdout file descriptor for line-delimited JSON IPC (default) or
 * 4-byte big-endian length-prefixed Protobuf IPC ({@code -Dhorizon.fabric.ipc=proto}),
 * redirects {@link System#out}, {@link System#err}, Fabric Loader logs, and JUL into IPC
 * log events, boots Fabric via {@link Knot} on demand, and delegates host calls to the
 * Knot-owned {@code bridge.jar}.
 */
public final class LoaderMain {
    private static final int PROTOCOL_VERSION = 1;
    private static final String PROP_IPC_MODE = "horizon.fabric.ipc";
    private static final String HOST_CLASS_NAME = "org.fastfabric.bridge.host.FabricHost";

    private final long startNanos = System.nanoTime();
    private final ProtocolOut out;
    private final Consumer<String> eventSink;
    private final Consumer<Object[]> protoEventSink;

    private boolean booted;
    private ClassLoader knotLoader;
    private Class<?> hostClass;
    private Method bootMethod;
    private Method bootStructuredMethod;
    private Method callTestHookMethod;
    private Method callTestHookRawMethod;
    private Method queryRegistryMethod;
    private Method shutdownMethod;

    private LoaderMain(ProtocolOut out) {
        this.out = out;
        this.eventSink = out::writeRawJsonLine;
        this.protoEventSink = this::dispatchProtoHostEvent;
    }

    public static void main(String[] args) {
        PrintStream realErr = System.err;
        String ipcMode = System.getProperty(PROP_IPC_MODE, "json").trim();
        boolean protoMode;
        if ("json".equalsIgnoreCase(ipcMode) || ipcMode.isEmpty()) {
            protoMode = false;
        } else if ("proto".equalsIgnoreCase(ipcMode)) {
            protoMode = true;
        } else {
            realErr.println("[fabric-bridge] Invalid " + PROP_IPC_MODE + " value: " + ipcMode
                    + " (expected 'json' or 'proto')");
            System.exit(2);
            return;
        }

        ProtocolOut out = new ProtocolOut(FileDescriptor.out, realErr, protoMode);

        System.setOut(out.redirectStream("INFO", "stdout", "stdout"));
        System.setErr(out.redirectStream("ERROR", "stderr", "stderr"));
        installFabricLogHandler(out);
        installJulHandler(out);

        LoaderMain main = new LoaderMain(out);
        try {
            if (protoMode) {
                main.runProto();
            } else {
                main.run();
            }
        } catch (Throwable t) {
            main.emitFatal(t);
            out.close();
            System.exit(1);
        }
    }

    private void run() throws IOException {
        Map<String, Object> readyParams = new LinkedHashMap<>();
        readyParams.put("protocol", PROTOCOL_VERSION);
        readyParams.put("java_version", System.getProperty("java.version", "unknown"));
        readyParams.put("loader_version", FabricLoaderImpl.VERSION);
        out.sendEvent("ready", readyParams);

        BufferedReader reader = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        String line;
        while ((line = reader.readLine()) != null) {
            String trimmed = line.trim();
            if (trimmed.isEmpty()) {
                continue;
            }
            handleLine(trimmed);
        }

        shutdownOnEof();
        out.close();
    }

    private void runProto() throws IOException {
        out.sendProtoEvent(new ProtoIpc.ReadyEvent(
                PROTOCOL_VERSION,
                System.getProperty("java.version", "unknown"),
                FabricLoaderImpl.VERSION));

        while (true) {
            ProtoIpc.Envelope env = ProtoIpc.readFrame(System.in);
            if (env == null) {
                break;
            }
            handleProtoEnvelope(env);
        }

        shutdownOnEof();
        out.close();
    }

    private void shutdownOnEof() {
        if (booted && shutdownMethod != null) {
            try {
                shutdownMethod.invoke(null, "eof");
            } catch (Throwable t) {
                emitFatal(unwrap(t));
            }
        }
    }

    private void dispatchProtoHostEvent(Object[] ev) {
        if (ev == null || ev.length == 0 || !(ev[0] instanceof String kind)) {
            return;
        }
        if ("mod_loaded".equals(kind) && ev.length >= 4) {
            out.sendProtoEvent(new ProtoIpc.ModLoadedEvent(
                    (String) ev[1],
                    (String) ev[2],
                    ((Integer) ev[3]).intValue()));
        } else if ("entrypoint".equals(kind) && ev.length >= 4) {
            out.sendProtoEvent(new ProtoIpc.EntrypointEvent(
                    (String) ev[1],
                    (String) ev[2],
                    (String) ev[3]));
        }
    }

    private void handleProtoEnvelope(ProtoIpc.Envelope env) {
        long id = env.id();
        if (!(env.body() instanceof ProtoIpc.Request req) || req.payload() == null) {
            out.sendProtoError(id, "invalid_request", "Expected Request envelope with payload", "");
            return;
        }

        ProtoIpc.Request.Payload payload = req.payload();
        if (payload instanceof ProtoIpc.BootRequest b) {
            handleProtoBoot(id, b);
        } else if (payload instanceof ProtoIpc.PingRequest p) {
            handleProtoPing(id, p);
        } else if (payload instanceof ProtoIpc.CallTestHookRequest h) {
            handleProtoCallTestHook(id, h);
        } else if (payload instanceof ProtoIpc.ShutdownRequest s) {
            handleProtoShutdown(id, s);
        } else if (payload instanceof ProtoIpc.RegistryQueryRequest q) {
            handleProtoRegistryQuery(id, q);
        } else {
            out.sendProtoError(
                    id,
                    "unknown_method",
                    "Unsupported request: " + payload.getClass().getSimpleName(),
                    "");
        }
    }

    private void handleProtoBoot(long id, ProtoIpc.BootRequest req) {
        if (booted) {
            out.sendProtoError(id, "boot_failed", "Fabric host is already booted", "");
            return;
        }
        try {
            String mcVersion = req.mcVersion().isBlank()
                    ? HorizonGameProvider.DEFAULT_MC_VERSION
                    : req.mcVersion();
            long javaVersion = req.javaVersion() > 0
                    ? req.javaVersion()
                    : Runtime.version().feature();
            String side = req.side().isBlank() ? "server" : req.side();
            String mappingNs = req.runtimeMappingNamespace().isBlank()
                    ? HorizonGameProvider.OFFICIAL_NAMESPACE
                    : req.runtimeMappingNamespace();
            String modsDirStr = req.modsDir().isBlank()
                    ? System.getProperty("fabric.modsFolder", "")
                    : req.modsDir();
            String gameDirStr = req.gameDir().isBlank()
                    ? System.getProperty(HorizonGameProvider.PROP_GAME_DIR, ".")
                    : req.gameDir();

            String err = bootKnot(mcVersion, javaVersion, side, mappingNs, modsDirStr, gameDirStr, req.bridgeJar());
            if (err != null) {
                int sep = err.indexOf(':');
                out.sendProtoError(id, err.substring(0, sep), err.substring(sep + 1), "");
                return;
            }

            Object[] result = (Object[]) bootStructuredMethod.invoke(null, protoEventSink);
            String loaderVersion = (String) result[0];
            String resolvedMcVersion = (String) result[1];
            Object[] rawMods = (Object[]) result[2];
            String[] rawStages = (String[]) result[3];

            List<ProtoIpc.LoadedMod> mods = new ArrayList<>(rawMods.length);
            for (Object item : rawMods) {
                Object[] mod = (Object[]) item;
                mods.add(new ProtoIpc.LoadedMod(
                        (String) mod[0],
                        (String) mod[1],
                        ((Integer) mod[2]).intValue()));
            }
            List<String> entrypoints = Arrays.asList(rawStages);

            this.booted = true;
            out.sendProtoOk(id, new ProtoIpc.BootResponse(
                    loaderVersion, resolvedMcVersion, mods, entrypoints));
        } catch (Throwable t) {
            Throwable root = unwrap(t);
            emitFatal(root);
            out.sendProtoError(id, "boot_failed", messageOf(root), "");
        }
    }

    private void handleProtoPing(long id, ProtoIpc.PingRequest req) {
        long uptimeMs = (System.nanoTime() - startNanos) / 1_000_000L;
        out.sendProtoOk(id, new ProtoIpc.PingResponse(req.seq(), uptimeMs));
    }

    private void handleProtoCallTestHook(long id, ProtoIpc.CallTestHookRequest req) {
        if (!booted || callTestHookRawMethod == null || hostClass == null) {
            out.sendProtoError(id, "boot_failed", "Fabric host is not booted", "");
            return;
        }
        try {
            String[] res = (String[]) callTestHookRawMethod.invoke(null, req.input());
            out.sendProtoOk(id, new ProtoIpc.CallTestHookResponse(
                    res[0], Boolean.parseBoolean(res[1])));
        } catch (Throwable t) {
            Throwable root = unwrap(t);
            out.sendProtoError(id, "hook_failed", messageOf(root), "");
        }
    }

    private void handleProtoRegistryQuery(long id, ProtoIpc.RegistryQueryRequest req) {
        if (!booted || queryRegistryMethod == null || hostClass == null) {
            out.sendProtoError(id, "boot_failed", "Fabric host is not booted", "");
            return;
        }
        try {
            Object[] res = (Object[]) queryRegistryMethod.invoke(
                    null,
                    req.registryKey(),
                    req.entryId(),
                    Integer.valueOf(req.rawId()),
                    Boolean.valueOf(req.listAll()));
            String canonicalKey = (String) res[0];
            int attributes = ((Integer) res[1]).intValue();
            Object[] rawEntries = (Object[]) res[2];
            List<ProtoIpc.RegistryEntry> entries = new ArrayList<>(rawEntries.length);
            for (Object item : rawEntries) {
                Object[] entry = (Object[]) item;
                entries.add(new ProtoIpc.RegistryEntry(
                        ((Integer) entry[0]).intValue(),
                        (String) entry[1]));
            }
            out.sendProtoOk(id, new ProtoIpc.RegistryQueryResponse(
                    canonicalKey, attributes, entries));
        } catch (Throwable t) {
            Throwable root = unwrap(t);
            String code = (root instanceof IllegalArgumentException)
                    ? "unknown_registry"
                    : "registry_query_failed";
            out.sendProtoError(id, code, messageOf(root), "");
        }
    }

    private void handleProtoShutdown(long id, ProtoIpc.ShutdownRequest req) {
        String reason = req.reason().isBlank() ? "stop" : req.reason();
        if (booted && shutdownMethod != null) {
            try {
                shutdownMethod.invoke(null, reason);
            } catch (Throwable t) {
                emitFatal(unwrap(t));
            }
        }
        out.sendProtoOk(id, new ProtoIpc.ShutdownResponse(true));
        out.close();
        System.exit(0);
    }

    private void handleLine(String line) {
        Map<String, Object> req;
        try {
            req = JsonCodec.parseObject(line);
        } catch (RuntimeException e) {
            out.sendError(0L, "invalid_request", "Malformed JSON request: " + e.getMessage(), null);
            return;
        }

        long id = extractLong(req, "id", 0L);
        Object methodObj = req.get("method");
        if (!(methodObj instanceof String method) || method.isEmpty()) {
            out.sendError(id, "invalid_request", "Missing or invalid 'method' field", null);
            return;
        }

        Map<String, Object> params = extractObject(req, "params");
        switch (method) {
            case "boot" -> handleBoot(id, params);
            case "ping" -> handlePing(id, params);
            case "call_test_hook" -> handleCallTestHook(id, params);
            case "shutdown" -> handleShutdown(id, params);
            default -> out.sendError(id, "unknown_method", "Unknown method: " + method, null);
        }
    }

    private void handleBoot(long id, Map<String, Object> params) {
        if (booted) {
            out.sendError(id, "boot_failed", "Fabric host is already booted", null);
            return;
        }
        try {
            String mcVersion = extractString(params, "mc_version", HorizonGameProvider.DEFAULT_MC_VERSION);
            long javaVersion = extractLong(params, "java_version", Runtime.version().feature());
            String side = extractString(params, "side", "server");
            String mappingNs = extractString(
                    params, "runtime_mapping_namespace", HorizonGameProvider.OFFICIAL_NAMESPACE);
            String modsDirStr = extractString(params, "mods_dir", System.getProperty("fabric.modsFolder", ""));
            String gameDirStr = extractString(params, "game_dir", System.getProperty(HorizonGameProvider.PROP_GAME_DIR, "."));
            String bridgeJarStr = extractString(params, "bridge_jar", "");

            String err = bootKnot(mcVersion, javaVersion, side, mappingNs, modsDirStr, gameDirStr, bridgeJarStr);
            if (err != null) {
                int sep = err.indexOf(':');
                out.sendError(id, err.substring(0, sep), err.substring(sep + 1), null);
                return;
            }

            String resultJson = (String) bootMethod.invoke(null, eventSink);
            this.booted = true;
            out.sendOk(id, resultJson);
        } catch (Throwable t) {
            Throwable root = unwrap(t);
            emitFatal(root);
            out.sendError(id, "boot_failed", messageOf(root), null);
        }
    }

    /**
     * Validates boot parameters, initializes {@link Knot}, loads {@code FabricHost} inside
     * {@code KnotClassLoader}, and resolves reflective host methods.
     *
     * @return {@code null} on success, or {@code "<code>:<message>"} on validation failure.
     */
    private String bootKnot(
            String mcVersion,
            long javaVersion,
            String side,
            String mappingNs,
            String modsDirStr,
            String gameDirStr,
            String bridgeJarStr) throws Exception {
        if (!"server".equalsIgnoreCase(side)) {
            return "boot_failed:Unsupported side for M0 bridge: " + side;
        }
        if (!HorizonGameProvider.OFFICIAL_NAMESPACE.equals(mappingNs)) {
            return "protocol_mismatch:Expected runtime_mapping_namespace='official', got '" + mappingNs + "'";
        }

        Path bridgeJar = !bridgeJarStr.isBlank()
                ? Path.of(bridgeJarStr).toAbsolutePath().normalize()
                : HorizonGameProvider.resolveBridgeJar();
        if (bridgeJar == null || !Files.isRegularFile(bridgeJar)) {
            return "boot_failed:bridge.jar not found: " + bridgeJar;
        }
        assertNotOnAppClassPath(bridgeJar, "bridge.jar");
        for (Path knotLib : HorizonGameProvider.resolveKnotLibs()) {
            assertNotOnAppClassPath(knotLib, "knotLib");
        }

        if (modsDirStr.isBlank()) {
            return "boot_failed:Missing required parameter 'mods_dir'";
        }
        Path modsDir = Path.of(modsDirStr).toAbsolutePath().normalize();
        if (!Files.isDirectory(modsDir)) {
            return "boot_failed:mods_dir is not a directory: " + modsDir;
        }

        Path gameDir = Path.of(gameDirStr).toAbsolutePath().normalize();
        Files.createDirectories(gameDir);

        System.setProperty("fabric.skipMcProvider", "true");
        System.setProperty("fabric.runtimeMappingNamespace", mappingNs);
        System.setProperty("fabric.defaultModDistributionNamespace", mappingNs);
        System.setProperty("fabric.modsFolder", modsDir.toString());
        System.setProperty(HorizonGameProvider.PROP_BRIDGE_JAR, bridgeJar.toString());
        System.setProperty(HorizonGameProvider.PROP_MC_VERSION, mcVersion);
        System.setProperty("horizon.java.version", Long.toString(javaVersion));
        System.setProperty(HorizonGameProvider.PROP_GAME_DIR, gameDir.toString());

        Knot knot = new Knot(EnvType.SERVER);
        ClassLoader loader = knot.init(new String[0]);

        Class<?> loadedHost = loader.loadClass(HOST_CLASS_NAME);
        if (loadedHost.getClassLoader() != loader) {
            throw new IllegalStateException(
                    "FabricHost was loaded by " + loadedHost.getClassLoader() + " instead of KnotClassLoader");
        }

        this.knotLoader = loader;
        this.hostClass = loadedHost;
        this.bootMethod = loadedHost.getMethod("boot", Consumer.class);
        this.bootStructuredMethod = loadedHost.getMethod("bootStructured", Consumer.class);
        this.callTestHookMethod = loadedHost.getMethod("callTestHook", String.class);
        this.callTestHookRawMethod = loadedHost.getMethod("callTestHookRaw", String.class);
        this.queryRegistryMethod = loadedHost.getMethod(
                "queryRegistry", String.class, String.class, int.class, boolean.class);
        this.shutdownMethod = loadedHost.getMethod("shutdown", String.class);
        return null;
    }

    private void handlePing(long id, Map<String, Object> params) {
        long seq = extractLong(params, "seq", 0L);
        long uptimeMs = (System.nanoTime() - startNanos) / 1_000_000L;
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("seq", seq);
        result.put("uptime_ms", uptimeMs);
        out.sendOk(id, result);
    }

    private void handleCallTestHook(long id, Map<String, Object> params) {
        if (!booted || callTestHookMethod == null || hostClass == null) {
            out.sendError(id, "boot_failed", "Fabric host is not booted", null);
            return;
        }
        try {
            String input = extractString(params, "input", "");
            String resultJson = (String) callTestHookMethod.invoke(null, input);
            out.sendOk(id, resultJson);
        } catch (Throwable t) {
            Throwable root = unwrap(t);
            out.sendError(id, "hook_failed", messageOf(root), null);
        }
    }

    private void handleShutdown(long id, Map<String, Object> params) {
        String reason = extractString(params, "reason", "stop");
        if (booted && shutdownMethod != null) {
            try {
                shutdownMethod.invoke(null, reason);
            } catch (Throwable t) {
                emitFatal(unwrap(t));
            }
        }
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("clean", true);
        out.sendOk(id, result);
        out.close();
        System.exit(0);
    }

    private void emitFatal(Throwable t) {
        StringWriter sw = new StringWriter();
        t.printStackTrace(new PrintWriter(sw));
        if (out.isProtoMode()) {
            out.sendProtoEvent(new ProtoIpc.FatalEvent(messageOf(t), sw.toString()));
            return;
        }
        Map<String, Object> params = new LinkedHashMap<>();
        params.put("message", messageOf(t));
        params.put("stack", sw.toString());
        out.sendEvent("fatal", params);
    }

    private static void assertNotOnAppClassPath(Path jarPath, String label) throws IOException {
        Path jarReal = jarPath.toRealPath();
        String cp = System.getProperty("java.class.path", "");
        for (String entry : cp.split(java.util.regex.Pattern.quote(File.pathSeparator))) {
            if (entry.isBlank() || "*".equals(entry)) {
                continue;
            }
            Path cpPath = Path.of(entry);
            if (!Files.exists(cpPath)) {
                continue;
            }
            if (cpPath.toRealPath().equals(jarReal)) {
                throw new IllegalStateException(
                        label + " MUST NOT be on the application classpath (-cp): " + jarReal);
            }
        }
    }

    private static void installFabricLogHandler(ProtocolOut out) {
        Log.init(new LogHandler() {
            @Override
            public void log(
                    long time,
                    LogLevel level,
                    LogCategory category,
                    String msg,
                    Throwable exc,
                    boolean fromReplay,
                    boolean wasSuppressed) {
                String full = msg == null ? "" : msg;
                if (exc != null) {
                    StringWriter sw = new StringWriter();
                    exc.printStackTrace(new PrintWriter(sw));
                    full = full.isEmpty() ? sw.toString() : full + "\n" + sw;
                }
                String mappedLevel = switch (level) {
                    case ERROR -> "ERROR";
                    case WARN -> "WARN";
                    case INFO -> "INFO";
                    case DEBUG, TRACE -> "DEBUG";
                };
                out.log(mappedLevel, category == null ? "fabric" : category.toString(), full, "jul");
            }

            @Override
            public boolean shouldLog(LogLevel level, LogCategory category) {
                return level != LogLevel.TRACE;
            }

            @Override
            public void close() {}
        });
    }

    private static void installJulHandler(ProtocolOut out) {
        LogManager.getLogManager().reset();
        Logger root = Logger.getLogger("");
        root.setLevel(Level.INFO);
        root.addHandler(new Handler() {
            @Override
            public void publish(LogRecord record) {
                if (record == null || !isLoggable(record)) {
                    return;
                }
                String level;
                int value = record.getLevel().intValue();
                if (value >= Level.SEVERE.intValue()) {
                    level = "ERROR";
                } else if (value >= Level.WARNING.intValue()) {
                    level = "WARN";
                } else if (value >= Level.INFO.intValue()) {
                    level = "INFO";
                } else {
                    level = "DEBUG";
                }
                String msg = record.getMessage() == null ? "" : record.getMessage();
                if (record.getThrown() != null) {
                    StringWriter sw = new StringWriter();
                    record.getThrown().printStackTrace(new PrintWriter(sw));
                    msg = msg.isEmpty() ? sw.toString() : msg + "\n" + sw;
                }
                String loggerName = record.getLoggerName() == null ? "jul" : record.getLoggerName();
                out.log(level, loggerName, msg, "jul");
            }

            @Override
            public void flush() {}

            @Override
            public void close() {}
        });
    }

    private static Throwable unwrap(Throwable t) {
        while (t instanceof InvocationTargetException ite && ite.getCause() != null) {
            t = ite.getCause();
        }
        return t;
    }

    private static String messageOf(Throwable t) {
        String msg = t.getMessage();
        return (msg == null || msg.isBlank()) ? t.getClass().getName() : msg;
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> extractObject(Map<String, Object> parent, String key) {
        Object val = parent.get(key);
        if (val instanceof Map<?, ?> map) {
            return (Map<String, Object>) map;
        }
        return Map.of();
    }

    private static String extractString(Map<String, Object> parent, String key, String fallback) {
        Object val = parent.get(key);
        return val instanceof String s ? s : fallback;
    }

    private static long extractLong(Map<String, Object> parent, String key, long fallback) {
        Object val = parent.get(key);
        if (val instanceof Number n) {
            return n.longValue();
        }
        return fallback;
    }
}
