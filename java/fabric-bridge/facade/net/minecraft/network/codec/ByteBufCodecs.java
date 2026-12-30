// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

import io.netty.buffer.ByteBuf;
import java.util.Collection;
import java.util.function.IntFunction;
import net.minecraft.network.VarInt;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.codec.ByteBufCodecs}.
 */
public interface ByteBufCodecs {
    static <B extends ByteBuf, V, C extends Collection<V>> StreamCodec.CodecOperation<B, V, C> collection(
            IntFunction<C> factory, int maxSize) {
        return codec -> new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                int size = VarInt.read(buf);
                if (size < 0 || size > maxSize) {
                    throw new IllegalArgumentException("Collection size out of bounds: " + size + " > " + maxSize);
                }
                C result = factory.apply(size);
                for (int i = 0; i < size; i++) {
                    result.add(codec.decode(buf));
                }
                return result;
            }

            @Override
            public void encode(B buf, C value) {
                if (value.size() > maxSize) {
                    throw new IllegalArgumentException("Collection size out of bounds: " + value.size() + " > " + maxSize);
                }
                VarInt.write(buf, value.size());
                for (V item : value) {
                    codec.encode(buf, item);
                }
            }
        };
    }

    static <B extends ByteBuf, V, C extends Collection<V>> StreamCodec.CodecOperation<B, V, C> collection(
            IntFunction<C> factory) {
        return collection(factory, Integer.MAX_VALUE);
    }

    static <B extends ByteBuf, V, C extends Collection<V>> StreamCodec<B, C> collection(
            IntFunction<C> factory, StreamCodec<? super B, V> elementCodec) {
        return new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                int size = VarInt.read(buf);
                C result = factory.apply(size);
                for (int i = 0; i < size; i++) {
                    result.add(elementCodec.decode(buf));
                }
                return result;
            }

            @Override
            public void encode(B buf, C value) {
                VarInt.write(buf, value.size());
                for (V item : value) {
                    elementCodec.encode(buf, item);
                }
            }
        };
    }
}
