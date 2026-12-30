// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import net.minecraft.core.HolderLookup;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.RecipeManager}.
 */
public class RecipeManager implements RecipeAccess {
    private final HolderLookup.Provider registries;
    private RecipeMap recipes = RecipeMap.EMPTY;

    public RecipeManager(HolderLookup.Provider registries) {
        this.registries = registries;
    }

    public HolderLookup.Provider registries() {
        return registries;
    }

    public RecipeMap recipes() {
        return recipes;
    }

    public void setRecipes(RecipeMap recipes) {
        this.recipes = recipes == null ? RecipeMap.EMPTY : recipes;
    }
}
