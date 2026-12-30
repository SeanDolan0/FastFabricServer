// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import net.minecraft.server.level.ServerPlayer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.ServerPlayerSuggestionContext}.
 */
public class ServerPlayerSuggestionContext {
    private final ServerPlayer serverPlayer;

    public ServerPlayerSuggestionContext(ServerPlayer serverPlayer) {
        this.serverPlayer = serverPlayer;
    }

    public ServerPlayer getServerPlayer() {
        return serverPlayer;
    }
}
