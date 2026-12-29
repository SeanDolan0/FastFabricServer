// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import java.util.Objects;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.CommandSourceStack}.
 */
public class CommandSourceStack {
    private final MinecraftServer server;
    private final ServerLevel level;
    private final ServerPlayer player;
    private final Component displayName;

    public CommandSourceStack(
            MinecraftServer server, ServerLevel level, ServerPlayer player, Component displayName) {
        this.server = Objects.requireNonNull(server, "server");
        this.level = level;
        this.player = player;
        this.displayName = displayName == null ? Component.literal("Server") : displayName;
    }

    public MinecraftServer getServer() {
        return server;
    }

    public ServerLevel getLevel() {
        return level;
    }

    public ServerPlayer getPlayer() {
        return player;
    }

    public Component getDisplayName() {
        return displayName;
    }
}
