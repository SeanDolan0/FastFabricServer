// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements;

import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.advancements.AdvancementRequirements}.
 */
public record AdvancementRequirements(List<List<String>> requirements) {
    public static final AdvancementRequirements EMPTY = new AdvancementRequirements(List.of());
}
