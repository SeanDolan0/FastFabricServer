// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity.monster.warden;

import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.monster.Monster;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.gameevent.vibrations.VibrationSystem;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.entity.monster.warden.Warden}.
 */
public class Warden extends Monster implements VibrationSystem {
    public Warden(EntityType<?> type, Level level) {
        super(type, level);
    }

    private void clientDiggingParticles() {
        new BlockParticleOption(null, new BlockState(new Block()));
    }
}
