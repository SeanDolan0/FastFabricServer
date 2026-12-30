// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.chunk.status;

import net.minecraft.server.level.GenerationChunkHolder;
import net.minecraft.world.level.chunk.ChunkAccess;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.chunk.status.ChunkStatusTasks}.
 */
public class ChunkStatusTasks {
    private ChunkStatusTasks() {}

    @SuppressWarnings("unused")
    private static ChunkAccess lambda$full$0(
            ChunkAccess chunk, WorldGenContext context, GenerationChunkHolder holder) {
        return chunk;
    }
}
