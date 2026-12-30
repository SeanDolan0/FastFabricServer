// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common;

import net.minecraft.network.PacketListener;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.ServerCommonPacketListener}.
 */
public interface ServerCommonPacketListener extends PacketListener {
    void handleCustomPayload(ServerboundCustomPayloadPacket packet);

    void handlePong(ServerboundPongPacket packet);
}
