// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.RecipeType}.
 */
public interface RecipeType<T extends Recipe<?>> {
    static <T extends Recipe<?>> RecipeType<T> simple(String name) {
        return new RecipeType<>() {
            @Override
            public String toString() {
                return name;
            }
        };
    }
}
