// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.channel.Channel;
import io.netty.channel.ChannelFutureListener;
import io.netty.channel.ChannelHandlerContext;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.Connection}.
 *
 * <p>{@code fabric-networking-api-v1}'s classtweaker injects {@code PacketContextProvider}
 * onto this class at load time inside KnotClassLoader.
 */
public class Connection {
    private final PacketFlow receiving;
    private Channel channel;
    private PacketListener packetListener;
    private boolean memoryConnection;
    private Component disconnectReason;
    private int sentPackets;

    public Connection(PacketFlow receiving) {
        this.receiving = receiving;
    }

    public PacketFlow getReceiving() {
        return receiving;
    }

    public PacketListener getPacketListener() {
        return packetListener;
    }

    public boolean isMemoryConnection() {
        return memoryConnection;
    }

    public void setMemoryConnection(boolean memoryConnection) {
        this.memoryConnection = memoryConnection;
    }

    public void disconnect(Component reason) {
        this.disconnectReason = reason;
    }

    public Component getDisconnectReason() {
        return disconnectReason;
    }

    public void send(Packet<?> packet) {
        sendPacket(packet, null, true);
    }

    public void send(Packet<?> packet, ChannelFutureListener listener) {
        sendPacket(packet, listener, true);
    }

    public void send(Packet<?> packet, ChannelFutureListener listener, boolean flush) {
        sendPacket(packet, listener, flush);
    }

    private void sendPacket(Packet<?> packet, ChannelFutureListener listener, boolean flush) {
        this.sentPackets++;
    }

    private <T extends PacketListener> void validateListener(
            ProtocolInfo<T> protocolInfo, PacketListener listener) {}

    public void channelInactive(ChannelHandlerContext ctx) {}

    public void handleDisconnection() {
        handleDisconnection(false);
    }

    public void handleDisconnection(boolean ignored) {
        if (packetListener != null) {
            packetListener.onDisconnect(new DisconnectionDetails(
                    disconnectReason == null ? Component.literal("Disconnected") : disconnectReason));
        }
    }

    public <T extends PacketListener> void setupInboundProtocol(
            ProtocolInfo<T> protocolInfo, T listener) {
        validateListener(protocolInfo, listener);
        this.packetListener = listener;
        if (channel != null) {
            channel.writeAndFlush(new Object());
        }
    }

    public void setupOutboundProtocol(ProtocolInfo<?> protocolInfo) {
        if (channel != null) {
            channel.writeAndFlush(new Object());
        }
    }
}
