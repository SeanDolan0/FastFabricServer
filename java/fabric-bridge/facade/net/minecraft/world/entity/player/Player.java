// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity.player;

import com.mojang.datafixers.util.Either;
import net.minecraft.core.BlockPos;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.util.Unit;
import net.minecraft.world.attribute.BedRule;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.AbstractBedBlock;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.player.Player}.
 */
public class Player extends LivingEntity {
    public Player() {
        super();
    }

    public Player(Level level) {
        super(null, level);
    }

    public PermissionSet permissions() {
        return PermissionSet.NO_PERMISSIONS;
    }

    public void attack(Entity target) {}

    public Either<BedSleepingProblem, Unit> startSleepInBed(
            AbstractBedBlock bed, BlockState state, BedRule rule, BlockPos pos) {
        return Either.right(Unit.INSTANCE);
    }

    public boolean isSleepingLongEnough() {
        return false;
    }

    public enum BedSleepingProblem {
        NOT_POSSIBLE_HERE,
        NOT_POSSIBLE_NOW,
        TOO_FAR_AWAY,
        OBSTRUCTED,
        OTHER_PROBLEM,
        NOT_SAFE
    }
}
