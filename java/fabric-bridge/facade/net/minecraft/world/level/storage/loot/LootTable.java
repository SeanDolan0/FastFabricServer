// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage.loot;

import com.google.common.collect.ImmutableList;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.function.Consumer;
import net.minecraft.core.Holder;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.storage.loot.functions.LootItemFunction;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.loot.LootTable}.
 *
 * <p>{@code fabric-loot-api-v3}'s classtweaker injects {@code FabricLootTableBuilder} onto
 * {@link Builder}.
 */
public class LootTable {
    public static final LootTable EMPTY = new LootTable(List.of(), Optional.empty(), Optional.empty());

    final List<LootPool> pools;
    final Optional<Holder<LootItemFunction>> modifier;
    final Optional<Identifier> randomSequence;

    LootTable(
            List<LootPool> pools,
            Optional<Holder<LootItemFunction>> modifier,
            Optional<Identifier> randomSequence) {
        this.pools = pools;
        this.modifier = modifier;
        this.randomSequence = randomSequence;
    }

    public static Builder lootTable() {
        return new Builder();
    }

    public void getRandomItemsRaw(LootContext context, Consumer<ItemStack> output) {}

    public static class Builder {
        private final ImmutableList.Builder<LootPool> pools = ImmutableList.builder();
        private final List<LootItemFunction> functions = new ArrayList<>();
        private Optional<Identifier> randomSequence = Optional.empty();

        public Builder() {}

        public Builder withPool(LootPool.Builder poolBuilder) {
            pools.add(poolBuilder.build());
            return this;
        }

        public Builder setRandomSequence(Identifier randomSequence) {
            this.randomSequence = Optional.ofNullable(randomSequence);
            return this;
        }

        public LootTable build() {
            return new LootTable(pools.build(), Optional.empty(), randomSequence);
        }
    }
}
