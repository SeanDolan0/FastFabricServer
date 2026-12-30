// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import java.util.EnumMap;
import java.util.Map;
import net.minecraft.world.item.ItemStack;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.LivingEntity}.
 */
public class LivingEntity extends Entity {
    public LivingEntity() {
        super(null, null);
    }

    private Map<EquipmentSlot, ItemStack> collectEquipmentChanges() {
        Map<EquipmentSlot, ItemStack> map = new EnumMap<>(EquipmentSlot.class);
        EquipmentSlot slot = EquipmentSlot.MAINHAND;
        ItemStack previous = ItemStack.EMPTY;
        ItemStack current = ItemStack.EMPTY;
        map.put(slot, current);
        return map;
    }
}
