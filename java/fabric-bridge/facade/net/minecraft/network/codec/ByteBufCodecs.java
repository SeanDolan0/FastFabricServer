// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

import io.netty.buffer.ByteBuf;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.function.IntFunction;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.network.VarInt;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.codec.ByteBufCodecs}.
 */
public interface ByteBufCodecs {
    StreamCodec<ByteBuf, Boolean> BOOL = new StreamCodec<>() {
        @Override
        public Boolean decode(ByteBuf buf) {
            return buf.readBoolean();
        }

        @Override
        public void encode(ByteBuf buf, Boolean value) {
            buf.writeBoolean(value);
        }
    };

    StreamCodec<ByteBuf, String> STRING_UTF8 = new StreamCodec<>() {
        @Override
        public String decode(ByteBuf buf) {
            int len = VarInt.read(buf);
            byte[] bytes = new byte[len];
            buf.readBytes(bytes);
            return new String(bytes, StandardCharsets.UTF_8);
        }

        @Override
        public void encode(ByteBuf buf, String value) {
            byte[] bytes = value.getBytes(StandardCharsets.UTF_8);
            VarInt.write(buf, bytes.length);
            buf.writeBytes(bytes);
        }
    };

    StreamCodec<ByteBuf, CompoundTag> COMPOUND_TAG = new StreamCodec<>() {
        @Override
        public CompoundTag decode(ByteBuf buf) {
            return new CompoundTag();
        }

        @Override
        public void encode(ByteBuf buf, CompoundTag value) {}
    };

    StreamCodec<ByteBuf, Integer> VAR_INT = new StreamCodec<>() {
        @Override
        public Integer decode(ByteBuf buf) {
            return VarInt.read(buf);
        }

        @Override
        public void encode(ByteBuf buf, Integer value) {
            VarInt.write(buf, value);
        }
    };

    static <B extends ByteBuf, V> StreamCodec.CodecOperation<B, V, List<V>> list() {
        return codec -> collection(ArrayList::new, codec);
    }

    static <B extends ByteBuf, V> StreamCodec.CodecOperation<B, V, List<V>> list(int maxSize) {
        return collection(ArrayList::new, maxSize);
    }

    static <B extends ByteBuf, K, V, M extends Map<K, V>> StreamCodec<B, M> map(
            IntFunction<? extends M> factory,
            StreamCodec<? super B, K> keyCodec,
            StreamCodec<? super B, V> valueCodec,
            int maxSize) {
        return new StreamCodec<>() {
            @Override
            public M decode(B buf) {
                int size = VarInt.read(buf);
                if (size < 0 || size > maxSize) {
                    throw new IllegalArgumentException("Map size out of bounds: " + size + " > " + maxSize);
                }
                M result = factory.apply(size);
                for (int i = 0; i < size; i++) {
                    K key = keyCodec.decode(buf);
                    V val = valueCodec.decode(buf);
                    result.put(key, val);
                }
                return result;
            }

            @Override
            public void encode(B buf, M value) {
                if (value.size() > maxSize) {
                    throw new IllegalArgumentException("Map size out of bounds: " + value.size() + " > " + maxSize);
                }
                VarInt.write(buf, value.size());
                for (Map.Entry<K, V> entry : value.entrySet()) {
                    keyCodec.encode(buf, entry.getKey());
                    valueCodec.encode(buf, entry.getValue());
                }
            }
        };
    }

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
            IntFunction<C> factory, StreamCodec<? super B, V> elementCodec, int maxSize) {
        return new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                int size = VarInt.read(buf);
                if (size < 0 || size > maxSize) {
                    throw new IllegalArgumentException("Collection size out of bounds: " + size + " > " + maxSize);
                }
                C result = factory.apply(size);
                for (int i = 0; i < size; i++) {
                    result.add(elementCodec.decode(buf));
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
                    elementCodec.encode(buf, item);
                }
            }
        };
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
