// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.debug.DebugValueSource;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.Mob}.
 */
public class Mob extends LivingEntity {
    public Mob() {
        this(null, null);
    }

    public Mob(EntityType<?> type, Level level) {
        super(type, level);
    }

    @Override
    public void registerDebugValues(ServerLevel level, DebugValueSource.Registration registration) {
        super.registerDebugValues(level, registration);
    }

    public <T extends Mob> T convertTo(
            EntityType<T> entityType,
            ConversionParams params,
            EntitySpawnReason reason,
            ConversionParams.AfterConversion<T> afterConversion) {
        T created = null;
        if (level() instanceof ServerLevel sl && created != null) {
            if (afterConversion != null) {
                afterConversion.finalizeConversion(created);
            }
            sl.addFreshEntity(created);
        }
        return created;
    }
}
