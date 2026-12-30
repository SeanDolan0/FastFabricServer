// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

import net.minecraft.core.Holder;
import net.minecraft.core.component.DataComponentPatch;
import net.minecraft.world.item.Item;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.ItemStackTemplate}.
 */
public record ItemStackTemplate(Holder<Item> item, int count, DataComponentPatch components) {
    public ItemStackTemplate(Item item) {
        this(null, 1, DataComponentPatch.EMPTY);
    }

    public ItemStack create() {
        return item == null || !item.isBound() ? ItemStack.EMPTY : new ItemStack(item.value(), count);
    }
}
