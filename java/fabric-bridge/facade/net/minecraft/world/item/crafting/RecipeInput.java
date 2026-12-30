// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import net.minecraft.world.item.ItemStack;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.RecipeInput}.
 */
public interface RecipeInput {
    ItemStack getItem(int index);

    int size();

    default boolean isEmpty() {
        for (int i = 0; i < size(); i++) {
            if (!getItem(i).isEmpty()) {
                return false;
            }
        }
        return true;
    }
}
