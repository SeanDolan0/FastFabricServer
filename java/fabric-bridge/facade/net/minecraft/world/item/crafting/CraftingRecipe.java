// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.CraftingRecipe}.
 */
public interface CraftingRecipe extends Recipe<CraftingInput> {
    record CraftingBookInfo(Object category, String group) {}
}
