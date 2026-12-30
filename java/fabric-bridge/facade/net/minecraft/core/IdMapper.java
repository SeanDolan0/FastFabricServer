// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import it.unimi.dsi.fastutil.objects.Reference2IntMap;
import it.unimi.dsi.fastutil.objects.Reference2IntOpenHashMap;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.IdMapper}.
 *
 * <p>Field names/types match {@code IdMapperMixin} {@code @Shadow} declarations.
 */
public class IdMapper<T> implements IdMap<T> {
    private int nextId;
    private final Reference2IntMap<T> tToId;
    private final List<T> idToT;

    public IdMapper() {
        this(64);
    }

    public IdMapper(int expectedSize) {
        this.tToId = new Reference2IntOpenHashMap<>(Math.max(16, expectedSize));
        this.tToId.defaultReturnValue(DEFAULT);
        this.idToT = new ArrayList<>(Math.max(16, expectedSize));
    }

    public void addMapping(T value, int id) {
        if (id < 0) {
            throw new IllegalArgumentException("Id must be non-negative: " + id);
        }
        tToId.put(value, id);
        while (idToT.size() <= id) {
            idToT.add(null);
        }
        idToT.set(id, value);
        if (nextId <= id) {
            nextId = id + 1;
        }
    }

    public void add(T value) {
        addMapping(value, nextId);
    }

    @Override
    public int getId(T value) {
        return tToId.getInt(value);
    }

    @Override
    public final T byId(int id) {
        return id >= 0 && id < idToT.size() ? idToT.get(id) : null;
    }

    public boolean contains(int id) {
        return byId(id) != null;
    }

    @Override
    public Iterator<T> iterator() {
        return idToT.stream().filter(Objects::nonNull).iterator();
    }

    @Override
    public int size() {
        return tToId.size();
    }
}
