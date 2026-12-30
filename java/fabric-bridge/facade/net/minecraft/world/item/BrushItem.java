// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.world.entity.HumanoidArm;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.BrushItem}.
 */
public class BrushItem extends Item {
    public BrushItem() {
        super("item.minecraft.brush");
    }

    private void spawnDustParticles(
            Level level,
            BlockHitResult hitResult,
            BlockState state,
            Vec3 deltaMovement,
            HumanoidArm arm) {
        new BlockParticleOption(null, state);
    }
}
