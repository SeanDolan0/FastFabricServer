// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import java.util.Objects;
import java.util.OptionalInt;
import java.util.UUID;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.world.MenuProvider;
import net.minecraft.world.inventory.AbstractContainerMenu;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ServerPlayer}.
 */
public class ServerPlayer {
    public ServerGamePacketListenerImpl connection;
    private final MinecraftServer server;
    private final ServerLevel level;
    private final UUID uuid;
    private final String name;

    public ServerPlayer(MinecraftServer server, ServerLevel level, UUID uuid, String name) {
        this.server = Objects.requireNonNull(server, "server");
        this.level = level;
        this.uuid = Objects.requireNonNull(uuid, "uuid");
        this.name = Objects.requireNonNull(name, "name");
    }

    public MinecraftServer server() {
        return server;
    }

    public ServerLevel level() {
        return level;
    }

    public UUID getUUID() {
        return uuid;
    }

    public Component getDisplayName() {
        return Component.literal(name);
    }

    public String getScoreboardName() {
        return name;
    }

    public CommandSourceStack createCommandSourceStack() {
        return new CommandSourceStack(server, level, this, getDisplayName());
    }

    public void closeContainer() {}

    public OptionalInt openMenu(MenuProvider provider) {
        if (provider == null) {
            return OptionalInt.empty();
        }
        closeContainer();
        AbstractContainerMenu menu = provider.createMenu(1, null, null);
        if (menu == null) {
            return OptionalInt.empty();
        }
        if (connection != null) {
            connection.send(null);
        }
        return OptionalInt.of(menu.containerId);
    }
}
