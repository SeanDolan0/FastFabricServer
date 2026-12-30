// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.nio.charset.StandardCharsets;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.FriendlyByteBuf}.
 */
public class FriendlyByteBuf {
    public static final int DEFAULT_MAX_STRING_LENGTH = Short.MAX_VALUE;
    private final ByteBuf source;

    public FriendlyByteBuf(ByteBuf source) {
        this.source = source == null ? Unpooled.buffer() : source;
    }

    public ByteBuf buffer() {
        return source;
    }

    public int readableBytes() {
        return source.readableBytes();
    }

    public boolean isReadable() {
        return source.isReadable();
    }

    public FriendlyByteBuf writeVarIntArray(int[] array) {
        writeVarInt(array.length);
        for (int value : array) {
            writeVarInt(value);
        }
        return this;
    }

    public int[] readVarIntArray() {
        return readVarIntArray(readableBytes());
    }

    public int[] readVarIntArray(int maxLength) {
        int len = readVarInt();
        if (len < 0 || len > maxLength) {
            throw new IllegalArgumentException("VarIntArray length out of bounds: " + len);
        }
        int[] result = new int[len];
        for (int i = 0; i < len; i++) {
            result[i] = readVarInt();
        }
        return result;
    }

    public int readerIndex() {
        return source.readerIndex();
    }

    public int writerIndex() {
        return source.writerIndex();
    }

    public FriendlyByteBuf readerIndex(int index) {
        source.readerIndex(index);
        return this;
    }

    public FriendlyByteBuf writeBytes(byte[] bytes) {
        source.writeBytes(bytes);
        return this;
    }

    public FriendlyByteBuf readBytes(byte[] dst) {
        source.readBytes(dst);
        return this;
    }

    public FriendlyByteBuf writeByte(int value) {
        source.writeByte(value);
        return this;
    }

    public byte readByte() {
        return source.readByte();
    }

    public FriendlyByteBuf writeVarInt(int value) {
        VarInt.write(source, value);
        return this;
    }

    public int readVarInt() {
        return VarInt.read(source);
    }

    public FriendlyByteBuf writeUtf(String value) {
        return writeUtf(value, DEFAULT_MAX_STRING_LENGTH);
    }

    public FriendlyByteBuf writeUtf(String value, int maxLength) {
        byte[] bytes = value.getBytes(StandardCharsets.UTF_8);
        if (bytes.length > maxLength * 3) {
            throw new IllegalArgumentException("String too big: " + bytes.length + " bytes");
        }
        writeVarInt(bytes.length);
        source.writeBytes(bytes);
        return this;
    }

    public String readUtf() {
        return readUtf(DEFAULT_MAX_STRING_LENGTH);
    }

    public String readUtf(int maxLength) {
        int len = readVarInt();
        if (len < 0 || len > maxLength * 3) {
            throw new IllegalArgumentException("Invalid UTF string length: " + len);
        }
        byte[] bytes = new byte[len];
        source.readBytes(bytes);
        return new String(bytes, StandardCharsets.UTF_8);
    }

    public FriendlyByteBuf writeIdentifier(Identifier id) {
        return writeUtf(id.toString());
    }

    public Identifier readIdentifier() {
        return Identifier.parse(readUtf());
    }
}
