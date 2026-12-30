// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol;

import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.protocol.PacketType}.
 */
public record PacketType<T extends Packet<?>>(PacketFlow flow, Identifier id) {}
