// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.buffer.ByteBuf;
import io.netty.channel.ChannelHandlerContext;
import io.netty.handler.codec.ByteToMessageDecoder;
import java.util.List;
import net.minecraft.network.protocol.Packet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.PacketDecoder}.
 */
public class PacketDecoder<T extends PacketListener> extends ByteToMessageDecoder {
    private final ProtocolInfo<T> protocolInfo;

    public PacketDecoder(ProtocolInfo<T> protocolInfo) {
        this.protocolInfo = protocolInfo;
    }

    @Override
    protected void decode(ChannelHandlerContext ctx, ByteBuf in, List<Object> out) throws Exception {
        if (in.readableBytes() > 0) {
            Packet<? super T> packet = protocolInfo.codec().decode(in);
            out.add(packet);
        }
    }
}
