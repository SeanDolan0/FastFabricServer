// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import net.minecraft.commands.Commands;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.MinecraftServer}.
 */
public class MinecraftServer {
    private final Commands commands;
    private final String serverVersion;

    public MinecraftServer() {
        this("26.4.1", new Commands(Commands.CommandSelection.DEDICATED));
    }

    public MinecraftServer(String serverVersion, Commands commands) {
        this.serverVersion = serverVersion;
        this.commands = commands;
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
}
