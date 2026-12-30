// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block;

import java.util.Optional;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.level.CollisionGetter;
import net.minecraft.world.level.block.state.properties.BooleanProperty;
import net.minecraft.world.phys.Vec3;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.AbstractBedBlock}.
 */
public abstract class AbstractBedBlock extends Block {
    public static final BooleanProperty OCCUPIED = BooleanProperty.create("occupied");

    protected AbstractBedBlock(String descriptionId) {
        super(descriptionId);
    }

    public static Optional<Vec3> findStandUpPosition(
            EntityType<?> entityType,
            CollisionGetter level,
            BlockPos pos,
            Direction bedDirection,
            float yRot) {
        return Optional.of(new Vec3(pos.getX() + 0.5, pos.getY() + 0.5625, pos.getZ() + 0.5));
    }
}
