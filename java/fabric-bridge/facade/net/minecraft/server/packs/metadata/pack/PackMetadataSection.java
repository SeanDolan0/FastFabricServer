// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.metadata.pack;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import net.minecraft.network.chat.Component;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.metadata.MetadataSectionType;
import net.minecraft.util.InclusiveRange;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.metadata.pack.PackMetadataSection}.
 */
public record PackMetadataSection(Component description, InclusiveRange<PackFormat> supportedFormats) {
    private static final Codec<PackMetadataSection> CODEC = MapCodec.unit(
            new PackMetadataSection(
                    Component.empty(),
                    new InclusiveRange<>(new PackFormat(0, 0), new PackFormat(999, 0))))
            .codec();
    public static final MetadataSectionType<PackMetadataSection> SERVER_TYPE =
            new MetadataSectionType<>("pack", CODEC);
    public static final MetadataSectionType<PackMetadataSection> CLIENT_TYPE =
            new MetadataSectionType<>("pack", CODEC);

    static Codec<PackMetadataSection> codecForPackType(PackType packType) {
        return CODEC;
    }
}
