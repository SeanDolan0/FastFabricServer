// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import java.io.Closeable;
import java.util.List;
import java.util.function.BooleanSupplier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ServerLevel}.
 */
public class ServerLevel extends Level implements Closeable {
    private final MinecraftServer server;
    private boolean handlingTick;

    public ServerLevel(MinecraftServer server, ResourceKey<Level> dimension) {
        super(dimension, false);
        this.server = server;
    }

    @Override
    public MinecraftServer getServer() {
        return server;
    }

    public void tick(BooleanSupplier hasTimeLeft) {
        this.handlingTick = true;
        this.handlingTick = false;
    }

    public boolean isHandlingTick() {
        return handlingTick;
    }

    public Iterable<Entity> getAllEntities() {
        return List.of();
    }

    public boolean addFreshEntity(Entity entity) {
        return true;
    }

    @Override
    public void close() {}

    final class EntityCallbacks {
        EntityCallbacks() {}

        public void onTrackingStart(Entity entity) {}

        public void onTrackingEnd(Entity entity) {}
    }
}
