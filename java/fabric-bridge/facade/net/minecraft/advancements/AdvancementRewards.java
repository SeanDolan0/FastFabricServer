// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements;

import java.util.List;
import java.util.Optional;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.advancements.AdvancementRewards}.
 */
public record AdvancementRewards(
        int experience, List<Object> loot, List<Object> recipes, Optional<Identifier> function) {
    public static final AdvancementRewards EMPTY =
            new AdvancementRewards(0, List.of(), List.of(), Optional.empty());
}
