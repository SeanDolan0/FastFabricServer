// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.Item}.
 */
public class Item {
    private final String descriptionId;

    public Item() {
        this("item.minecraft.unknown");
    }

    public Item(String descriptionId) {
        this.descriptionId = descriptionId == null ? "" : descriptionId;
    }

    public String getDescriptionId() {
        return descriptionId;
    }

    public InteractionResult use(Level level, Player player, InteractionHand hand) {
        return InteractionResult.PASS;
    }

    public InteractionResult useOn(UseOnContext context) {
        return InteractionResult.PASS;
    }
}
