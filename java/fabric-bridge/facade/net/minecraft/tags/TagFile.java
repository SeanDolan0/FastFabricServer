// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.tags;

import com.mojang.serialization.Codec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.tags.TagFile}.
 */
public record TagFile(List<TagEntry> entries, boolean replace) {
    public static final Codec<TagFile> CODEC = RecordCodecBuilder.create(instance -> instance.group(
                    TagEntry.CODEC.listOf().fieldOf("values").forGetter(TagFile::entries),
                    Codec.BOOL.optionalFieldOf("replace", false).forGetter(TagFile::replace))
            .apply(instance, TagFile::new));
}
