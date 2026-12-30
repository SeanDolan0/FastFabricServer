// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import net.minecraft.world.level.ChunkPos;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.GenerationChunkHolder}.
 */
public class GenerationChunkHolder {
    private final ChunkPos pos;

    public GenerationChunkHolder(ChunkPos pos) {
        this.pos = pos;
    }

    public ChunkPos getPos() {
        return pos;
    }
}
