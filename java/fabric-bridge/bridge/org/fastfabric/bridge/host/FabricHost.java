package org.fastfabric.bridge.host;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.function.Consumer;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;
import net.fabricmc.loader.api.entrypoint.EntrypointContainer;
import net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint;
import net.fabricmc.loader.api.metadata.ModMetadata;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;

/**
 * Host facade loaded inside {@code KnotClassLoader} from {@code bridge.jar}.
 *
 * <p>Has zero compile-time coupling to {@code launcher.jar}: communicates exclusively via
 * JDK types ({@link String}, {@link Object}{@code []}, {@link Consumer}) so cross-classloader
 * invocation is safe.
 */
public final class FabricHost {
    private static final String REGISTRY_ATTR_HOLDER_CLASS =
            "net.fabricmc.fabric.api.event.registry.RegistryAttributeHolder";
    private static final String REGISTRY_ATTR_ENUM_CLASS =
            "net.fabricmc.fabric.api.event.registry.RegistryAttribute";

    private FabricHost() {}

    public static String boot(Consumer<String> eventSink) {
        Consumer<Object[]> structuredSink = eventSink == null ? null : ev -> {
            String kind = (String) ev[0];
            if ("mod_loaded".equals(kind)) {
                String modObj = "{\"id\":" + HostJson.quote((String) ev[1])
                        + ",\"version\":" + HostJson.quote((String) ev[2])
                        + ",\"nested_count\":" + ev[3] + '}';
                emitEvent(eventSink, "mod_loaded", modObj);
            } else if ("entrypoint".equals(kind)) {
                String params = "{\"stage\":" + HostJson.quote((String) ev[1])
                        + ",\"mod_id\":" + HostJson.quote((String) ev[2])
                        + ",\"class\":" + HostJson.quote((String) ev[3]) + '}';
                emitEvent(eventSink, "entrypoint", params);
            }
        };

        Object[] result = bootStructured(structuredSink);
        String loaderVersion = (String) result[0];
        String mcVersion = (String) result[1];
        Object[] mods = (Object[]) result[2];
        String[] stages = (String[]) result[3];

        StringBuilder modsJson = new StringBuilder();
        modsJson.append('[');
        for (int i = 0; i < mods.length; i++) {
            Object[] mod = (Object[]) mods[i];
            if (i > 0) {
                modsJson.append(',');
            }
            modsJson.append("{\"id\":").append(HostJson.quote((String) mod[0]))
                    .append(",\"version\":").append(HostJson.quote((String) mod[1]))
                    .append(",\"nested_count\":").append(mod[2]).append('}');
        }
        modsJson.append(']');

        StringBuilder stagesJson = new StringBuilder();
        stagesJson.append('[');
        for (int i = 0; i < stages.length; i++) {
            if (i > 0) {
                stagesJson.append(',');
            }
            stagesJson.append(HostJson.quote(stages[i]));
        }
        stagesJson.append(']');

        return "{\"loader_version\":" + HostJson.quote(loaderVersion)
                + ",\"mc_version\":" + HostJson.quote(mcVersion)
                + ",\"mods\":" + modsJson
                + ",\"entrypoints_invoked\":" + stagesJson + '}';
    }

    /**
     * Structured boot entrypoint using JDK-only types for binary Protobuf IPC.
     *
     * <p>Emits {@code Object[]} events:
     * <ul>
     *   <li>{@code ["mod_loaded", id, version, Integer nestedCount]}</li>
     *   <li>{@code ["entrypoint", stage, modId, className]}</li>
     * </ul>
     *
     * @return {@code [loaderVersion, mcVersion, Object[][] mods, String[] entrypointsInvoked]}
     */
    public static Object[] bootStructured(Consumer<Object[]> eventSink) {
        FabricLoader loader = FabricLoader.getInstance();

        List<ModContainer> mods = new ArrayList<>(loader.getAllMods());
        mods.sort(Comparator.comparing(c -> c.getMetadata().getId()));

        Object[] modRecords = new Object[mods.size()];
        for (int i = 0; i < mods.size(); i++) {
            ModContainer mod = mods.get(i);
            ModMetadata meta = mod.getMetadata();
            String id = meta.getId();
            String version = meta.getVersion().getFriendlyString();
            int nestedCount = mod.getContainedMods().size();

            modRecords[i] = new Object[] { id, version, Integer.valueOf(nestedCount) };
            if (eventSink != null) {
                eventSink.accept(new Object[] { "mod_loaded", id, version, Integer.valueOf(nestedCount) });
            }
        }

        List<String> invokedStages = new ArrayList<>();

        // preLaunch already ran inside Knot.init(); report every container that participated.
        List<EntrypointContainer<PreLaunchEntrypoint>> preLaunchContainers =
                loader.getEntrypointContainers("preLaunch", PreLaunchEntrypoint.class);
        if (!preLaunchContainers.isEmpty()) {
            invokedStages.add("preLaunch");
            for (EntrypointContainer<PreLaunchEntrypoint> c : preLaunchContainers) {
                emitEntrypointStructured(eventSink, "preLaunch", c);
            }
        }

        List<EntrypointContainer<ModInitializer>> mainContainers =
                loader.getEntrypointContainers("main", ModInitializer.class);
        if (!mainContainers.isEmpty()) {
            invokedStages.add("main");
            for (EntrypointContainer<ModInitializer> c : mainContainers) {
                emitEntrypointStructured(eventSink, "main", c);
                c.getEntrypoint().onInitialize();
            }
        }

        List<EntrypointContainer<DedicatedServerModInitializer>> serverContainers =
                loader.getEntrypointContainers("server", DedicatedServerModInitializer.class);
        if (!serverContainers.isEmpty()) {
            invokedStages.add("server");
            for (EntrypointContainer<DedicatedServerModInitializer> c : serverContainers) {
                emitEntrypointStructured(eventSink, "server", c);
                c.getEntrypoint().onInitializeServer();
            }
        }

        String loaderVersion = loader.getModContainer("fabricloader")
                .map(c -> c.getMetadata().getVersion().getFriendlyString())
                .orElse("unknown");
        String mcVersion = loader.getRawGameVersion();

        return new Object[] {
            loaderVersion,
            mcVersion,
            modRecords,
            invokedStages.toArray(new String[0])
        };
    }

    public static String callTestHook(String input) {
        String[] raw = callTestHookRaw(input);
        return "{\"output\":" + HostJson.quote(raw[0]) + ",\"mutated\":" + raw[1] + '}';
    }

    /**
     * @return {@code [output, Boolean.toString(mutated)]}
     */
    public static String[] callTestHookRaw(String input) {
        String safeInput = input == null ? "" : input;
        String baseline = BridgeTestTarget.BASE_PREFIX + safeInput;
        String output = BridgeTestTarget.echo(safeInput);
        boolean mutated = !baseline.equals(output);
        return new String[] { output, Boolean.toString(mutated) };
    }

    /**
     * Queries a live {@link BuiltInRegistries} registry using JDK-only return types.
     *
     * <p>Attribute bitmask matches {@code RegistryAttributes} in Rust:
     * bit 0 = {@code OPTIONAL}, bit 1 = {@code SYNCED}, bit 2 = {@code MODDED},
     * bit 3 = {@code SAVE_DATA_VALIDATED}. Returns {@code 0} gracefully when
     * {@code fabric-registry-sync-v0} is not loaded.
     *
     * @return {@code [canonicalKey, Integer attributes, Object[] entries]} where each entry is
     *     {@code [Integer rawId, String id]}
     */
    public static Object[] queryRegistry(String registryKey, String entryId, int rawId, boolean listAll) {
        if (registryKey == null || registryKey.isBlank()) {
            throw new IllegalArgumentException("Missing registry_key");
        }
        Identifier requestedKey = Identifier.tryParse(registryKey.trim());
        if (requestedKey == null) {
            throw new IllegalArgumentException("Invalid registry_key: " + registryKey);
        }

        Registry<?> registry = findBuiltInRegistry(requestedKey);
        if (registry == null) {
            throw new IllegalArgumentException("Unknown registry: " + requestedKey);
        }

        String canonicalKey = registry.key().identifier().toString();
        int attributes = readRegistryAttributes(registry);
        List<Object[]> entries = new ArrayList<>();

        if (listAll) {
            collectAllEntries(registry, entries);
        } else if (entryId != null && !entryId.isEmpty()) {
            collectById(registry, entryId, entries);
        } else if (rawId >= 0) {
            collectByRawId(registry, rawId, entries);
        }

        return new Object[] {
            canonicalKey,
            Integer.valueOf(attributes),
            entries.toArray(new Object[0])
        };
    }

    public static void shutdown(String reason) {
        // Registries and mods live in KnotClassLoader and are torn down with the sidecar process.
    }

    private static Registry<?> findBuiltInRegistry(Identifier targetKey) {
        for (Field field : BuiltInRegistries.class.getFields()) {
            if (!Modifier.isStatic(field.getModifiers())) {
                continue;
            }
            if (!Registry.class.isAssignableFrom(field.getType())) {
                continue;
            }
            try {
                Object val = field.get(null);
                if (val instanceof Registry<?> reg && targetKey.equals(reg.key().identifier())) {
                    return reg;
                }
            } catch (IllegalAccessException ignored) {
                // Public static fields only.
            }
        }
        return null;
    }

    private static <T> void collectAllEntries(Registry<T> registry, List<Object[]> out) {
        for (T value : registry) {
            int id = registry.getId(value);
            Identifier key = registry.getKey(value);
            if (id >= 0 && key != null) {
                out.add(new Object[] { Integer.valueOf(id), key.toString() });
            }
        }
        out.sort(Comparator.comparingInt(a -> (Integer) a[0]));
    }

    private static <T> void collectById(Registry<T> registry, String entryId, List<Object[]> out) {
        Identifier parsed = Identifier.tryParse(entryId);
        if (parsed == null || !registry.containsKey(parsed)) {
            return;
        }
        T value = registry.getValue(parsed);
        if (value == null) {
            return;
        }
        int id = registry.getId(value);
        if (id >= 0) {
            out.add(new Object[] { Integer.valueOf(id), parsed.toString() });
        }
    }

    private static <T> void collectByRawId(Registry<T> registry, int rawId, List<Object[]> out) {
        T value = registry.byId(rawId);
        if (value == null) {
            return;
        }
        Identifier key = registry.getKey(value);
        if (key != null) {
            out.add(new Object[] { Integer.valueOf(rawId), key.toString() });
        }
    }

    private static int readRegistryAttributes(Registry<?> registry) {
        ClassLoader cl = FabricHost.class.getClassLoader();
        try {
            Class<?> holderClass = Class.forName(REGISTRY_ATTR_HOLDER_CLASS, false, cl);
            Class<?> attrEnumClass = Class.forName(REGISTRY_ATTR_ENUM_CLASS, false, cl);
            Method getMethod = holderClass.getMethod("get", Registry.class);
            Method hasAttrMethod = holderClass.getMethod("hasAttribute", attrEnumClass);
            Object holder = getMethod.invoke(null, registry);
            if (holder == null) {
                return 0;
            }
            int bits = 0;
            Object[] constants = attrEnumClass.getEnumConstants();
            if (constants == null) {
                return 0;
            }
            for (Object constant : constants) {
                String name = ((Enum<?>) constant).name();
                int flag = switch (name) {
                    case "OPTIONAL" -> 1 << 0;
                    case "SYNCED" -> 1 << 1;
                    case "MODDED" -> 1 << 2;
                    case "SAVE_DATA_VALIDATED" -> 1 << 3;
                    default -> 0;
                };
                if (flag != 0 && Boolean.TRUE.equals(hasAttrMethod.invoke(holder, constant))) {
                    bits |= flag;
                }
            }
            return bits;
        } catch (ClassNotFoundException e) {
            // fabric-registry-sync-v0 is optional at runtime.
            return 0;
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException("Failed to read Fabric RegistryAttributeHolder", e);
        }
    }

    private static void emitEntrypointStructured(
            Consumer<Object[]> eventSink, String stage, EntrypointContainer<?> container) {
        if (eventSink == null) {
            return;
        }
        String modId = container.getProvider().getMetadata().getId();
        String def = container.getDefinition();
        if (def == null || def.isEmpty()) {
            def = container.getEntrypoint().getClass().getName();
        }
        eventSink.accept(new Object[] { "entrypoint", stage, modId, def });
    }

    private static void emitEvent(Consumer<String> eventSink, String event, String paramsJson) {
        if (eventSink != null) {
            eventSink.accept("{\"event\":" + HostJson.quote(event) + ",\"params\":" + paramsJson + '}');
        }
    }
}
