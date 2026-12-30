// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import net.minecraft.network.Connection;
import net.minecraft.network.protocol.handshake.ClientIntentionPacket;
import net.minecraft.server.MinecraftServer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerHandshakePacketListenerImpl}.
 */
public class ServerHandshakePacketListenerImpl {
    private final Connection connection;
    private final MinecraftServer server;

    public ServerHandshakePacketListenerImpl(MinecraftServer server, Connection connection) {
        this.server = server;
        this.connection = connection;
    }

    public void handleIntention(ClientIntentionPacket packet) {}
}
