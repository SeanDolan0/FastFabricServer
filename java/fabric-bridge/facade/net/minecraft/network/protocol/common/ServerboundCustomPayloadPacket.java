// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common;

import java.util.List;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket}.
 */
public record ServerboundCustomPayloadPacket(CustomPacketPayload payload)
        implements Packet<ServerCommonPacketListener> {
    private static final int MAX_PAYLOAD_SIZE = 32767;
    public static final PacketType<ServerboundCustomPayloadPacket> TYPE =
            new PacketType<>(PacketFlow.SERVERBOUND, Identifier.withDefaultNamespace("custom_payload"));

    private static final StreamCodec<FriendlyByteBuf, CustomPacketPayload> INNER =
            CustomPacketPayload.codec(id -> discardCodec(id), List.of());

    public static final StreamCodec<FriendlyByteBuf, ServerboundCustomPayloadPacket> STREAM_CODEC =
            StreamCodec.of(
                    (buf, pkt) -> INNER.encode(buf, pkt.payload()),
                    buf -> new ServerboundCustomPayloadPacket(INNER.decode(buf)));

    private static StreamCodec<FriendlyByteBuf, CustomPacketPayload> discardCodec(Identifier id) {
        return StreamCodec.of(
                (buf, p) -> {},
                buf -> () -> new CustomPacketPayload.Type<>(id));
    }

    @Override
    public PacketType<ServerboundCustomPayloadPacket> type() {
        return TYPE;
    }

    @Override
    public void handle(ServerCommonPacketListener listener) {
        listener.handleCustomPayload(this);
    }
}
