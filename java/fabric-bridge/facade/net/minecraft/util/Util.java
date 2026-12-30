// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

import java.util.List;
import java.util.UUID;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.Util}.
 */
public class Util {
    public static final UUID NIL_UUID = new UUID(0L, 0L);

    private Util() {}

    public static void startTimerHackThread() {}

    public static <T> T getRandom(List<T> list, RandomSource random) {
        return list.isEmpty() ? null : list.get(random == null ? 0 : random.nextInt(list.size()));
    }
}
