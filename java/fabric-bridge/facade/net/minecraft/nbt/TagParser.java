// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.nbt;

import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.nbt.TagParser}.
 */
public final class TagParser {
    public static final Codec<CompoundTag> LENIENT_CODEC = MapCodec.unit(new CompoundTag()).codec();

    private TagParser() {}

    public static CompoundTag parseCompoundFully(String input) throws CommandSyntaxException {
        return new CompoundTag();
    }
}
