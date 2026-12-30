// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.SharedConstants}.
 */
public final class SharedConstants {
    private static final WorldVersion CURRENT_VERSION = new WorldVersion.Simple("26.4.1");

    private SharedConstants() {}

    public static WorldVersion getCurrentVersion() {
        return CURRENT_VERSION;
    }
}
