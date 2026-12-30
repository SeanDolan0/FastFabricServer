// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.portal;

import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.phys.Vec3;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.portal.TeleportTransition}.
 */
public record TeleportTransition(ServerLevel newLevel, Vec3 position, Vec3 deltaMovement, float yRot, float xRot) {}
