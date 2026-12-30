// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.chunk.status;

import net.minecraft.server.level.ServerLevel;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.chunk.status.WorldGenContext}.
 */
public record WorldGenContext(ServerLevel level) {}
