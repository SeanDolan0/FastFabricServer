// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import com.mojang.serialization.Lifecycle;
import it.unimi.dsi.fastutil.objects.ObjectArrayList;
import it.unimi.dsi.fastutil.objects.ObjectList;
import it.unimi.dsi.fastutil.objects.Reference2IntMap;
import it.unimi.dsi.fastutil.objects.Reference2IntOpenHashMap;
import java.util.AbstractMap;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Stream;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.MappedRegistry}.
 *
 * <p>Field names/types match {@code MappedRegistryMixin} and {@code MappedRegistryAccessor}.
 */
public class MappedRegistry<T> implements WritableRegistry<T> {
    private final ResourceKey<? extends Registry<T>> key;
    private final ObjectList<Holder.Reference<T>> byId = new ObjectArrayList<>();
    private final Reference2IntMap<T> toId = new Reference2IntOpenHashMap<>();
    private final Map<Identifier, Holder.Reference<T>> byLocation = new LinkedHashMap<>();
    private final Map<ResourceKey<T>, Holder.Reference<T>> byKey = new LinkedHashMap<>();
    private final Map<T, Holder.Reference<T>> byValue = new IdentityHashMap<>();
    private final Map<ResourceKey<T>, RegistrationInfo> registrationInfos = new IdentityHashMap<>();
    private final Lifecycle registryLifecycle;
    boolean frozen;

    public MappedRegistry(ResourceKey<? extends Registry<T>> key) {
        this(key, Lifecycle.stable(), false);
    }

    public MappedRegistry(ResourceKey<? extends Registry<T>> key, Lifecycle lifecycle) {
        this(key, lifecycle, false);
    }

    public MappedRegistry(
            ResourceKey<? extends Registry<T>> key, Lifecycle lifecycle, boolean hasIntrusiveHolders) {
        this.key = Objects.requireNonNull(key, "key");
        this.registryLifecycle = lifecycle;
        this.toId.defaultReturnValue(DEFAULT);
    }

    protected void validateWrite() {
        if (frozen) {
            throw new IllegalStateException("Registry is already frozen");
        }
    }

    @Override
    public Holder.Reference<T> register(ResourceKey<T> entryKey, T value, RegistrationInfo info) {
        validateWrite();
        Objects.requireNonNull(entryKey, "entryKey");
        Objects.requireNonNull(value, "value");
        if (byKey.containsKey(entryKey)) {
            throw new IllegalStateException("Duplicate registration for key " + entryKey);
        }
        Holder.Reference<T> ref = new Holder.Reference<>(entryKey, value);
        int id = byId.size();
        byId.add(ref);
        toId.put(value, id);
        byLocation.put(entryKey.identifier(), ref);
        byKey.put(entryKey, ref);
        byValue.put(value, ref);
        registrationInfos.put(entryKey, info == null ? RegistrationInfo.BUILT_IN : info);
        return ref;
    }

    @Override
    public ResourceKey<? extends Registry<T>> key() {
        return key;
    }

    @Override
    public Identifier getKey(T value) {
        Holder.Reference<T> ref = byValue.get(value);
        return ref == null ? null : ref.key().identifier();
    }

    @Override
    public Optional<ResourceKey<T>> getResourceKey(T value) {
        Holder.Reference<T> ref = byValue.get(value);
        return ref == null ? Optional.empty() : Optional.of(ref.key());
    }

    @Override
    public int getId(T value) {
        return toId.getInt(value);
    }

    @Override
    public T byId(int id) {
        return id >= 0 && id < byId.size() ? byId.get(id).value() : null;
    }

    @Override
    public T getValue(ResourceKey<T> entryKey) {
        Holder.Reference<T> ref = entryKey == null ? null : byKey.get(entryKey);
        return ref == null ? null : ref.value();
    }

    @Override
    public T getValue(Identifier id) {
        Holder.Reference<T> ref = id == null ? null : byLocation.get(id);
        return ref == null ? null : ref.value();
    }

    @Override
    public Optional<Holder.Reference<T>> get(Identifier id) {
        return Optional.ofNullable(id == null ? null : byLocation.get(id));
    }

    @Override
    public Optional<Holder.Reference<T>> get(ResourceKey<T> entryKey) {
        return Optional.ofNullable(entryKey == null ? null : byKey.get(entryKey));
    }

    @Override
    public Holder.Reference<T> getOrCreateHolderOrThrow(ResourceKey<T> entryKey) {
        Holder.Reference<T> existing = byKey.get(entryKey);
        if (existing != null) {
            return existing;
        }
        return Holder.Reference.createStandAlone(entryKey);
    }

    @Override
    public Optional<RegistrationInfo> registrationInfo(ResourceKey<T> entryKey) {
        return Optional.ofNullable(registrationInfos.get(entryKey));
    }

    @Override
    public Set<Identifier> keySet() {
        return Collections.unmodifiableSet(byLocation.keySet());
    }

    @Override
    public Set<Map.Entry<ResourceKey<T>, T>> entrySet() {
        Set<Map.Entry<ResourceKey<T>, T>> entries = new LinkedHashSet<>(byKey.size());
        for (Map.Entry<ResourceKey<T>, Holder.Reference<T>> e : byKey.entrySet()) {
            entries.add(new AbstractMap.SimpleImmutableEntry<>(e.getKey(), e.getValue().value()));
        }
        return Collections.unmodifiableSet(entries);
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

    @Override
    public boolean isEmpty() {
        return byKey.isEmpty();
    }

    public Lifecycle registryLifecycle() {
        return registryLifecycle;
    }

    @Override
    public Iterator<T> iterator() {
        return byId.stream().map(Holder.Reference::value).iterator();
    }

    @Override
    public int size() {
        return byKey.size();
    }

    @Override
    public Stream<Holder.Reference<T>> listElements() {
        return byId.stream();
    }

    @Override
    public String toString() {
        return "Registry[" + key + "]";
    }
}
