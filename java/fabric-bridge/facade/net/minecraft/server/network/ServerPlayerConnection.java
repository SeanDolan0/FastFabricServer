// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import net.minecraft.network.protocol.Packet;
import net.minecraft.server.level.ServerPlayer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerPlayerConnection}.
 */
public interface ServerPlayerConnection {
    ServerPlayer getPlayer();

    void send(Packet<?> packet);
}
