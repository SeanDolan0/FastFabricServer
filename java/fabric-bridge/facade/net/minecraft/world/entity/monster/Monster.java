// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity.monster;

import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.monster.Monster}.
 */
public abstract class Monster extends Mob {
    protected Monster(EntityType<?> type, Level level) {
        super(type, level);
    }
}
