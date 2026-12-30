// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity.monster.breeze;

import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.monster.Monster;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.entity.monster.breeze.Breeze}.
 */
public class Breeze extends Monster {
    public Breeze(EntityType<?> type, Level level) {
        super(type, level);
    }

    public Breeze emitJumpTrailParticles() {
        new BlockParticleOption(null, new BlockState(new Block()));
        return this;
    }

    public Breeze emitGroundParticles(int count) {
        new BlockParticleOption(null, new BlockState(new Block()));
        return this;
    }
}
