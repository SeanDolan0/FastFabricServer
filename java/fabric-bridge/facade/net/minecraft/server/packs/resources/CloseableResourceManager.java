// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.CloseableResourceManager}.
 */
public interface CloseableResourceManager extends ResourceManager, AutoCloseable {
    @Override
    void close();
}
