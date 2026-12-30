// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.game;

import net.minecraft.world.InteractionHand;
import net.minecraft.world.phys.Vec3;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.game.ServerboundInteractPacket}.
 */
public record ServerboundInteractPacket(
        int entityId, InteractionHand hand, Vec3 location, boolean usingSecondaryAction) {}
