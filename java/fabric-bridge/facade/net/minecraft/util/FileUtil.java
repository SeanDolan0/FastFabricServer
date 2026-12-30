// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.FileUtil}.
 */
public final class FileUtil {
    private FileUtil() {}

    public static void validatePath(String... path) {
        if (path == null || path.length == 0) {
            throw new IllegalArgumentException("Empty path");
        }
        for (String segment : path) {
            if (segment == null || segment.isEmpty() || ".".equals(segment) || "..".equals(segment)) {
                throw new IllegalArgumentException("Invalid path segment: " + segment);
            }
        }
    }
}
