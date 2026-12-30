// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage.loot;

import com.google.common.collect.ImmutableList;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import net.minecraft.core.Holder;
import net.minecraft.world.level.storage.loot.entries.LootPoolEntryContainer;
import net.minecraft.world.level.storage.loot.functions.LootItemFunction;
import net.minecraft.world.level.storage.loot.predicates.LootItemCondition;
import net.minecraft.world.level.storage.loot.providers.number.floats.ContextFloatProvider;
import net.minecraft.world.level.storage.loot.providers.number.ints.ContextIntProvider;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.loot.LootPool}.
 *
 * <p>{@code fabric-loot-api-v3}'s classtweaker injects {@code FabricLootPoolBuilder} onto
 * {@link Builder}.
 */
public class LootPool {
    final List<LootPoolEntryContainer> entries;
    final Optional<Holder<LootItemCondition>> condition;
    final Optional<Holder<LootItemFunction>> modifier;
    final Holder<ContextIntProvider> rolls;
    final Holder<ContextFloatProvider> bonusRolls;

    LootPool(
            List<LootPoolEntryContainer> entries,
            Optional<Holder<LootItemCondition>> condition,
            Optional<Holder<LootItemFunction>> modifier,
            Holder<ContextIntProvider> rolls,
            Holder<ContextFloatProvider> bonusRolls) {
        this.entries = entries;
        this.condition = condition;
        this.modifier = modifier;
        this.rolls = rolls;
        this.bonusRolls = bonusRolls;
    }

    public static Builder lootPool() {
        return new Builder();
    }

    public static class Builder {
        private final ImmutableList.Builder<LootPoolEntryContainer> entries = ImmutableList.builder();
        private final List<LootItemCondition> conditions = new ArrayList<>();
        private final List<LootItemFunction> functions = new ArrayList<>();
        private Holder<ContextIntProvider> rolls;
        private Holder<ContextFloatProvider> bonusRolls;

        public Builder() {}

        public LootPool build() {
            return new LootPool(
                    entries.build(),
                    Optional.empty(),
                    Optional.empty(),
                    rolls,
                    bonusRolls);
        }
    }
}
