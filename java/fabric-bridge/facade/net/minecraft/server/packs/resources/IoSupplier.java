// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.io.IOException;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.resources.IoSupplier}.
 */
@FunctionalInterface
public interface IoSupplier<T> {
    T get() throws IOException;
}
