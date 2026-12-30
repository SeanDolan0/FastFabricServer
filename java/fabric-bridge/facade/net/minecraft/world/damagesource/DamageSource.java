// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.damagesource;

import net.minecraft.world.entity.Entity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.damagesource.DamageSource}.
 */
public class DamageSource {
    private final Entity causingEntity;

    public DamageSource() {
        this(null);
    }

    public DamageSource(Entity causingEntity) {
        this.causingEntity = causingEntity;
    }

    public Entity getEntity() {
        return causingEntity;
    }
}
