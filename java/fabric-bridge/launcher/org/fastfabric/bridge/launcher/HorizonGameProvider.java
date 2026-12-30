package org.fastfabric.bridge.launcher;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;
import net.fabricmc.loader.api.metadata.ModEnvironment;
import net.fabricmc.loader.impl.game.GameProvider;
import net.fabricmc.loader.impl.game.patch.GameTransformer;
import net.fabricmc.loader.impl.launch.FabricLauncher;
import net.fabricmc.loader.impl.metadata.BuiltinModMetadata;
import net.fabricmc.loader.impl.util.Arguments;

/**
 * Custom Fabric GameProvider for unobfuscated Minecraft 26.4.1 hosted by FastFabricServer.
 *
 * <p>No TinyRemapper, intermediary mappings, or bytecode game patches are used. The bridge
 * JAR MUST remain off the JVM application classpath so {@link #unlockClassPath(FabricLauncher)}
 * adds it directly into KnotClassLoader where Sponge Mixin transforms it.
 */
public final class HorizonGameProvider implements GameProvider {
    static final String PROP_BRIDGE_JAR = "horizon.fabric.bridgeJar";
    static final String PROP_BRIDGE_DIR = "horizon.fabric.bridgeDir";
    static final String PROP_KNOT_LIBS = "horizon.fabric.knotLibs";
    static final String PROP_MC_VERSION = "horizon.minecraft.version";
    static final String PROP_GAME_DIR = "horizon.game.dir";
    static final String DEFAULT_MC_VERSION = "26.4.1";
    static final String OFFICIAL_NAMESPACE = "official";
    static final String ENTRYPOINT_CLASS = "org.fastfabric.bridge.host.FabricHost";

    private final Arguments arguments = new Arguments();
    private final GameTransformer transformer = new GameTransformer();
    private Path bridgeJar;
    private Path gameDir = Path.of(".").toAbsolutePath().normalize();
    private String mcVersion = DEFAULT_MC_VERSION;

    @Override
    public String getGameId() {
        return "minecraft";
    }

    @Override
    public String getGameName() {
        return "Minecraft";
    }

    @Override
    public String getRawGameVersion() {
        return mcVersion;
    }

    @Override
    public String getNormalizedGameVersion() {
        return mcVersion;
    }

    @Override
    public Collection<BuiltinMod> getBuiltinMods() {
        BuiltinModMetadata.Builder builder = new BuiltinModMetadata.Builder(getGameId(), getNormalizedGameVersion())
                .setName(getGameName())
                .setDescription("FastFabricServer host runtime for Minecraft " + mcVersion)
                .setEnvironment(ModEnvironment.UNIVERSAL);
        return Collections.singletonList(new BuiltinMod(List.of(bridgeJar), builder.build()));
    }

    @Override
    public String getEntrypoint() {
        return ENTRYPOINT_CLASS;
    }

    @Override
    public Path getLaunchDirectory() {
        return gameDir;
    }

    @Override
    public boolean requiresUrlClassLoader() {
        return false;
    }

    private static final Set<BuiltinTransform> GAME_CLASS_TRANSFORMS = Set.of(BuiltinTransform.CLASS_TWEAKS);

    @Override
    public Set<BuiltinTransform> getBuiltinTransforms(String className) {
        if (className != null
                && (className.startsWith("net.minecraft.") || className.startsWith("com.mojang."))) {
            return GAME_CLASS_TRANSFORMS;
        }
        return Set.of();
    }

    @Override
    public boolean isEnabled() {
        return true;
    }

    @Override
    public boolean locateGame(FabricLauncher launcher, String[] args) {
        arguments.parse(args);

        String configuredVersion = System.getProperty(PROP_MC_VERSION);
        if (configuredVersion != null && !configuredVersion.isBlank()) {
            mcVersion = configuredVersion.trim();
        }

        String configuredGameDir = System.getProperty(PROP_GAME_DIR);
        if (configuredGameDir != null && !configuredGameDir.isBlank()) {
            gameDir = Path.of(configuredGameDir).toAbsolutePath().normalize();
        }

        Path resolvedBridge = resolveBridgeJar();
        if (resolvedBridge == null || !Files.isRegularFile(resolvedBridge)) {
            return false;
        }
        bridgeJar = resolvedBridge;
        return true;
    }

    @Override
    public void initialize(FabricLauncher launcher) {
        if (bridgeJar == null) {
            throw new IllegalStateException("bridge.jar was not located before initialize()");
        }
        // Restrict parent delegation to jars present on the initial application classpath.
        // bridge.jar is intentionally absent from this list so KnotClassLoader loads and transforms it.
        launcher.setValidParentClassPath(launcher.getClassPath());
        // Initialize GameTransformer.patchedClasses without registering any bytecode patches.
        transformer.locateEntrypoints(launcher, List.of());
    }

    @Override
    public GameTransformer getEntrypointTransformer() {
        return transformer;
    }

    @Override
    public void unlockClassPath(FabricLauncher launcher) {
        if (bridgeJar == null) {
            throw new IllegalStateException("bridge.jar was not located before unlockClassPath()");
        }
        launcher.addToClassPath(bridgeJar);
        for (Path lib : resolveKnotLibs()) {
            launcher.addToClassPath(lib);
        }
    }

    @Override
    public void launch(ClassLoader loader) {
        // Entrypoint invocation is driven explicitly by LoaderMain via IPC commands.
    }

    @Override
    public Arguments getArguments() {
        return arguments;
    }

    @Override
    public String[] getLaunchArguments(boolean sanitize) {
        return arguments.toArray();
    }

    @Override
    public String getRuntimeNamespace(String defaultNamespace) {
        return System.getProperty("fabric.runtimeMappingNamespace", OFFICIAL_NAMESPACE);
    }

    @Override
    public String getDefaultModDistributionNamespace(String defaultNamespace) {
        return System.getProperty("fabric.defaultModDistributionNamespace", OFFICIAL_NAMESPACE);
    }

    @Override
    public boolean canOpenErrorGui() {
        return false;
    }

    @Override
    public boolean hasAwtSupport() {
        return false;
    }

    static Path resolveBridgeJar() {
        String explicit = System.getProperty(PROP_BRIDGE_JAR);
        if (explicit != null && !explicit.isBlank()) {
            return Path.of(explicit).toAbsolutePath().normalize();
        }
        String dirOrFile = System.getProperty(PROP_BRIDGE_DIR);
        if (dirOrFile != null && !dirOrFile.isBlank()) {
            Path p = Path.of(dirOrFile).toAbsolutePath().normalize();
            if (Files.isDirectory(p)) {
                return p.resolve("bridge.jar");
            }
            return p;
        }
        return null;
    }

    static List<Path> resolveKnotLibs() {
        String raw = System.getProperty(PROP_KNOT_LIBS);
        if (raw == null || raw.isBlank()) {
            return List.of();
        }
        List<Path> libs = new ArrayList<>();
        for (String entry : raw.split(Pattern.quote(File.pathSeparator))) {
            if (entry.isBlank()) {
                continue;
            }
            Path p = Path.of(entry.trim()).toAbsolutePath().normalize();
            if (Files.isRegularFile(p)) {
                libs.add(p);
            }
        }
        return libs;
    }
}
