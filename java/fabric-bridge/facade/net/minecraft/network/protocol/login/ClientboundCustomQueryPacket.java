// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.login;

import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.network.protocol.login.custom.CustomQueryPayload;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.login.ClientboundCustomQueryPacket}.
 */
public record ClientboundCustomQueryPacket(int transactionId, CustomQueryPayload payload)
        implements Packet<ClientLoginPacketListener> {
    private static final int MAX_PAYLOAD_SIZE = 1048576;
    public static final PacketType<ClientboundCustomQueryPacket> TYPE =
            new PacketType<>(PacketFlow.CLIENTBOUND, Identifier.withDefaultNamespace("custom_query"));

    private static CustomQueryPayload readPayload(Identifier id, FriendlyByteBuf buf) {
        return new CustomQueryPayload() {
            @Override
            public Identifier id() {
                return id;
            }

            @Override
            public void write(FriendlyByteBuf out) {}
        };
    }

    @Override
    public PacketType<ClientboundCustomQueryPacket> type() {
        return TYPE;
    }

    @Override
    public void handle(ClientLoginPacketListener listener) {
        listener.handleCustomQuery(this);
    }
}
