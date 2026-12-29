// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ServerLevel}.
 */
public class ServerLevel extends Level {
    private final MinecraftServer server;

    public ServerLevel(MinecraftServer server, ResourceKey<Level> dimension) {
        super(dimension, false);
        this.server = server;
    }

    public MinecraftServer getServer() {
        return server;
    }
}
