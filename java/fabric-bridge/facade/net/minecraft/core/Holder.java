// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.Holder}.
 */
public interface Holder<T> {
    T value();

    boolean isBound();

    class Reference<T> implements Holder<T> {
        private final ResourceKey<T> key;
        private T value;

        public Reference(ResourceKey<T> key, T value) {
            this.key = key;
            this.value = value;
        }

        public static <T> Reference<T> createStandAlone(ResourceKey<T> key) {
            return new Reference<>(key, null);
        }

        public ResourceKey<T> key() {
            return key;
        }

        @Override
        public T value() {
            return value;
        }

        @Override
        public boolean isBound() {
            return value != null;
        }

        void bindValue(T value) {
            this.value = value;
        }
    }
}
