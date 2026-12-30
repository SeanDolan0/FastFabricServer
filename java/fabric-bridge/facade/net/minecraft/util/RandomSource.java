// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.RandomSource}.
 */
public interface RandomSource {
    int nextInt(int bound);

    default float nextFloat() {
        return 0.0f;
    }
}
