// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.ConversionParams}.
 */
public record ConversionParams(
        boolean keepEquipment, boolean preserveCanPickUpLoot, Object team) {
    @FunctionalInterface
    public interface AfterConversion<T extends Mob> {
        void finalizeConversion(T mob);
    }
}
