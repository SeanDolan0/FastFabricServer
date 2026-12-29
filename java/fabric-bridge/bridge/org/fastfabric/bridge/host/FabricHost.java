package org.fastfabric.bridge.host;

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

/**
 * Host facade loaded inside {@code KnotClassLoader} from {@code bridge.jar}.
 *
 * <p>Has zero compile-time coupling to {@code launcher.jar}: communicates exclusively via
 * JDK {@link String} and {@link Consumer} types so cross-classloader invocation is safe.
 */
public final class FabricHost {
    private FabricHost() {}

    public static String boot(Consumer<String> eventSink) {
        FabricLoader loader = FabricLoader.getInstance();

        List<ModContainer> mods = new ArrayList<>(loader.getAllMods());
        mods.sort(Comparator.comparing(c -> c.getMetadata().getId()));

        StringBuilder modsJson = new StringBuilder();
        modsJson.append('[');
        for (int i = 0; i < mods.size(); i++) {
            ModContainer mod = mods.get(i);
            ModMetadata meta = mod.getMetadata();
            String id = meta.getId();
            String version = meta.getVersion().getFriendlyString();
            int nestedCount = mod.getContainedMods().size();

            String modObj = "{\"id\":" + HostJson.quote(id)
                    + ",\"version\":" + HostJson.quote(version)
                    + ",\"nested_count\":" + nestedCount + '}';
            if (i > 0) {
                modsJson.append(',');
            }
            modsJson.append(modObj);

            emitEvent(eventSink, "mod_loaded", modObj);
        }
        modsJson.append(']');

        List<String> invokedStages = new ArrayList<>();

        // preLaunch already ran inside Knot.init(); report every container that participated.
        List<EntrypointContainer<PreLaunchEntrypoint>> preLaunchContainers =
                loader.getEntrypointContainers("preLaunch", PreLaunchEntrypoint.class);
        if (!preLaunchContainers.isEmpty()) {
            invokedStages.add("preLaunch");
            for (EntrypointContainer<PreLaunchEntrypoint> c : preLaunchContainers) {
                emitEntrypoint(eventSink, "preLaunch", c);
            }
        }

        List<EntrypointContainer<ModInitializer>> mainContainers =
                loader.getEntrypointContainers("main", ModInitializer.class);
        if (!mainContainers.isEmpty()) {
            invokedStages.add("main");
            for (EntrypointContainer<ModInitializer> c : mainContainers) {
                emitEntrypoint(eventSink, "main", c);
                c.getEntrypoint().onInitialize();
            }
        }

        List<EntrypointContainer<DedicatedServerModInitializer>> serverContainers =
                loader.getEntrypointContainers("server", DedicatedServerModInitializer.class);
        if (!serverContainers.isEmpty()) {
            invokedStages.add("server");
            for (EntrypointContainer<DedicatedServerModInitializer> c : serverContainers) {
                emitEntrypoint(eventSink, "server", c);
                c.getEntrypoint().onInitializeServer();
            }
        }

        String loaderVersion = loader.getModContainer("fabricloader")
                .map(c -> c.getMetadata().getVersion().getFriendlyString())
                .orElse("unknown");
        String mcVersion = loader.getRawGameVersion();

        StringBuilder stagesJson = new StringBuilder();
        stagesJson.append('[');
        for (int i = 0; i < invokedStages.size(); i++) {
            if (i > 0) {
                stagesJson.append(',');
            }
            stagesJson.append(HostJson.quote(invokedStages.get(i)));
        }
        stagesJson.append(']');

        return "{\"loader_version\":" + HostJson.quote(loaderVersion)
                + ",\"mc_version\":" + HostJson.quote(mcVersion)
                + ",\"mods\":" + modsJson
                + ",\"entrypoints_invoked\":" + stagesJson + '}';
    }

    public static String callTestHook(String input) {
        String safeInput = input == null ? "" : input;
        String baseline = BridgeTestTarget.BASE_PREFIX + safeInput;
        String output = BridgeTestTarget.echo(safeInput);
        boolean mutated = !baseline.equals(output);
        return "{\"output\":" + HostJson.quote(output) + ",\"mutated\":" + mutated + '}';
    }

    public static void shutdown(String reason) {
        // M0 has no background registries or resources owned inside Knot yet.
    }

    private static void emitEntrypoint(
            Consumer<String> eventSink, String stage, EntrypointContainer<?> container) {
        String modId = container.getProvider().getMetadata().getId();
        String def = container.getDefinition();
        if (def == null || def.isEmpty()) {
            def = container.getEntrypoint().getClass().getName();
        }
        String params = "{\"stage\":" + HostJson.quote(stage)
                + ",\"mod_id\":" + HostJson.quote(modId)
                + ",\"class\":" + HostJson.quote(def) + '}';
        emitEvent(eventSink, "entrypoint", params);
    }

    private static void emitEvent(Consumer<String> eventSink, String event, String paramsJson) {
        if (eventSink != null) {
            eventSink.accept("{\"event\":" + HostJson.quote(event) + ",\"params\":" + paramsJson + '}');
        }
    }
}
