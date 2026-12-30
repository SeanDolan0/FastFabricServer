// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

import java.util.Objects;
import net.minecraft.network.chat.Component;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.ItemStack}.
 */
public final class ItemStack {
    public static final ItemStack EMPTY = new ItemStack(null, 0);

    private final Item item;
    private int count;

    public ItemStack(Item item) {
        this(item, 1);
    }

    public ItemStack(Item item, int count) {
        this.item = item;
        this.count = Math.max(0, count);
    }

    public boolean isEmpty() {
        return this == EMPTY || item == null || count <= 0;
    }

    public Item getItem() {
        return item;
    }

    public Component getItemName() {
        return Component.translatable(item == null ? "block.minecraft.air" : item.getDescriptionId());
    }

    public int getCount() {
        return isEmpty() ? 0 : count;
    }

    public void setCount(int count) {
        this.count = Math.max(0, count);
    }

    public InteractionResult use(Level level, Player player, InteractionHand hand) {
        return getItem() == null ? InteractionResult.PASS : getItem().use(level, player, hand);
    }

    public InteractionResult useOn(UseOnContext context) {
        return getItem() == null ? InteractionResult.PASS : getItem().useOn(context);
    }

    @Override
    public String toString() {
        return getCount() + "x" + (item == null ? "air" : item.getDescriptionId());
    }

    @Override
    public boolean equals(Object obj) {
        return obj instanceof ItemStack other
                && count == other.count
                && Objects.equals(item, other.item);
    }

    @Override
    public int hashCode() {
        return Objects.hash(item, count);
    }
}
