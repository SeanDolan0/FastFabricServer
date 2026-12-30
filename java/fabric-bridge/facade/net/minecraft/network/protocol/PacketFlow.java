// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.protocol.PacketFlow}.
 */
public enum PacketFlow {
    SERVERBOUND("serverbound"),
    CLIENTBOUND("clientbound");

    private final String id;

    PacketFlow(String id) {
        this.id = id;
    }

    public PacketFlow getOpposite() {
        return this == CLIENTBOUND ? SERVERBOUND : CLIENTBOUND;
    }

    public String id() {
        return id;
    }
}
