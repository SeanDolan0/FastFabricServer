// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.configuration;

import io.netty.buffer.ByteBuf;
import java.util.List;
import net.minecraft.network.PacketListener;
import net.minecraft.network.codec.ByteBufCodecs;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.repository.KnownPack;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.configuration.ServerboundSelectKnownPacks}.
 */
public record ServerboundSelectKnownPacks(List<KnownPack> knownPacks) implements Packet<PacketListener> {
    public static final PacketType<ServerboundSelectKnownPacks> TYPE =
            new PacketType<>(PacketFlow.SERVERBOUND, Identifier.withDefaultNamespace("select_known_packs"));
    public static final StreamCodec<ByteBuf, ServerboundSelectKnownPacks> STREAM_CODEC =
            KnownPack.STREAM_CODEC
                    .apply(ByteBufCodecs.list(64))
                    .map(ServerboundSelectKnownPacks::new, ServerboundSelectKnownPacks::knownPacks);

    @Override
    public PacketType<ServerboundSelectKnownPacks> type() {
        return TYPE;
    }

    @Override
    public void handle(PacketListener listener) {}
}
