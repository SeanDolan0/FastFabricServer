// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.state;

import net.minecraft.core.BlockPos;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.phys.BlockHitResult;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.state.BlockBehaviour}.
 */
public abstract class BlockBehaviour {
    public abstract static class BlockStateBase {
        private final Block owner;

        protected BlockStateBase(Block owner) {
            this.owner = owner;
        }

        public Block getBlock() {
            return owner;
        }

        protected abstract BlockState asState();

        public InteractionResult useItemOn(
                ItemStack stack,
                Level level,
                Player player,
                InteractionHand hand,
                BlockHitResult hitResult) {
            return InteractionResult.PASS;
        }

        public InteractionResult useWithoutItem(
                Level level, Player player, BlockHitResult hitResult) {
            return InteractionResult.PASS;
        }

        public ItemStack getCloneItemStack(LevelReader level, BlockPos pos, boolean includeData) {
            return ItemStack.EMPTY;
        }
    }
}
