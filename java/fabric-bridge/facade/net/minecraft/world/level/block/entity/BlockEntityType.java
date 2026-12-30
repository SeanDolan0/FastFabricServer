// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.entity;

import java.util.Collections;
import java.util.Set;
import net.minecraft.world.level.block.Block;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.block.entity.BlockEntityType}.
 *
 * <p>Field name {@code validBlocks} matches {@code fabric-api-lookup-api-v1}'s
 * {@code BlockEntityTypeAccessor}.
 */
public class BlockEntityType<T extends BlockEntity> {
    private final Set<Block> validBlocks;

    public BlockEntityType() {
        this(Set.of());
    }

    public BlockEntityType(Set<Block> validBlocks) {
        this.validBlocks = validBlocks == null ? Set.of() : Collections.unmodifiableSet(validBlocks);
    }

    public boolean isValid(Block block) {
        return validBlocks.contains(block);
    }
}
