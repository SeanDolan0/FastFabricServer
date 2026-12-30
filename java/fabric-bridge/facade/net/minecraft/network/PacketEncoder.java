// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.buffer.ByteBuf;
import io.netty.channel.ChannelHandlerContext;
import io.netty.handler.codec.MessageToByteEncoder;
import net.minecraft.network.protocol.Packet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.PacketEncoder}.
 */
public class PacketEncoder<T extends PacketListener> extends MessageToByteEncoder<Packet<T>> {
    private final ProtocolInfo<T> protocolInfo;

    public PacketEncoder(ProtocolInfo<T> protocolInfo) {
        this.protocolInfo = protocolInfo;
    }

    @Override
    protected void encode(ChannelHandlerContext ctx, Packet<T> packet, ByteBuf out) throws Exception {
        protocolInfo.codec().encode(out, packet);
    }
}
