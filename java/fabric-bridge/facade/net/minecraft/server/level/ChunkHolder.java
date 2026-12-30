// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ChunkHolder}.
 */
public class ChunkHolder extends GenerationChunkHolder {
    private final LevelHeightAccessor levelHeightAccessor;
    private int oldTicketLevel;

    public ChunkHolder(ChunkPos pos, LevelHeightAccessor levelHeightAccessor) {
        super(pos);
        this.levelHeightAccessor = levelHeightAccessor;
    }

    public LevelHeightAccessor getLevelHeightAccessor() {
        return levelHeightAccessor;
    }

    public int getOldTicketLevel() {
        return oldTicketLevel;
    }

    public void addSaveDependency(CompletableFuture<?> future) {}

    public void updateFutures(ChunkMap chunkMap, Executor executor) {
        CompletableFuture<Void> done = CompletableFuture.completedFuture(null);
        // Ordinal 0: INACCESSIBLE -> FULL
        addSaveDependency(done);
        // Ordinal 1: FULL -> BLOCK_TICKING
        addSaveDependency(done);
        // Ordinal 2: BLOCK_TICKING -> ENTITY_TICKING
        addSaveDependency(done);
    }

    public void demoteFullChunk(ChunkMap chunkMap, FullChunkStatus status) {}
}
