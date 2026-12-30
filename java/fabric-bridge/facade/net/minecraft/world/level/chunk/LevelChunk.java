// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.chunk;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.entity.BlockEntity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.chunk.LevelChunk}.
 */
public class LevelChunk extends ChunkAccess {
    private final Level level;
    private final Map<BlockPos, BlockEntity> blockEntities = new HashMap<>();

    public LevelChunk(Level level) {
        this.level = level;
    }

    public Level getLevel() {
        return level;
    }

    public void setBlockEntity(BlockEntity blockEntity) {
        BlockPos pos = new BlockPos(0, 0, 0);
        BlockEntity previousEntry = blockEntities.put(pos, blockEntity);
        if (previousEntry != null && previousEntry != blockEntity) {
            previousEntry.setRemoved();
        }
    }

    public BlockEntity getBlockEntity(BlockPos pos, EntityCreationType type) {
        BlockEntity existing = blockEntities.get(pos);
        if (existing == null && type == EntityCreationType.IMMEDIATE) {
            existing = createBlockEntity(pos);
        }
        if (existing != null && existing.isRemoved()) {
            blockEntities.remove(pos);
            return null;
        }
        return existing;
    }

    public void removeBlockEntity(BlockPos pos) {
        BlockEntity removeThis = blockEntities.remove(pos);
        if (removeThis != null) {
            removeThis.setRemoved();
        }
    }

    private BlockEntity createBlockEntity(BlockPos pos) {
        return null;
    }

    public enum EntityCreationType {
        IMMEDIATE,
        QUEUED,
        CHECK
    }
}
