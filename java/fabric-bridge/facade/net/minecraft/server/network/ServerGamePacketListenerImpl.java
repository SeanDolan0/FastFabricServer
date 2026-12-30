// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import net.minecraft.network.Connection;
import net.minecraft.network.ConnectionProtocol;
import net.minecraft.network.PacketListener;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.protocol.Packet;
import net.minecraft.server.MinecraftServer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerGamePacketListenerImpl}.
 */
public class ServerGamePacketListenerImpl extends ServerCommonPacketListenerImpl {
    public ServerGamePacketListenerImpl(
            MinecraftServer server, Connection connection, CommonListenerCookie cookie) {
        super(server, connection, cookie);
    }

    @Override
    public ConnectionProtocol protocol() {
        return ConnectionProtocol.PLAY;
    }

    @Override
    public void send(Packet<?> packet) {}

    public <T extends PacketListener> void handleConfigurationAcknowledged(
            ProtocolInfo<T> protocolInfo, T listener) {
        connection.setupInboundProtocol(protocolInfo, listener);
    }
}
