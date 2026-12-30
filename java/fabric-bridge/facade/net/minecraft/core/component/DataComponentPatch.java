// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.component;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import java.util.Collections;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.component.DataComponentPatch}.
 */
public final class DataComponentPatch {
    public static final DataComponentPatch EMPTY = new DataComponentPatch(Collections.emptyMap());
    public static final Codec<DataComponentPatch> CODEC = MapCodec.unit(EMPTY).codec();
    public static final StreamCodec<RegistryFriendlyByteBuf, DataComponentPatch> STREAM_CODEC =
            StreamCodec.unit(EMPTY);

    private final Map<DataComponentType<?>, Optional<?>> map;

    private DataComponentPatch(Map<DataComponentType<?>, Optional<?>> map) {
        this.map = map;
    }

    public boolean isEmpty() {
        return map.isEmpty();
    }

    public Set<Map.Entry<DataComponentType<?>, Optional<?>>> entrySet() {
        return map.entrySet();
    }
}
