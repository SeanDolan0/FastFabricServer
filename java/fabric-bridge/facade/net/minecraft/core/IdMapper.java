// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.IdMapper}.
 */
public class IdMapper<T> implements IdMap<T> {
    private final Map<T, Integer> toId;
    private final List<T> toValue;
    private int nextId;

    public IdMapper() {
        this(64);
    }

    public IdMapper(int expectedSize) {
        this.toId = new IdentityHashMap<>(Math.max(16, expectedSize));
        this.toValue = new ArrayList<>(Math.max(16, expectedSize));
    }

    public void addMapping(T value, int id) {
        if (id < 0) {
            throw new IllegalArgumentException("Id must be non-negative: " + id);
        }
        toId.put(value, id);
        while (toValue.size() <= id) {
            toValue.add(null);
        }
        toValue.set(id, value);
        if (nextId <= id) {
            nextId = id + 1;
        }
    }

    public void add(T value) {
        addMapping(value, nextId);
    }

    @Override
    public int getId(T value) {
        Integer id = toId.get(value);
        return id == null ? DEFAULT : id;
    }

    @Override
    public final T byId(int id) {
        return id >= 0 && id < toValue.size() ? toValue.get(id) : null;
    }

    public boolean contains(int id) {
        return byId(id) != null;
    }

    @Override
    public Iterator<T> iterator() {
        return toValue.stream().filter(Objects::nonNull).iterator();
    }

    @Override
    public int size() {
        return toId.size();
    }
}
