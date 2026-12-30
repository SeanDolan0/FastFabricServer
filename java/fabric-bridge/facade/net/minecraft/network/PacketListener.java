// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import net.minecraft.network.protocol.PacketFlow;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.PacketListener}.
 */
public interface PacketListener {
    PacketFlow flow();

    ConnectionProtocol protocol();

    void onDisconnect(DisconnectionDetails details);

    boolean isAcceptingMessages();
}
