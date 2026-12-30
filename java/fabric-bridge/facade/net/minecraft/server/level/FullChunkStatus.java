// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.FullChunkStatus}.
 */
public enum FullChunkStatus {
    INACCESSIBLE,
    FULL,
    BLOCK_TICKING,
    ENTITY_TICKING
}
