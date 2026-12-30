// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import net.minecraft.network.Connection;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.common.ServerCommonPacketListener;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.ServerboundPongPacket;
import net.minecraft.server.MinecraftServer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerCommonPacketListenerImpl}.
 */
public abstract class ServerCommonPacketListenerImpl implements ServerCommonPacketListener {
    protected final MinecraftServer server;
    protected final Connection connection;

    protected ServerCommonPacketListenerImpl(
            MinecraftServer server, Connection connection, CommonListenerCookie cookie) {
        this.server = server;
        this.connection = connection;
    }

    public void send(Packet<?> packet) {
        connection.send(packet);
    }

    @Override
    public void handleCustomPayload(ServerboundCustomPayloadPacket packet) {}

    @Override
    public void handlePong(ServerboundPongPacket packet) {}

    @Override
    public PacketFlow flow() {
        return PacketFlow.SERVERBOUND;
    }

    @Override
    public void onDisconnect(DisconnectionDetails details) {}

    @Override
    public boolean isAcceptingMessages() {
        return true;
    }
}
