// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.buffer.ByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.PacketFlow;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.ProtocolInfo}.
 */
public interface ProtocolInfo<T extends PacketListener> {
    ConnectionProtocol id();

    PacketFlow flow();

    StreamCodec<ByteBuf, Packet<? super T>> codec();
}
