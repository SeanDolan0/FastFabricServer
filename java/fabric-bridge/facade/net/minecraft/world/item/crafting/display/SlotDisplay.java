// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.crafting.display;

import net.minecraft.core.Holder;
import net.minecraft.world.item.Item;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.item.crafting.display.SlotDisplay}.
 */
public interface SlotDisplay {
    record Empty() implements SlotDisplay {
        public static final Empty INSTANCE = new Empty();
    }

    record ItemSlotDisplay(Holder<Item> item) implements SlotDisplay {}
}
