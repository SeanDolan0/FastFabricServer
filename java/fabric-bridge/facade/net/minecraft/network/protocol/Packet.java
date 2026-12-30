// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol;

import net.minecraft.network.PacketListener;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.protocol.Packet}.
 */
public interface Packet<T extends PacketListener> {
    PacketType<? extends Packet<T>> type();

    void handle(T listener);

    default boolean isSkippable() {
        return false;
    }

    default boolean isTerminal() {
        return false;
    }
}
