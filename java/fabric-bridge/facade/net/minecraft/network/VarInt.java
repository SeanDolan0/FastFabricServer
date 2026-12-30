// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.buffer.ByteBuf;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.VarInt}.
 */
public final class VarInt {
    private static final int MAX_VARINT_SIZE = 5;
    private static final int DATA_BITS_MASK = 0x7F;
    private static final int CONTINUATION_BIT_MASK = 0x80;

    private VarInt() {}

    public static int getByteSize(int value) {
        for (int i = 1; i < MAX_VARINT_SIZE; i++) {
            if ((value & (-1 << (i * 7))) == 0) {
                return i;
            }
        }
        return MAX_VARINT_SIZE;
    }

    public static int read(ByteBuf buf) {
        int result = 0;
        int shift = 0;
        byte b;
        do {
            b = buf.readByte();
            result |= (b & DATA_BITS_MASK) << (shift++ * 7);
            if (shift > MAX_VARINT_SIZE) {
                throw new RuntimeException("VarInt too big");
            }
        } while ((b & CONTINUATION_BIT_MASK) != 0);
        return result;
    }

    public static ByteBuf write(ByteBuf buf, int value) {
        while ((value & ~DATA_BITS_MASK) != 0) {
            buf.writeByte((value & DATA_BITS_MASK) | CONTINUATION_BIT_MASK);
            value >>>= 7;
        }
        buf.writeByte(value);
        return buf;
    }
}
