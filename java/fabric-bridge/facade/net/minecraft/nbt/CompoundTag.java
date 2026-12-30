// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.nbt;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.nbt.CompoundTag}.
 */
public class CompoundTag implements Tag {
    private final Map<String, Tag> tags = new LinkedHashMap<>();

    public void put(String key, Tag value) {
        tags.put(key, value);
    }

    public void putInt(String key, int value) {
        tags.put(key, new IntTag(value));
    }

    public int getIntOr(String key, int fallback) {
        return tags.get(key) instanceof IntTag i ? i.value() : fallback;
    }

    public Optional<CompoundTag> getCompound(String key) {
        return tags.get(key) instanceof CompoundTag c ? Optional.of(c) : Optional.empty();
    }

    public Optional<ListTag> getList(String key) {
        return tags.get(key) instanceof ListTag l ? Optional.of(l) : Optional.empty();
    }

    public Set<String> keySet() {
        return tags.keySet();
    }

    private record IntTag(int value) implements Tag {}
}
