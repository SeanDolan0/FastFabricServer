// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.RecipeHolder}.
 */
public record RecipeHolder<T extends Recipe<?>>(ResourceKey<Recipe<?>> id, T value) {}
