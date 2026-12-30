// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.login;

import net.minecraft.network.PacketListener;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.login.ClientLoginPacketListener}.
 */
public interface ClientLoginPacketListener extends PacketListener {
    void handleCustomQuery(ClientboundCustomQueryPacket packet);
}
