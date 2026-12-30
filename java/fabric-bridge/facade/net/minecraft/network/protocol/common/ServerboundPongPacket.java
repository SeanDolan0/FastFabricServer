// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common;

import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.ServerboundPongPacket}.
 */
public class ServerboundPongPacket implements Packet<ServerCommonPacketListener> {
    public static final PacketType<ServerboundPongPacket> TYPE =
            new PacketType<>(PacketFlow.SERVERBOUND, Identifier.withDefaultNamespace("pong"));

    private final int id;

    public ServerboundPongPacket(int id) {
        this.id = id;
    }

    public int getId() {
        return id;
    }

    @Override
    public PacketType<ServerboundPongPacket> type() {
        return TYPE;
    }

    @Override
    public void handle(ServerCommonPacketListener listener) {
        listener.handlePong(this);
    }
}
