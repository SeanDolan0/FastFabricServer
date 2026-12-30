// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.chunk.storage;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.chunk.storage.SerializableChunkData}.
 */
public class SerializableChunkData {
    private static final Logger LOGGER = LoggerFactory.getLogger(SerializableChunkData.class);

    private SerializableChunkData() {}

    @SuppressWarnings("unused")
    private static void lambda$unpackStructureReferences$0(Object a, Object b) {
        LOGGER.warn("Ignoring unknown structure reference {} at {}", a, b);
    }
}
