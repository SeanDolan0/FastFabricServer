// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.Optional;
import net.minecraft.resources.ResourceKey;
import net.minecraft.tags.TagKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.HolderGetter}.
 */
public interface HolderGetter<T> {
    Optional<Holder.Reference<T>> get(ResourceKey<T> key);

    default Optional<HolderSet.Named<T>> get(TagKey<T> tagKey) {
        return Optional.empty();
    }

    interface Provider {
        <T> Optional<? extends HolderGetter<T>> lookup(ResourceKey<? extends Registry<? extends T>> registryKey);
    }
}
