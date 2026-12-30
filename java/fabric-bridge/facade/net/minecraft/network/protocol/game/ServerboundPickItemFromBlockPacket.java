// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.game;

import net.minecraft.core.BlockPos;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.game.ServerboundPickItemFromBlockPacket}.
 */
public record ServerboundPickItemFromBlockPacket(BlockPos pos, boolean includeData) {}
