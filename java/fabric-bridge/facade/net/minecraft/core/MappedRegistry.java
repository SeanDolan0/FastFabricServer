// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.MappedRegistry}.
 *
 * <p>Provides deterministic raw-id bijection compatible with Fabric's registry sync model.
 */
public class MappedRegistry<T> implements Registry<T> {
    private final ResourceKey<? extends Registry<T>> key;
    private final IdMapper<T> idMapper = new IdMapper<>();
    private final Map<Identifier, ResourceKey<T>> byLocation = new LinkedHashMap<>();
    private final Map<ResourceKey<T>, T> byKey = new LinkedHashMap<>();
    private final Map<T, ResourceKey<T>> toKey = new IdentityHashMap<>();
    boolean frozen;

    public MappedRegistry(ResourceKey<? extends Registry<T>> key) {
        this.key = Objects.requireNonNull(key, "key");
    }

    public T register(ResourceKey<T> entryKey, T value) {
        if (frozen) {
            throw new IllegalStateException("Registry is already frozen (trying to add key " + entryKey + ")");
        }
        Objects.requireNonNull(entryKey, "entryKey");
        Objects.requireNonNull(value, "value");
        Identifier id = entryKey.identifier();
        if (byKey.containsKey(entryKey)) {
            throw new IllegalStateException("Duplicate registration for key " + entryKey);
        }
        byLocation.put(id, entryKey);
        byKey.put(entryKey, value);
        toKey.put(value, entryKey);
        idMapper.add(value);
        return value;
    }

    @Override
    public ResourceKey<? extends Registry<T>> key() {
        return key;
    }

    @Override
    public Identifier getKey(T value) {
        ResourceKey<T> rk = toKey.get(value);
        return rk == null ? null : rk.identifier();
    }

    @Override
    public Optional<ResourceKey<T>> getResourceKey(T value) {
        return Optional.ofNullable(toKey.get(value));
    }

    @Override
    public int getId(T value) {
        return idMapper.getId(value);
    }

    @Override
    public T byId(int id) {
        return idMapper.byId(id);
    }

    @Override
    public T getValue(ResourceKey<T> entryKey) {
        return entryKey == null ? null : byKey.get(entryKey);
    }

    @Override
    public T getValue(Identifier id) {
        if (id == null) {
            return null;
        }
        ResourceKey<T> rk = byLocation.get(id);
        return rk == null ? null : byKey.get(rk);
    }

    @Override
    public Set<Identifier> keySet() {
        return Collections.unmodifiableSet(byLocation.keySet());
    }

    @Override
    public Set<Map.Entry<ResourceKey<T>, T>> entrySet() {
        return Collections.unmodifiableSet(byKey.entrySet());
    }

    @Override
    public Set<ResourceKey<T>> registryKeySet() {
        return Collections.unmodifiableSet(byKey.keySet());
    }

    @Override
    public boolean containsKey(Identifier id) {
        return id != null && byLocation.containsKey(id);
    }

    @Override
    public boolean containsKey(ResourceKey<T> entryKey) {
        return entryKey != null && byKey.containsKey(entryKey);
    }

    @Override
    public Registry<T> freeze() {
        this.frozen = true;
        return this;
    }

    public boolean isFrozen() {
        return frozen;
    }

    @Override
    public Iterator<T> iterator() {
        return idMapper.iterator();
    }

    @Override
    public int size() {
        return byKey.size();
    }
}
