// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.function.BooleanSupplier;
import net.minecraft.commands.Commands;
import net.minecraft.network.protocol.status.ServerStatus;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.notifications.NotificationManager;
import net.minecraft.server.packs.resources.CloseableResourceManager;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.flag.FeatureFlagSet;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.MinecraftServer}.
 */
public class MinecraftServer {
    private final Commands commands;
    private final String serverVersion;
    private final NotificationManager notifications = new NotificationManager();
    private final Map<ResourceKey<Level>, ServerLevel> levels = new LinkedHashMap<>();
    private ReloadableResources resources;
    private volatile boolean running;

    public MinecraftServer() {
        this("26.4.1", new Commands(Commands.CommandSelection.DEDICATED));
    }

    public MinecraftServer(String serverVersion, Commands commands) {
        this.serverVersion = serverVersion;
        this.commands = commands;
        ReloadableServerResources managers = new ReloadableServerResources(
                new ReloadableServerRegistries.LoadResult(),
                FeatureFlagSet.of(),
                commands.getSelection(),
                List.of(),
                PermissionSet.NO_PERMISSIONS,
                List.of());
        this.resources = new ReloadableResources(new CloseableResourceManager() {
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
