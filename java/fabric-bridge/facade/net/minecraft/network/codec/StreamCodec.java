// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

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

    @FunctionalInterface
    interface CodecOperation<B, S, T> {
        StreamCodec<B, T> apply(StreamCodec<B, S> codec);
    }
}
