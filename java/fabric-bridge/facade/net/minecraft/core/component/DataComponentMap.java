// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.component;

import java.util.Collections;
import java.util.Iterator;
import java.util.Set;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.component.DataComponentMap}.
 */
public interface DataComponentMap extends Iterable<TypedDataComponent<?>> {
    DataComponentMap EMPTY = new DataComponentMap() {
        @Override
        public <T> T get(DataComponentType<? extends T> type) {
            return null;
        }

        @Override
        public Set<DataComponentType<?>> keySet() {
            return Collections.emptySet();
        }
    };

    <T> T get(DataComponentType<? extends T> type);

    Set<DataComponentType<?>> keySet();

    default <T> T getOrDefault(DataComponentType<? extends T> type, T defaultValue) {
        T val = get(type);
        return val == null ? defaultValue : val;
    }

    default boolean has(DataComponentType<?> type) {
        return get(type) != null;
    }

    default int size() {
        return keySet().size();
    }

    default boolean isEmpty() {
        return keySet().isEmpty();
    }

    @Override
    default Iterator<TypedDataComponent<?>> iterator() {
        return Collections.emptyIterator();
    }
}
