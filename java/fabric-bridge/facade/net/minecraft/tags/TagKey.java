// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.tags;

import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import net.minecraft.core.Registry;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.tags.TagKey}.
 *
 * <p>{@code fabric-convention-tags-v2}'s classtweaker injects {@code FabricTagKey} onto this
 * class at load time inside KnotClassLoader.
 */
public final class TagKey<T> {
    private static final ConcurrentMap<InternKey, TagKey<?>> VALUES = new ConcurrentHashMap<>();

    private final ResourceKey<? extends Registry<T>> registry;
    private final Identifier location;

    private TagKey(ResourceKey<? extends Registry<T>> registry, Identifier location) {
        this.registry = Objects.requireNonNull(registry, "registry");
        this.location = Objects.requireNonNull(location, "location");
    }

    @SuppressWarnings("unchecked")
    public static <T> TagKey<T> create(
            ResourceKey<? extends Registry<T>> registry, Identifier location) {
        Objects.requireNonNull(registry, "registry");
        Objects.requireNonNull(location, "location");
        InternKey key = new InternKey(registry.identifier(), location);
        return (TagKey<T>) VALUES.computeIfAbsent(key, k -> new TagKey<>(registry, location));
    }

    public ResourceKey<? extends Registry<T>> registry() {
        return registry;
    }

    public Identifier location() {
        return location;
    }

    public boolean isFor(ResourceKey<? extends Registry<?>> otherRegistry) {
        return otherRegistry != null && registry.identifier().equals(otherRegistry.identifier());
    }

    @SuppressWarnings("unchecked")
    public <E> Optional<TagKey<E>> cast(ResourceKey<? extends Registry<E>> otherRegistry) {
        return isFor(otherRegistry) ? Optional.of((TagKey<E>) this) : Optional.empty();
    }

    @Override
    public String toString() {
        return "TagKey[" + registry.identifier() + " / " + location + "]";
    }

    private record InternKey(Identifier registry, Identifier location) {}
}
