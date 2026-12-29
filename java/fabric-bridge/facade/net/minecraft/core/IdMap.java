// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.IdMap}.
 */
public interface IdMap<T> extends Iterable<T> {
    int DEFAULT = -1;

    int getId(T value);

    T byId(int id);

    default T byIdOrThrow(int id) {
        T value = byId(id);
        if (value == null) {
            throw new IllegalArgumentException("No value with id " + id);
        }
        return value;
    }

    default int getIdOrThrow(T value) {
        int id = getId(value);
        if (id == DEFAULT) {
            throw new IllegalArgumentException("No id for value " + value);
        }
        return id;
    }

    int size();
}
