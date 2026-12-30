// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

import io.netty.buffer.ByteBuf;
import io.netty.handler.codec.DecoderException;
import io.netty.handler.codec.EncoderException;
import it.unimi.dsi.fastutil.objects.Object2IntMap;
import it.unimi.dsi.fastutil.objects.Object2IntOpenHashMap;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import net.minecraft.network.VarInt;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.codec.IdDispatchCodec}.
 */
public class IdDispatchCodec<B extends ByteBuf, V, T> implements StreamCodec<B, V> {
    private static final int UNKNOWN_TYPE = -1;

    private final Function<V, ? extends T> typeGetter;
    private final List<Entry<B, V, T>> byId;
    private final Object2IntMap<T> toId;

    private IdDispatchCodec(
            Function<V, ? extends T> typeGetter,
            List<Entry<B, V, T>> byId,
            Object2IntMap<T> toId) {
        this.typeGetter = typeGetter;
        this.byId = byId;
        this.toId = toId;
    }

    @Override
    public V decode(B buf) {
        int id = VarInt.read(buf);
        if (id < 0 || id >= byId.size()) {
            throw new DecoderException("Received unknown packet id " + id);
        }
        Entry<B, V, T> entry = byId.get(id);
        try {
            return entry.serializer().decode(buf);
        } catch (Exception e) {
            throw new DecoderException("Failed to decode packet '" + entry.type() + "'", e);
        }
    }

    @Override
    public void encode(B buf, V value) {
        T type = typeGetter.apply(value);
        int id = toId.getOrDefault(type, UNKNOWN_TYPE);
        if (id == UNKNOWN_TYPE) {
            throw new EncoderException("Sending unknown packet '" + type + "'");
        }
        VarInt.write(buf, id);
        Entry<B, V, T> entry = byId.get(id);
        try {
            @SuppressWarnings("unchecked")
            StreamCodec<? super B, V> codec = (StreamCodec<? super B, V>) entry.serializer();
            codec.encode(buf, value);
        } catch (Exception e) {
            throw new EncoderException("Failed to encode packet '" + type + "'", e);
        }
    }

    public static <B extends ByteBuf, V, T> Builder<B, V, T> builder(
            Function<V, ? extends T> typeGetter) {
        return new Builder<>(typeGetter);
    }

    record Entry<B, V, T>(StreamCodec<? super B, ? extends V> serializer, T type) {}

    public static final class Builder<B extends ByteBuf, V, T> {
        private final Function<V, ? extends T> typeGetter;
        private final List<Entry<B, V, T>> entries = new ArrayList<>();

        private Builder(Function<V, ? extends T> typeGetter) {
            this.typeGetter = typeGetter;
        }

        public Builder<B, V, T> add(T type, StreamCodec<? super B, ? extends V> serializer) {
            entries.add(new Entry<>(serializer, type));
            return this;
        }

        public IdDispatchCodec<B, V, T> build() {
            Object2IntMap<T> map = new Object2IntOpenHashMap<>(entries.size());
            map.defaultReturnValue(UNKNOWN_TYPE);
            for (int i = 0; i < entries.size(); i++) {
                map.put(entries.get(i).type(), i);
            }
            return new IdDispatchCodec<>(typeGetter, List.copyOf(entries), map);
        }
    }
}
