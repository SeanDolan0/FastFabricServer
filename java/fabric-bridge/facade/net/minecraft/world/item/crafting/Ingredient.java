// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.stream.Stream;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderSet;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.crafting.display.SlotDisplay;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.Ingredient}.
 *
 * <p>{@code fabric-recipe-api-v1}'s classtweaker makes this class extendable and injects
 * {@code FabricIngredient}. Static lambda slots 0, 2, and 4 all have descriptor
 * {@code (Ingredient)HolderSet} to match {@code IngredientMixin#onGetEntries}.
 */
public class Ingredient implements Predicate<ItemStack> {
    private static final StreamCodec<RegistryFriendlyByteBuf, HolderSet<Item>> HOLDER_SET_STREAM =
            StreamCodec.unit(HolderSet.direct(List.of()));

    public static final StreamCodec<RegistryFriendlyByteBuf, Ingredient> CONTENTS_STREAM_CODEC =
            HOLDER_SET_STREAM.map(Ingredient::new, i -> i.values);

    public static final StreamCodec<RegistryFriendlyByteBuf, Optional<Ingredient>> OPTIONAL_CONTENTS_STREAM_CODEC =
            HOLDER_SET_STREAM.map(Ingredient::decodeOptional, Ingredient::encodeOptional);

    private static final Codec<HolderSet<Item>> HOLDER_SET_CODEC =
            MapCodec.<HolderSet<Item>>unit(HolderSet.direct(List.of())).codec();

    private static final Runnable PAD_LAMBDA_1 = () -> {};
    private static final Function<Ingredient, HolderSet<Item>> VALUES_GETTER_2 = i -> i.values;
    private static final Runnable PAD_LAMBDA_3 = () -> {};
    public static Codec<Ingredient> CODEC = HOLDER_SET_CODEC.xmap(Ingredient::new, i -> i.values);

    private static Optional<Ingredient> decodeOptional(HolderSet<Item> holders) {
        return holders.size() == 0 ? Optional.empty() : Optional.of(new Ingredient(holders));
    }

    private static HolderSet<Item> encodeOptional(Optional<Ingredient> opt) {
        return opt.map(VALUES_GETTER_2).orElse(HolderSet.direct(List.of()));
    }

    private final HolderSet<Item> values;

    Ingredient(HolderSet<Item> values) {
        this.values = Objects.requireNonNullElseGet(values, () -> HolderSet.direct(List.of()));
    }

    public static Ingredient of(Item item) {
        return new Ingredient(HolderSet.direct(List.of()));
    }

    public Stream<Holder<Item>> items() {
        return values.stream();
    }

    public boolean isEmpty() {
        return values.size() == 0;
    }

    @Override
    public boolean test(ItemStack stack) {
        if (stack == null || stack.isEmpty()) {
            return false;
        }
        return values.stream().anyMatch(h -> h.isBound() && Objects.equals(h.value(), stack.getItem()));
    }

    public boolean acceptsItem(Holder<Item> item) {
        return values.contains(item);
    }

    public SlotDisplay display() {
        return values.size() > 0 ? displayForSingleItem(values.get(0)) : SlotDisplay.Empty.INSTANCE;
    }

    static SlotDisplay displayForSingleItem(Holder<Item> item) {
        return new SlotDisplay.ItemSlotDisplay(item);
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof Ingredient other && Objects.equals(this.values, other.values);
    }

    @Override
    public int hashCode() {
        return Objects.hashCode(values);
    }
}
