// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import java.util.EnumMap;
import java.util.Map;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.LivingEntity}.
 */
public class LivingEntity extends Entity {
    public LivingEntity() {
        this(null, null);
    }

    public LivingEntity(EntityType<?> type, Level level) {
        super(type, level);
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
