// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.component;

import com.mojang.serialization.Codec;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.world.item.component.CustomData;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.component.DataComponents}.
 */
public class DataComponents {
    public static final DataComponentType<CustomData> CUSTOM_DATA = new DataComponentType<>() {
        @Override
        public Codec<CustomData> codec() {
            return null;
        }

        @Override
        public StreamCodec<? super RegistryFriendlyByteBuf, CustomData> streamCodec() {
            return null;
        }
    };

    private DataComponents() {}
}
