// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common.custom;

import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.codec.StreamDecoder;
import net.minecraft.network.codec.StreamMemberEncoder;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.custom.CustomPacketPayload}.
 */
public interface CustomPacketPayload {
    Type<? extends CustomPacketPayload> type();

    static <B extends FriendlyByteBuf> StreamCodec<B, CustomPacketPayload> codec(
            FallbackProvider<B> fallback, List<TypeAndCodec<? super B, ?>> types) {
        Map<Identifier, StreamCodec<? super B, ? extends CustomPacketPayload>> map =
                types.stream().collect(Collectors.toUnmodifiableMap(t -> t.type().id(), TypeAndCodec::codec));
        return new StreamCodec<>() {
            @SuppressWarnings("unchecked")
            private StreamCodec<? super B, ? extends CustomPacketPayload> findCodec(Identifier id) {
                StreamCodec<? super B, ? extends CustomPacketPayload> codec = map.get(id);
                return codec != null ? codec : fallback.create(id);
            }

            @SuppressWarnings("unchecked")
            private <T extends CustomPacketPayload> void writeCap(
                    B buf, Type<T> type, CustomPacketPayload payload) {
                buf.writeIdentifier(type.id());
                StreamCodec<? super B, T> codec = (StreamCodec<? super B, T>) findCodec(type.id());
                codec.encode(buf, (T) payload);
            }

            @Override
            public void encode(B buf, CustomPacketPayload value) {
                writeCap(buf, value.type(), value);
            }

            @Override
            public CustomPacketPayload decode(B buf) {
                Identifier id = buf.readIdentifier();
                return findCodec(id).decode(buf);
            }
        };
    }

    static <T extends CustomPacketPayload> Type<T> createType(String path) {
        return new Type<>(Identifier.withDefaultNamespace(path));
    }

    static <B extends FriendlyByteBuf, T extends CustomPacketPayload> StreamCodec<B, T> codec(
            StreamMemberEncoder<B, T> encoder, StreamDecoder<B, T> decoder) {
        return StreamCodec.ofMember(encoder, decoder);
    }

    record Type<T extends CustomPacketPayload>(Identifier id) {}

    record TypeAndCodec<B extends FriendlyByteBuf, T extends CustomPacketPayload>(
            Type<T> type, StreamCodec<B, T> codec) {}

    @FunctionalInterface
    interface FallbackProvider<B extends FriendlyByteBuf> {
        StreamCodec<B, ? extends CustomPacketPayload> create(Identifier id);
    }
}
