// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import java.util.List;
import net.minecraft.world.item.ItemStack;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.CraftingInput}.
 */
public class CraftingInput implements RecipeInput {
    public static final CraftingInput EMPTY = new CraftingInput(0, 0, List.of());

    private final int width;
    private final int height;
    private final List<ItemStack> items;

    private CraftingInput(int width, int height, List<ItemStack> items) {
        this.width = width;
        this.height = height;
        this.items = List.copyOf(items);
    }

    public static CraftingInput of(int width, int height, List<ItemStack> items) {
        return new CraftingInput(width, height, items);
    }

    public int width() {
        return width;
    }

    public int height() {
        return height;
    }

    public List<ItemStack> items() {
        return items;
    }

    @Override
    public ItemStack getItem(int index) {
        return items.get(index);
    }

    @Override
    public int size() {
        return items.size();
    }
}
