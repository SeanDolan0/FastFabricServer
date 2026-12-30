// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.context;

import net.minecraft.core.BlockPos;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.BlockHitResult;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.context.UseOnContext}.
 */
public class UseOnContext {
    private final Level level;
    private final Player player;
    private final InteractionHand hand;
    private final ItemStack itemStack;
    private final BlockHitResult hitResult;

    public UseOnContext(Player player, InteractionHand hand, BlockHitResult hitResult) {
        this(player == null ? null : player.level(), player, hand, ItemStack.EMPTY, hitResult);
    }

    public UseOnContext(
            Level level,
            Player player,
            InteractionHand hand,
            ItemStack itemStack,
            BlockHitResult hitResult) {
        this.level = level;
        this.player = player;
        this.hand = hand;
        this.itemStack = itemStack;
        this.hitResult = hitResult;
    }

    public Level getLevel() {
        return level;
    }

    public Player getPlayer() {
        return player;
    }

    public InteractionHand getHand() {
        return hand;
    }

    public ItemStack getItemInHand() {
        return itemStack;
    }

    public BlockPos getClickedPos() {
        return hitResult == null ? new BlockPos(0, 0, 0) : hitResult.getBlockPos();
    }

    public BlockHitResult getHitResult() {
        return hitResult;
    }
}
