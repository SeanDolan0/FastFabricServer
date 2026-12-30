// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.handshake;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.handshake.ClientIntentionPacket}.
 */
public record ClientIntentionPacket(int protocolVersion, String hostName, int port) {}
