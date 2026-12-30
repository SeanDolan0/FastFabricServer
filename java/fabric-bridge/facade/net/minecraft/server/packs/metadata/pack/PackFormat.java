// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.metadata.pack;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.metadata.pack.PackFormat}.
 */
public record PackFormat(int major, int minor) implements Comparable<PackFormat> {
    @Override
    public int compareTo(PackFormat other) {
        int cmp = Integer.compare(major, other.major);
        return cmp != 0 ? cmp : Integer.compare(minor, other.minor);
    }
}
