// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.crafting.RecipeMap}.
 */
public class RecipeMap {
    public static final RecipeMap EMPTY = new RecipeMap(Map.of(), Map.of());

    private final Map<RecipeType<?>, List<RecipeHolder<?>>> byType;
    private final Map<ResourceKey<Recipe<?>>, RecipeHolder<?>> byKey;

    private RecipeMap(
            Map<RecipeType<?>, List<RecipeHolder<?>>> byType,
            Map<ResourceKey<Recipe<?>>, RecipeHolder<?>> byKey) {
        this.byType = byType;
        this.byKey = byKey;
    }

    public static RecipeMap create(Iterable<RecipeHolder<?>> recipes) {
        Map<RecipeType<?>, List<RecipeHolder<?>>> byType = new LinkedHashMap<>();
        Map<ResourceKey<Recipe<?>>, RecipeHolder<?>> byKey = new LinkedHashMap<>();
        for (RecipeHolder<?> holder : recipes) {
            byKey.put(holder.id(), holder);
            byType.computeIfAbsent(holder.value().getType(), k -> new ArrayList<>()).add(holder);
        }
        return new RecipeMap(byType, byKey);
    }

    @SuppressWarnings("unchecked")
    public <I extends RecipeInput, T extends Recipe<I>> Collection<RecipeHolder<T>> byType(RecipeType<T> type) {
        List<RecipeHolder<?>> list = byType.getOrDefault(type, List.of());
        return (Collection<RecipeHolder<T>>) (Collection<?>) Collections.unmodifiableList(list);
    }

    public Collection<RecipeHolder<?>> values() {
        return Collections.unmodifiableCollection(byKey.values());
    }

    public RecipeHolder<?> byKey(ResourceKey<Recipe<?>> key) {
        return byKey.get(key);
    }

    public <I extends RecipeInput, T extends Recipe<I>> Stream<RecipeHolder<T>> getRecipesFor(
            RecipeType<T> type, I input, Level level) {
        return byType(type).stream().filter(holder -> holder.value().matches(input, level));
    }
}
