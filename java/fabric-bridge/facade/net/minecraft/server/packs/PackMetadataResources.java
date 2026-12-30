// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs;

import java.io.IOException;
import net.minecraft.server.packs.metadata.MetadataSectionType;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.PackMetadataResources}.
 */
public interface PackMetadataResources extends AutoCloseable {
    default <T> T getMetadataSection(MetadataSectionType<T> type) throws IOException {
        return null;
    }

    @Override
    default void close() {}
}
