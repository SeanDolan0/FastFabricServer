// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.attribute;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.attribute.BedRule}.
 */
public record BedRule(boolean canSleep, boolean canSetSpawn, boolean explodes) {
    public static final BedRule CAN_SLEEP_WHEN_DARK = new BedRule(true, true, false);
}
