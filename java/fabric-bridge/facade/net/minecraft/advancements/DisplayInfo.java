// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements;

import net.minecraft.network.chat.Component;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.advancements.DisplayInfo}.
 */
public record DisplayInfo(Component title, Component description) {}
