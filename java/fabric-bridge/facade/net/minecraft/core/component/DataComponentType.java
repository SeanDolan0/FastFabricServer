// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.component;

import com.mojang.serialization.Codec;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.component.DataComponentType}.
 */
public interface DataComponentType<T> {
    Codec<T> codec();

    StreamCodec<? super RegistryFriendlyByteBuf, T> streamCodec();
}
