// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import net.minecraft.core.HolderLookup;
import net.minecraft.world.flag.FeatureFlagSet;
import net.minecraft.world.level.ItemLike;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.CreativeModeTab}.
 */
public class CreativeModeTab {
    private Row row = Row.TOP;
    private int column;
    private Collection<ItemStack> displayItems = List.of();
    private Set<ItemStack> displayItemsSearchTab = Set.of();

    public CreativeModeTab() {}

    public Row row() {
        return row;
    }

    public int column() {
        return column;
    }

    public void buildContents(ItemDisplayParameters parameters) {
        ItemDisplayBuilder builder = new ItemDisplayBuilder(this, parameters.enabledFeatures());
        this.displayItems = builder.tabContents;
        this.displayItemsSearchTab = new LinkedHashSet<>(builder.searchTabContents);
    }

    public Collection<ItemStack> getDisplayItems() {
        return displayItems;
    }

    public Set<ItemStack> getSearchTabDisplayItems() {
        return displayItemsSearchTab;
    }

    public enum Row {
        TOP,
        BOTTOM
    }

    public enum TabVisibility {
        PARENT_AND_SEARCH_TABS,
        PARENT_TAB_ONLY,
        SEARCH_TAB_ONLY
    }

    public interface Output {
        void accept(ItemStack stack, TabVisibility visibility);

        default void accept(ItemStack stack) {
            accept(stack, TabVisibility.PARENT_AND_SEARCH_TABS);
        }

        default void accept(ItemLike item) {
            accept(new ItemStack(item.asItem()));
        }
    }

    public record ItemDisplayParameters(
            FeatureFlagSet enabledFeatures, boolean hasPermissions, HolderLookup.Provider holders) {}

    public static class ItemDisplayBuilder implements Output {
        public final List<ItemStack> tabContents = new ArrayList<>();
        public final List<ItemStack> searchTabContents = new ArrayList<>();
        private final CreativeModeTab tab;
        private final FeatureFlagSet featureFlagSet;

        public ItemDisplayBuilder(CreativeModeTab tab, FeatureFlagSet featureFlagSet) {
            this.tab = tab;
            this.featureFlagSet = featureFlagSet;
        }

        @Override
        public void accept(ItemStack stack, TabVisibility visibility) {
            if (visibility != TabVisibility.SEARCH_TAB_ONLY) {
                tabContents.add(stack);
            }
            if (visibility != TabVisibility.PARENT_TAB_ONLY) {
                searchTabContents.add(stack);
            }
        }
    }
}
