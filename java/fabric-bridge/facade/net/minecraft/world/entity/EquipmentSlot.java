// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.EquipmentSlot}.
 */
public enum EquipmentSlot {
    MAINHAND,
    OFFHAND,
    FEET,
    LEGS,
    CHEST,
    HEAD;

    public static final List<EquipmentSlot> VALUES = List.of(values());
}
