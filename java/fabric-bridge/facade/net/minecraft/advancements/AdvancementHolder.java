// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements;

import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.advancements.AdvancementHolder}.
 */
public record AdvancementHolder(Identifier id, Advancement value) {}
