// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting;

import java.util.List;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.ItemStackTemplate;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.item.crafting.ShapelessRecipe}.
 */
public class ShapelessRecipe implements CraftingRecipe {
    private final CommonInfo commonInfo;
    private final CraftingBookInfo bookInfo;
    private final ItemStackTemplate result;
    final List<Ingredient> ingredients;

    public ShapelessRecipe(
            CommonInfo commonInfo,
            CraftingBookInfo bookInfo,
            ItemStackTemplate result,
            List<Ingredient> ingredients) {
        this.commonInfo = commonInfo;
        this.bookInfo = bookInfo;
        this.result = result;
        this.ingredients = List.copyOf(ingredients);
    }

    public List<Ingredient> ingredients() {
        return ingredients;
    }

    public ItemStackTemplate result() {
        return result;
    }

    @Override
    public boolean matches(CraftingInput input, Level level) {
        if (input.size() < ingredients.size()) {
            return false;
        }
        for (int i = 0; i < ingredients.size(); i++) {
            if (!ingredients.get(i).test(input.getItem(i))) {
                return false;
            }
        }
        return true;
    }

    @Override
    public ItemStack assemble(CraftingInput input) {
        return result == null ? ItemStack.EMPTY : result.create();
    }

    @Override
    public RecipeSerializer<? extends Recipe<CraftingInput>> getSerializer() {
        return null;
    }

    @Override
    public RecipeType<? extends Recipe<CraftingInput>> getType() {
        return null;
    }

    @Override
    public boolean showNotification() {
        return commonInfo != null && commonInfo.showNotification();
    }

    @Override
    public String group() {
        return bookInfo == null ? "" : bookInfo.group();
    }
}
