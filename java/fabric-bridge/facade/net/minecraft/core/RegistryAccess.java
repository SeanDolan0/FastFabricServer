// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.Optional;
import java.util.stream.Stream;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.RegistryAccess}.
 */
public interface RegistryAccess {
    default Stream<RegistryEntry<?>> registries() {
        return Stream.empty();
    }

    default Stream<ResourceKey<? extends Registry<?>>> listRegistries() {
        return Stream.empty();
    }

    default <E> Optional<Registry<E>> lookup(
            ResourceKey<? extends Registry<? extends E>> key) {
        return Optional.empty();
    }

    @SuppressWarnings("unchecked")
    default <E> Registry<E> lookupOrThrow(ResourceKey<? extends Registry<? extends E>> key) {
        return lookup(key).orElseGet(() -> new MappedRegistry<>((ResourceKey<? extends Registry<E>>) key));
    }

    interface Frozen extends RegistryAccess {}

    class ImmutableRegistryAccess implements Frozen {
        public ImmutableRegistryAccess() {}
    }

    record RegistryEntry<T>(ResourceKey<? extends Registry<T>> key, Registry<T> value) {}

    static Frozen empty() {
        return new ImmutableRegistryAccess();
    }
}
