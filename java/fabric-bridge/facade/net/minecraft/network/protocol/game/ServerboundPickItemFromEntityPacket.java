// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.game;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.game.ServerboundPickItemFromEntityPacket}.
 */
public record ServerboundPickItemFromEntityPacket(int id, boolean includeData) {}
