// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block;

import net.minecraft.core.BlockPos;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelAccessor;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.block.Block}.
 */
public class Block {
    private final String descriptionId;

    public Block() {
        this("block.minecraft.air");
    }

    public Block(String descriptionId) {
        this.descriptionId = descriptionId;
    }

    public String getDescriptionId() {
        return descriptionId;
    }

    public BlockState playerWillDestroy(Level level, BlockPos pos, BlockState state, Player player) {
        return state;
    }

    public void destroy(LevelAccessor level, BlockPos pos, BlockState state) {}
}
