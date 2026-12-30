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

    default <E> Optional<? extends HolderLookup.RegistryLookup<E>> lookup(
            ResourceKey<? extends Registry<? extends E>> key) {
        return Optional.empty();
    }

    interface Frozen extends RegistryAccess {}

    record RegistryEntry<T>(ResourceKey<? extends Registry<T>> key, Registry<T> value) {}

    static Frozen empty() {
        return new Frozen() {};
    }
}
