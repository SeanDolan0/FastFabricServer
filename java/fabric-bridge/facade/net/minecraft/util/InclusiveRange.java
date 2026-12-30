// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.InclusiveRange}.
 */
public record InclusiveRange<T extends Comparable<T>>(T minInclusive, T maxInclusive) {
    public boolean isValueInRange(T value) {
        return value.compareTo(minInclusive) >= 0 && value.compareTo(maxInclusive) <= 0;
    }
}
