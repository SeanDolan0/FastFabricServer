// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import net.minecraft.core.HolderLookup;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.Recipe}.
 */
public interface Recipe<T extends RecipeInput> {
    boolean matches(T input, Level level);

    ItemStack assemble(T input);

    RecipeSerializer<? extends Recipe<T>> getSerializer();

    RecipeType<? extends Recipe<T>> getType();

    default boolean isSpecial() {
        return false;
    }

    default boolean showNotification() {
        return true;
    }

    default String group() {
        return "";
    }

    default ItemStack assemble(T input, HolderLookup.Provider registries) {
        return assemble(input);
    }

    record CommonInfo(boolean showNotification) {
        public static final CommonInfo DEFAULT = new CommonInfo(true);
    }
}
