// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.DevUtil}.
 */
public final class DevUtil {
    // Intentionally non-final so javac emits GETSTATIC for MixinExtras @Expression matching.
    public static boolean IS_RUNNING_IN_IDE = false;

    private DevUtil() {}
}
