// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.login;

import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.network.protocol.login.custom.CustomQueryAnswerPayload;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.login.ServerboundCustomQueryAnswerPacket}.
 */
public record ServerboundCustomQueryAnswerPacket(int transactionId, CustomQueryAnswerPayload payload)
        implements Packet<ServerLoginPacketListener> {
    private static final int MAX_PAYLOAD_SIZE = 1048576;
    public static final PacketType<ServerboundCustomQueryAnswerPacket> TYPE =
            new PacketType<>(PacketFlow.SERVERBOUND, Identifier.withDefaultNamespace("custom_query_answer"));

    private static CustomQueryAnswerPayload readPayload(int transactionId, FriendlyByteBuf buf) {
        return null;
    }

    @Override
    public PacketType<ServerboundCustomQueryAnswerPacket> type() {
        return TYPE;
    }

    @Override
    public void handle(ServerLoginPacketListener listener) {
        listener.handleCustomQueryPacket(this);
    }
}
