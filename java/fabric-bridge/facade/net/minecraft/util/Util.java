// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

import java.util.UUID;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.Util}.
 */
public class Util {
    public static final UUID NIL_UUID = new UUID(0L, 0L);

    private Util() {}

    public static void startTimerHackThread() {}
}
