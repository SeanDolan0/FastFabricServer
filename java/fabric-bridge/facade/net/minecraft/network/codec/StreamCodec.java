// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

import com.mojang.datafixers.util.Function3;
import com.mojang.datafixers.util.Function4;
import java.util.function.BiFunction;
import java.util.function.Function;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.codec.StreamCodec}.
 */
public interface StreamCodec<B, V> extends StreamDecoder<B, V>, StreamEncoder<B, V> {
    @Override
    V decode(B buf);

    @Override
    void encode(B buf, V value);

    default <O> StreamCodec<B, O> apply(CodecOperation<B, V, O> operation) {
        return operation.apply(this);
    }

    default <O> StreamCodec<B, O> map(Function<? super V, ? extends O> to, Function<? super O, ? extends V> from) {
        StreamCodec<B, V> self = this;
        return new StreamCodec<>() {
            @Override
            public O decode(B buf) {
                return to.apply(self.decode(buf));
            }

            @Override
            public void encode(B buf, O value) {
                self.encode(buf, from.apply(value));
            }
        };
    }

    @SuppressWarnings("unchecked")
    default <O> StreamCodec<B, O> cast() {
        return (StreamCodec<B, O>) this;
    }

    static <B, V> StreamCodec<B, V> unit(V instance) {
        return new StreamCodec<>() {
            @Override
            public V decode(B buf) {
                return instance;
            }

            @Override
            public void encode(B buf, V value) {}
        };
    }

    static <B, V> StreamCodec<B, V> of(StreamEncoder<B, V> encoder, StreamDecoder<B, V> decoder) {
        return new StreamCodec<>() {
            @Override
            public V decode(B buf) {
                return decoder.decode(buf);
            }

            @Override
            public void encode(B buf, V value) {
                encoder.encode(buf, value);
            }
        };
    }

    static <B, V> StreamCodec<B, V> ofMember(
            StreamMemberEncoder<B, V> encoder, StreamDecoder<B, V> decoder) {
        return new StreamCodec<>() {
            @Override
            public V decode(B buf) {
                return decoder.decode(buf);
            }

            @Override
            public void encode(B buf, V value) {
                encoder.encode(value, buf);
            }
        };
    }

    static <B, C, T1> StreamCodec<B, C> composite(
            StreamCodec<? super B, T1> codec1,
            Function<C, T1> getter1,
            Function<T1, C> factory) {
        return new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                return factory.apply(codec1.decode(buf));
            }

            @Override
            public void encode(B buf, C value) {
                codec1.encode(buf, getter1.apply(value));
            }
        };
    }

    static <B, C, T1, T2> StreamCodec<B, C> composite(
            StreamCodec<? super B, T1> codec1,
            Function<C, T1> getter1,
            StreamCodec<? super B, T2> codec2,
            Function<C, T2> getter2,
            BiFunction<T1, T2, C> factory) {
        return new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                T1 v1 = codec1.decode(buf);
                T2 v2 = codec2.decode(buf);
                return factory.apply(v1, v2);
            }

            @Override
            public void encode(B buf, C value) {
                codec1.encode(buf, getter1.apply(value));
                codec2.encode(buf, getter2.apply(value));
            }
        };
    }

    static <B, C, T1, T2, T3> StreamCodec<B, C> composite(
            StreamCodec<? super B, T1> codec1,
            Function<C, T1> getter1,
            StreamCodec<? super B, T2> codec2,
            Function<C, T2> getter2,
            StreamCodec<? super B, T3> codec3,
            Function<C, T3> getter3,
            Function3<T1, T2, T3, C> factory) {
        return new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                T1 v1 = codec1.decode(buf);
                T2 v2 = codec2.decode(buf);
                T3 v3 = codec3.decode(buf);
                return factory.apply(v1, v2, v3);
            }

            @Override
            public void encode(B buf, C value) {
                codec1.encode(buf, getter1.apply(value));
                codec2.encode(buf, getter2.apply(value));
                codec3.encode(buf, getter3.apply(value));
            }
        };
    }

    static <B, C, T1, T2, T3, T4> StreamCodec<B, C> composite(
            StreamCodec<? super B, T1> codec1,
            Function<C, T1> getter1,
            StreamCodec<? super B, T2> codec2,
            Function<C, T2> getter2,
            StreamCodec<? super B, T3> codec3,
            Function<C, T3> getter3,
            StreamCodec<? super B, T4> codec4,
            Function<C, T4> getter4,
            Function4<T1, T2, T3, T4, C> factory) {
        return new StreamCodec<>() {
            @Override
            public C decode(B buf) {
                T1 v1 = codec1.decode(buf);
                T2 v2 = codec2.decode(buf);
                T3 v3 = codec3.decode(buf);
                T4 v4 = codec4.decode(buf);
                return factory.apply(v1, v2, v3, v4);
            }

            @Override
            public void encode(B buf, C value) {
                codec1.encode(buf, getter1.apply(value));
                codec2.encode(buf, getter2.apply(value));
                codec3.encode(buf, getter3.apply(value));
                codec4.encode(buf, getter4.apply(value));
            }
        };
    }

    @FunctionalInterface
    interface CodecOperation<B, S, T> {
        StreamCodec<B, T> apply(StreamCodec<B, S> codec);
    }
}
