// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.commands;

import net.minecraft.server.network.ServerConfigurationPacketListenerImpl;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.commands.DebugConfigCommand}.
 */
public class DebugConfigCommand {
    private DebugConfigCommand() {}

    public static void unconfig(ServerConfigurationPacketListenerImpl listener) {
        listener.returnToWorld();
    }
}
