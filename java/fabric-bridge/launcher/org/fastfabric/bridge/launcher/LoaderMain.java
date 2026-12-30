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
import java.util.LinkedHashMap;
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
 * <p>Saves the real stdout file descriptor for line-delimited JSON IPC, redirects
 * {@link System#out}, {@link System#err}, Fabric Loader logs, and JUL into JSON {@code log}
 * events, boots Fabric via {@link Knot} on demand, and delegates host calls to the
 * Knot-owned {@code bridge.jar}.
 */
public final class LoaderMain {
    private static final int PROTOCOL_VERSION = 1;
    private static final String HOST_CLASS_NAME = "org.fastfabric.bridge.host.FabricHost";

    private final long startNanos = System.nanoTime();
    private final ProtocolOut out;
    private final Consumer<String> eventSink;

    private boolean booted;
    private ClassLoader knotLoader;
    private Class<?> hostClass;
    private Method callTestHookMethod;
    private Method shutdownMethod;

    private LoaderMain(ProtocolOut out) {
        this.out = out;
        this.eventSink = out::writeRawJsonLine;
    }

    public static void main(String[] args) {
        PrintStream realErr = System.err;
        ProtocolOut out = new ProtocolOut(FileDescriptor.out, realErr);

        System.setOut(out.redirectStream("INFO", "stdout", "stdout"));
        System.setErr(out.redirectStream("ERROR", "stderr", "stderr"));
        installFabricLogHandler(out);
        installJulHandler(out);

        LoaderMain main = new LoaderMain(out);
        try {
            main.run();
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

        if (booted && shutdownMethod != null) {
            try {
                shutdownMethod.invoke(null, "eof");
            } catch (Throwable t) {
                emitFatal(t);
            }
        }
        out.close();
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

            if (!"server".equalsIgnoreCase(side)) {
                out.sendError(id, "boot_failed", "Unsupported side for M0 bridge: " + side, null);
                return;
            }
            if (!HorizonGameProvider.OFFICIAL_NAMESPACE.equals(mappingNs)) {
                out.sendError(
                        id,
                        "protocol_mismatch",
                        "Expected runtime_mapping_namespace='official', got '" + mappingNs + "'",
                        null);
                return;
            }

            Path bridgeJar = !bridgeJarStr.isBlank()
                    ? Path.of(bridgeJarStr).toAbsolutePath().normalize()
                    : HorizonGameProvider.resolveBridgeJar();
            if (bridgeJar == null || !Files.isRegularFile(bridgeJar)) {
                out.sendError(id, "boot_failed", "bridge.jar not found: " + bridgeJar, null);
                return;
            }
            assertNotOnAppClassPath(bridgeJar, "bridge.jar");
            for (Path knotLib : HorizonGameProvider.resolveKnotLibs()) {
                assertNotOnAppClassPath(knotLib, "knotLib");
            }

            if (modsDirStr.isBlank()) {
                out.sendError(id, "boot_failed", "Missing required parameter 'mods_dir'", null);
                return;
            }
            Path modsDir = Path.of(modsDirStr).toAbsolutePath().normalize();
            if (!Files.isDirectory(modsDir)) {
                out.sendError(id, "boot_failed", "mods_dir is not a directory: " + modsDir, null);
                return;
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

            Method bootMethod = loadedHost.getMethod("boot", Consumer.class);
            Method hookMethod = loadedHost.getMethod("callTestHook", String.class);
            Method stopMethod = loadedHost.getMethod("shutdown", String.class);

            String resultJson = (String) bootMethod.invoke(null, eventSink);

            this.knotLoader = loader;
            this.hostClass = loadedHost;
            this.callTestHookMethod = hookMethod;
            this.shutdownMethod = stopMethod;
            this.booted = true;

            out.sendOk(id, resultJson);
        } catch (Throwable t) {
            Throwable root = unwrap(t);
            emitFatal(root);
            out.sendError(id, "boot_failed", messageOf(root), null);
        }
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
