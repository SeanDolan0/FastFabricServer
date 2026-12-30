// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.Optional;
import java.util.stream.Stream;
import net.minecraft.resources.ResourceKey;
import net.minecraft.tags.TagKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.HolderLookup}.
 */
public interface HolderLookup<T> extends HolderGetter<T> {
    interface RegistryLookup<T> extends HolderLookup<T> {
        ResourceKey<? extends Registry<? extends T>> key();

        Stream<ResourceKey<T>> listElementIds();

        interface Delegate<T> extends RegistryLookup<T> {
            RegistryLookup<T> parent();

            @Override
            default ResourceKey<? extends Registry<? extends T>> key() {
                return parent().key();
            }

            @Override
            default Optional<Holder.Reference<T>> get(ResourceKey<T> key) {
                return parent().get(key);
            }

            @Override
            default Optional<HolderSet.Named<T>> get(TagKey<T> tagKey) {
                return parent().get(tagKey);
            }

            @Override
            default Stream<ResourceKey<T>> listElementIds() {
                return parent().listElementIds();
            }
        }
    }

    interface Provider {
        <T> Optional<RegistryLookup<T>> lookup(ResourceKey<? extends Registry<? extends T>> key);
    }
}
