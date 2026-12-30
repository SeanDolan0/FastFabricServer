// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.login.custom;

import net.minecraft.network.FriendlyByteBuf;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.login.custom.CustomQueryAnswerPayload}.
 */
public interface CustomQueryAnswerPayload {
    void write(FriendlyByteBuf buf);
}
