// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol;

import net.minecraft.network.PacketListener;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.protocol.BundlePacket}.
 */
public abstract class BundlePacket<T extends PacketListener> implements Packet<T> {
    private final Iterable<Packet<? super T>> packets;

    protected BundlePacket(Iterable<Packet<? super T>> packets) {
        this.packets = packets;
    }

    public final Iterable<Packet<? super T>> subPackets() {
        return packets;
    }
}
