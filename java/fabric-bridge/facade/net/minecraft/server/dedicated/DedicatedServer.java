// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.dedicated;

import net.minecraft.commands.Commands;
import net.minecraft.server.MinecraftServer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.dedicated.DedicatedServer}.
 */
public class DedicatedServer extends MinecraftServer {
    public DedicatedServer() {
        super();
    }

    public DedicatedServer(String serverVersion, Commands commands) {
        super(serverVersion, commands);
    }

    @Override
    public boolean initServer() {
        notificationManager().serverStarted();
        return true;
    }
}
