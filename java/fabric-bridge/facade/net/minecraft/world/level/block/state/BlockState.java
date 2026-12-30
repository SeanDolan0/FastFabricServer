// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.state;

import net.minecraft.world.level.block.Block;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.state.BlockState}.
 */
public class BlockState extends BlockBehaviour.BlockStateBase {
    public BlockState(Block owner) {
        super(owner);
    }

    @Override
    protected BlockState asState() {
        return this;
    }
}
