// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

import net.minecraft.core.BlockPos;
import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.world.level.LevelAccessor;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.ParticleUtils}.
 */
public class ParticleUtils {
    private ParticleUtils() {}

    public static void spawnSmashAttackParticles(LevelAccessor level, BlockPos pos, int count) {
        new BlockParticleOption(null, new BlockState(new Block()));
    }
}
