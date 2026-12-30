// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common;

import java.util.List;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket}.
 */
public record ClientboundCustomPayloadPacket(CustomPacketPayload payload)
        implements Packet<ClientCommonPacketListener> {
    private static final int MAX_PAYLOAD_SIZE = 1048576;
    public static final PacketType<ClientboundCustomPayloadPacket> TYPE =
            new PacketType<>(PacketFlow.CLIENTBOUND, Identifier.withDefaultNamespace("custom_payload"));

    // Ordinal 0: gameplay codec (wrapped by ClientboundCustomPayloadPacketMixin#wrapPlayCodec).
    public static final StreamCodec<RegistryFriendlyByteBuf, ClientboundCustomPayloadPacket> GAMEPLAY_STREAM_CODEC =
            wrap(CustomPacketPayload.codec(id -> discardCodec(id), List.of()));

    // Ordinal 1: config codec (wrapped by ClientboundCustomPayloadPacketMixin#wrapConfigCodec).
    public static final StreamCodec<FriendlyByteBuf, ClientboundCustomPayloadPacket> CONFIG_STREAM_CODEC =
            wrap(CustomPacketPayload.codec(id -> discardCodec(id), List.of()));

    private static <B extends FriendlyByteBuf> StreamCodec<B, ClientboundCustomPayloadPacket> wrap(
            StreamCodec<B, CustomPacketPayload> inner) {
        return StreamCodec.of(
                (buf, pkt) -> inner.encode(buf, pkt.payload()),
                buf -> new ClientboundCustomPayloadPacket(inner.decode(buf)));
    }

    private static <B extends FriendlyByteBuf> StreamCodec<B, CustomPacketPayload> discardCodec(Identifier id) {
        return StreamCodec.of(
                (buf, p) -> {},
                buf -> () -> new CustomPacketPayload.Type<>(id));
    }

    @Override
    public PacketType<ClientboundCustomPayloadPacket> type() {
        return TYPE;
    }

    @Override
    public void handle(ClientCommonPacketListener listener) {
        listener.handleCustomPayload(this);
    }
}
