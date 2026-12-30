// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.nbt;

import java.util.AbstractList;
import java.util.ArrayList;
import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.nbt.ListTag}.
 */
public class ListTag extends AbstractList<Tag> implements Tag {
    private final List<Tag> list = new ArrayList<>();

    @Override
    public Tag get(int index) {
        return list.get(index);
    }

    @Override
    public int size() {
        return list.size();
    }

    @Override
    public boolean add(Tag tag) {
        return list.add(tag);
    }
}
