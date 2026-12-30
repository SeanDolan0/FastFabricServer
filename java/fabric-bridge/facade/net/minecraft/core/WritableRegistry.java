// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.List;
import java.util.Map;
import net.minecraft.resources.ResourceKey;
import net.minecraft.tags.TagKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.WritableRegistry}.
 */
public interface WritableRegistry<T> extends Registry<T> {
    Holder.Reference<T> register(ResourceKey<T> key, T value, RegistrationInfo info);

    boolean isEmpty();

    default void bindTags(Map<TagKey<T>, List<Holder<T>>> tags) {}
}
