// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.Optional;
import net.minecraft.server.packs.metadata.MetadataSectionType;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.ResourceMetadata}.
 */
public interface ResourceMetadata {
    ResourceMetadata EMPTY = new ResourceMetadata() {
        @Override
        public <T> Optional<T> getSection(MetadataSectionType<T> type) {
            return Optional.empty();
        }
    };

    <T> Optional<T> getSection(MetadataSectionType<T> type);
}
