// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.configuration;

import java.util.List;
import net.minecraft.network.PacketListener;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.PacketType;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.repository.KnownPack;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.configuration.ClientboundSelectKnownPacks}.
 */
public record ClientboundSelectKnownPacks(List<KnownPack> knownPacks) implements Packet<PacketListener> {
    public static final PacketType<ClientboundSelectKnownPacks> TYPE =
            new PacketType<>(PacketFlow.CLIENTBOUND, Identifier.withDefaultNamespace("select_known_packs"));

    @Override
    public PacketType<ClientboundSelectKnownPacks> type() {
        return TYPE;
    }

    @Override
    public void handle(PacketListener listener) {}
}
