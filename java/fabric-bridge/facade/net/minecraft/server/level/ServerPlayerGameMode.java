// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.network.protocol.game.ServerboundPlayerActionPacket;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.BlockHitResult;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.level.ServerPlayerGameMode}.
 */
public class ServerPlayerGameMode {
    protected ServerLevel level;
    protected final ServerPlayer player;

    public ServerPlayerGameMode(ServerPlayer player) {
        this.player = player;
        this.level = player == null ? null : player.level();
    }

    public void handleBlockBreakAction(
            BlockPos pos,
            ServerboundPlayerActionPacket.Action action,
            Direction direction,
            int maxBuildHeight,
            int sequence) {}

    public InteractionResult useItemOn(
            ServerPlayer player,
            Level level,
            ItemStack stack,
            InteractionHand hand,
            BlockHitResult hitResult) {
        return InteractionResult.PASS;
    }

    public InteractionResult useItem(
            ServerPlayer player, Level level, ItemStack stack, InteractionHand hand) {
        return InteractionResult.PASS;
    }

    public boolean destroyBlock(BlockPos pos) {
        BlockState state = new BlockState(new Block());
        BlockEntity blockEntity = null;
        BlockState adjustedState = state.getBlock().playerWillDestroy(level, pos, state, null);
        adjustedState.getBlock().destroy(null, pos, adjustedState);
        return blockEntity == null;
    }
}
