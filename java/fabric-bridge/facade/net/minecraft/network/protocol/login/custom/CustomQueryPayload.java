// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.login.custom;

import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.login.custom.CustomQueryPayload}.
 */
public interface CustomQueryPayload {
    Identifier id();

    void write(FriendlyByteBuf buf);
}
