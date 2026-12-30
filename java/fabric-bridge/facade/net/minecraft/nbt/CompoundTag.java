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

    public boolean isEmpty() {
        return tags.isEmpty();
    }

    public CompoundTag copy() {
        CompoundTag out = new CompoundTag();
        out.tags.putAll(this.tags);
        return out;
    }

    public boolean contains(String key) {
        return tags.containsKey(key);
    }

    public void putByteArray(String key, byte[] value) {
        tags.put(key, new ByteArrayTag(value == null ? new byte[0] : value.clone()));
    }

    public Optional<byte[]> getByteArray(String key) {
        return tags.get(key) instanceof ByteArrayTag b
                ? Optional.of(b.value().clone())
                : Optional.empty();
    }

    public void putLongArray(String key, long[] value) {
        tags.put(key, new LongArrayTag(value == null ? new long[0] : value.clone()));
    }

    public Optional<long[]> getLongArray(String key) {
        return tags.get(key) instanceof LongArrayTag l
                ? Optional.of(l.value().clone())
                : Optional.empty();
    }

    private record IntTag(int value) implements Tag {}

    private record ByteArrayTag(byte[] value) implements Tag {}

    private record LongArrayTag(long[] value) implements Tag {}
}
