// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import com.mojang.serialization.MapCodec;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.item.crafting.RecipeSerializer}.
 */
public record RecipeSerializer<T extends Recipe<?>>(
        MapCodec<T> codec, StreamCodec<RegistryFriendlyByteBuf, T> streamCodec) {}
