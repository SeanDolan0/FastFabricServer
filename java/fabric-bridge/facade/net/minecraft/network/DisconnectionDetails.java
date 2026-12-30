// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import net.minecraft.network.chat.Component;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.DisconnectionDetails}.
 */
public record DisconnectionDetails(Component reason) {}
