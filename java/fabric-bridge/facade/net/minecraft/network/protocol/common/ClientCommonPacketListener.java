// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common;

import net.minecraft.network.PacketListener;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.ClientCommonPacketListener}.
 */
public interface ClientCommonPacketListener extends PacketListener {
    void handleCustomPayload(ClientboundCustomPayloadPacket packet);
}
