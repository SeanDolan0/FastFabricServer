// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import com.mojang.authlib.GameProfile;
import net.minecraft.network.Connection;
import net.minecraft.network.ConnectionProtocol;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.login.ServerLoginPacketListener;
import net.minecraft.network.protocol.login.ServerboundCustomQueryAnswerPacket;
import net.minecraft.server.MinecraftServer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerLoginPacketListenerImpl}.
 */
public class ServerLoginPacketListenerImpl implements ServerLoginPacketListener {
    private final MinecraftServer server;
    private final Connection connection;

    public ServerLoginPacketListenerImpl(
            MinecraftServer server, Connection connection, boolean transferred) {
        this.server = server;
        this.connection = connection;
    }

    protected void verifyLoginAndFinishConnectionSetup(GameProfile profile) {}

    public void finishLoginAndWaitForClient(GameProfile profile) {}

    public void tick() {
        verifyLoginAndFinishConnectionSetup(null);
    }

    @Override
    public void handleCustomQueryPacket(ServerboundCustomQueryAnswerPacket packet) {}

    @Override
    public PacketFlow flow() {
        return PacketFlow.SERVERBOUND;
    }

    @Override
    public ConnectionProtocol protocol() {
        return ConnectionProtocol.LOGIN;
    }

    @Override
    public void onDisconnect(DisconnectionDetails details) {}

    @Override
    public boolean isAcceptingMessages() {
        return true;
    }
}
