// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.world.level.saveddata.SavedData;
import net.minecraft.world.level.saveddata.SavedDataType;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.SavedDataStorage}.
 */
public class SavedDataStorage {
    private final Map<SavedDataType<?>, SavedData> data = new HashMap<>();

    public SavedDataStorage() {}

    public <T extends SavedData> void set(SavedDataType<T> type, T value) {
        data.put(type, value);
    }

    @SuppressWarnings("unchecked")
    public <T extends SavedData> T get(SavedDataType<T> type) {
        return (T) data.get(type);
    }
}
