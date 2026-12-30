// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

import com.mojang.datafixers.util.Pair;
import com.mojang.serialization.Codec;
import com.mojang.serialization.DataResult;
import com.mojang.serialization.DynamicOps;
import java.util.HashMap;
import java.util.Map;
import java.util.function.Function;
import java.util.function.Supplier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.StringRepresentable}.
 */
public interface StringRepresentable {
    int PRE_BUILT_MAP_THRESHOLD = 16;

    String getSerializedName();

    static <E extends Enum<E> & StringRepresentable> EnumCodec<E> fromEnum(Supplier<E[]> valuesSupplier) {
        return fromEnumWithMapping(valuesSupplier, Function.identity());
    }

    static <E extends Enum<E> & StringRepresentable> EnumCodec<E> fromEnumWithMapping(
            Supplier<E[]> valuesSupplier, Function<String, String> nameMapper) {
        E[] values = valuesSupplier.get();
        Function<String, E> lookup = createNameLookup(values, v -> nameMapper.apply(v.getSerializedName()));
        return new EnumCodec<>(values, lookup);
    }

    static <T extends StringRepresentable> Function<String, T> createNameLookup(T[] values) {
        return createNameLookup(values, StringRepresentable::getSerializedName);
    }

    static <T> Function<String, T> createNameLookup(T[] values, Function<T, String> nameExtractor) {
        if (values.length > PRE_BUILT_MAP_THRESHOLD) {
            Map<String, T> map = new HashMap<>(values.length);
            for (T v : values) {
                map.put(nameExtractor.apply(v), v);
            }
            return map::get;
        }
        return name -> {
            for (T v : values) {
                if (nameExtractor.apply(v).equals(name)) {
                    return v;
                }
            }
            return null;
        };
    }

    class EnumCodec<E extends Enum<E> & StringRepresentable> implements Codec<E> {
        private final Function<String, E> resolver;

        public EnumCodec(E[] values, Function<String, E> resolver) {
            this.resolver = resolver;
        }

        public E byName(String name) {
            return resolver.apply(name);
        }

        public E byName(String name, E fallback) {
            E found = resolver.apply(name);
            return found != null ? found : fallback;
        }

        public E byName(String name, Supplier<? extends E> fallback) {
            E found = resolver.apply(name);
            return found != null ? found : fallback.get();
        }

        @Override
        public <T> DataResult<Pair<E, T>> decode(DynamicOps<T> ops, T input) {
            return ops.getStringValue(input).flatMap(name -> {
                E value = resolver.apply(name);
                if (value == null) {
                    return DataResult.error(() -> "Unknown enum value: " + name);
                }
                return DataResult.success(Pair.of(value, ops.empty()));
            });
        }

        @Override
        public <T> DataResult<T> encode(E input, DynamicOps<T> ops, T prefix) {
            return ops.mergeToPrimitive(prefix, ops.createString(input.getSerializedName()));
        }
    }
}
