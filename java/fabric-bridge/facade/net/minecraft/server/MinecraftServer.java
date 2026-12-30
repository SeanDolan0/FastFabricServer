// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import com.mojang.datafixers.DataFixer;
import java.net.Proxy;
import java.nio.file.Path;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.function.BooleanSupplier;
import net.minecraft.commands.Commands;
import net.minecraft.core.RegistryAccess;
import net.minecraft.network.chat.ChatDecorator;
import net.minecraft.network.protocol.status.ServerStatus;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.progress.LevelLoadListener;
import net.minecraft.server.notifications.NotificationManager;
import net.minecraft.server.packs.repository.PackRepository;
import net.minecraft.server.packs.resources.CloseableResourceManager;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.flag.FeatureFlagSet;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.WorldDataConfiguration;
import net.minecraft.world.level.gamerules.GameRule;
import net.minecraft.world.level.saveddata.SavedData;
import net.minecraft.world.level.saveddata.SavedDataType;
import net.minecraft.world.level.storage.LevelResource;
import net.minecraft.world.level.storage.LevelStorageSource;
import net.minecraft.world.level.storage.SavedDataStorage;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.MinecraftServer}.
 */
public class MinecraftServer {
    private final Commands commands;
    private final String serverVersion;
    private final NotificationManager notifications;
    private final Map<ResourceKey<Level>, ServerLevel> levels = new LinkedHashMap<>();
    private final SavedDataStorage savedDataStorage = new SavedDataStorage();
    private ReloadableResources resources;
    private volatile boolean running;

    public MinecraftServer(
            Thread serverThread,
            LevelStorageSource.LevelStorageAccess storageSource,
            PackRepository packRepository,
            WorldStem worldStem,
            Optional<?> worldData,
            Proxy proxy,
            DataFixer fixerUpper,
            Services services,
            LevelLoadListener levelLoadListener,
            boolean isDemo,
            NotificationManager notificationManager,
            long startTime) {
        this.serverVersion = "26.4.1";
        this.commands = new Commands(Commands.CommandSelection.DEDICATED);
        this.notifications = notificationManager == null ? new NotificationManager() : notificationManager;
        this.resources = createDefaultResources(this.commands);
        this.savedDataStorage.set(new SavedDataType<>("init"), new SavedData());
    }

    public MinecraftServer() {
        this("26.4.1", new Commands(Commands.CommandSelection.DEDICATED));
    }

    public MinecraftServer(String serverVersion, Commands commands) {
        this(
                Thread.currentThread(),
                new LevelStorageSource.LevelStorageAccess(),
                new PackRepository(),
                new WorldStem(),
                Optional.empty(),
                Proxy.NO_PROXY,
                null,
                new Services(),
                new LevelLoadListener() {},
                false,
                new NotificationManager(),
                0L);
    }

    private static ReloadableResources createDefaultResources(Commands commands) {
        ReloadableServerResources managers = new ReloadableServerResources(
                new ReloadableServerRegistries.LoadResult(),
                FeatureFlagSet.of(),
                commands.getSelection(),
                List.of(),
                PermissionSet.NO_PERMISSIONS,
                List.of());
        return new ReloadableResources(new CloseableResourceManager() {
            @Override
            public void close() {}
        }, managers);
    }

    public String getServerModName() {
        return "fastfabric";
    }

    public String getServerVersion() {
        return serverVersion;
    }

    public Commands getCommands() {
        return commands;
    }

    public RegistryAccess.Frozen registryAccess() {
        return resources.managers().fullRegistries();
    }

    public NotificationManager notificationManager() {
        return notifications;
    }

    public boolean isDedicatedServer() {
        return true;
    }

    public boolean isRunning() {
        return running;
    }

    public Map<ResourceKey<Level>, ServerLevel> getLevels() {
        return Collections.unmodifiableMap(levels);
    }

    public Path getWorldPath(LevelResource resource) {
        return Path.of(resource.id());
    }

    public boolean initServer() {
        return true;
    }

    protected void createLevels() {
        ResourceKey<Level> overworld = ResourceKey.create(
                ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("dimension")),
                Identifier.withDefaultNamespace("overworld"));
        levels.put(overworld, new ServerLevel(this, overworld));
    }

    public ServerStatus buildServerStatus() {
        return new ServerStatus(serverVersion);
    }

    public ChatDecorator getChatDecorator() {
        return ChatDecorator.PLAIN;
    }

    public <T> void onGameRuleChanged(GameRule<T> gameRule, T value) {}

    public static WorldDataConfiguration configurePackRepository(
            PackRepository packRepository,
            WorldDataConfiguration dataConfig,
            boolean safeMode,
            boolean initMode) {
        packRepository.reload();
        List<String> disabled = dataConfig.dataPacks().getDisabled();
        for (String id : packRepository.getAvailableIds()) {
            if (!disabled.contains(id)) {
                packRepository.addPack(id);
            }
        }
        return dataConfig;
    }

    public void runServer() {
        if (!initServer()) {
            return;
        }
        createLevels();
        running = true;
        buildServerStatus();
    }

    public void tickServer(BooleanSupplier hasTimeLeft) {
        tickChildren(hasTimeLeft);
    }

    public void tickChildren(BooleanSupplier hasTimeLeft) {
        for (ServerLevel level : levels.values()) {
            level.tick(hasTimeLeft);
        }
    }

    public boolean saveAllChunks(boolean suppressLog, boolean flush, boolean force) {
        return true;
    }

    public CompletableFuture<Void> reloadResources(Collection<String> selectedIds) {
        return CompletableFuture.completedFuture(null);
    }

    public void stopServer() {
        running = false;
        saveAllChunks(true, true, true);
        for (ServerLevel level : levels.values()) {
            level.close();
        }
    }

    record ReloadableResources(CloseableResourceManager resourceManager, ReloadableServerResources managers) {}
}
