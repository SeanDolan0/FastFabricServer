// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import com.mojang.serialization.DynamicOps;
import com.mojang.serialization.Keyable;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.tags.TagKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.Registry}.
 *
 * <p>{@code fabric-registry-sync-v0}'s classtweaker injects {@code FabricRegistry} onto this
 * interface at load time inside KnotClassLoader.
 */
public interface Registry<T> extends IdMap<T>, Keyable, HolderLookup.RegistryLookup<T> {
    ResourceKey<? extends Registry<T>> key();

    Identifier getKey(T value);

    Optional<ResourceKey<T>> getResourceKey(T value);

    T getValue(ResourceKey<T> key);

    T getValue(Identifier id);

    Optional<Holder.Reference<T>> get(Identifier id);

    Optional<Holder.Reference<T>> get(ResourceKey<T> key);

    Holder.Reference<T> getOrCreateHolderOrThrow(ResourceKey<T> key);

    Optional<RegistrationInfo> registrationInfo(ResourceKey<T> key);

    default Optional<T> getOptional(Identifier id) {
        return Optional.ofNullable(getValue(id));
    }

    default Optional<T> getOptional(ResourceKey<T> key) {
        return Optional.ofNullable(getValue(key));
    }

    default T getValueOrThrow(ResourceKey<T> key) {
        T value = getValue(key);
        if (value == null) {
            throw new IllegalStateException("Missing key in " + key() + ": " + key);
        }
        return value;
    }

    Set<Identifier> keySet();

    Set<Map.Entry<ResourceKey<T>, T>> entrySet();

    Set<ResourceKey<T>> registryKeySet();

    boolean containsKey(Identifier id);

    boolean containsKey(ResourceKey<T> key);

    Registry<T> freeze();

    default Stream<T> stream() {
        return StreamSupport.stream(spliterator(), false);
    }

    Stream<Holder.Reference<T>> listElements();

    @Override
    default Stream<ResourceKey<T>> listElementIds() {
        return registryKeySet().stream();
    }

    @Override
    default <U> Stream<U> keys(DynamicOps<U> ops) {
        return keySet().stream().map(id -> ops.createString(id.toString()));
    }

    static <T> T register(Registry<? super T> registry, String id, T value) {
        return register(registry, Identifier.parse(id), value);
    }

    static <V, T extends V> T register(Registry<V> registry, Identifier id, T value) {
        return register(registry, ResourceKey.create(registry.key(), id), value);
    }

    static <V, T extends V> T register(Registry<V> registry, ResourceKey<V> key, T value) {
        if (registry instanceof WritableRegistry<V> writable) {
            writable.register(key, value, RegistrationInfo.BUILT_IN);
            return value;
        }
        throw new UnsupportedOperationException("Registry is not writable: " + registry.key());
    }

    interface PendingTags<T> {
        default void apply() {}
    }
}
