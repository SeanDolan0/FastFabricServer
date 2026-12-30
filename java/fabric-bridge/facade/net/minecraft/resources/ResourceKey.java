// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import com.mojang.serialization.Codec;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import net.minecraft.core.Registry;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.ResourceKey}.
 */
public class ResourceKey<T> {
    private static final Identifier ROOT_REGISTRY = Identifier.withDefaultNamespace("root");
    private static final ConcurrentMap<InternKey, ResourceKey<?>> VALUES = new ConcurrentHashMap<>();

    private final Identifier registryName;
    private final Identifier identifier;

    private ResourceKey(Identifier registryName, Identifier identifier) {
        this.registryName = registryName;
        this.identifier = identifier;
    }

    public static <T> Codec<ResourceKey<T>> codec(ResourceKey<? extends Registry<T>> registryKey) {
        return Identifier.CODEC.xmap(id -> create(registryKey, id), ResourceKey::identifier);
    }

    public static <T> ResourceKey<T> create(
            ResourceKey<? extends Registry<? extends T>> registryKey, Identifier identifier) {
        Objects.requireNonNull(registryKey, "registryKey");
        Objects.requireNonNull(identifier, "identifier");
        return createInternal(registryKey.identifier, identifier);
    }

    public static <T> ResourceKey<Registry<T>> createRegistryKey(Identifier identifier) {
        Objects.requireNonNull(identifier, "identifier");
        return createInternal(ROOT_REGISTRY, identifier);
    }

    public static <T> ResourceKey<Registry<T>> createRegistryKey(Identifier registryName, Identifier identifier) {
        Objects.requireNonNull(registryName, "registryName");
        Objects.requireNonNull(identifier, "identifier");
        return createInternal(registryName, identifier);
    }

    @SuppressWarnings("unchecked")
    private static <T> ResourceKey<T> createInternal(Identifier registryName, Identifier identifier) {
        InternKey key = new InternKey(registryName, identifier);
        return (ResourceKey<T>) VALUES.computeIfAbsent(key, k -> new ResourceKey<>(k.registry, k.id));
    }

    public Identifier identifier() {
        return identifier;
    }

    public Identifier registry() {
        return registryName;
    }

    public ResourceKey<Registry<T>> registryKey() {
        return createRegistryKey(registryName);
    }

    public boolean isFor(ResourceKey<? extends Registry<?>> registryKey) {
        return registryKey != null && registryName.equals(registryKey.identifier);
    }

    @SuppressWarnings("unchecked")
    public <E> Optional<ResourceKey<E>> cast(ResourceKey<? extends Registry<E>> registryKey) {
        return isFor(registryKey) ? Optional.of((ResourceKey<E>) this) : Optional.empty();
    }

    @Override
    public String toString() {
        return "ResourceKey[" + registryName + " / " + identifier + "]";
    }

    private record InternKey(Identifier registry, Identifier id) {}
}
