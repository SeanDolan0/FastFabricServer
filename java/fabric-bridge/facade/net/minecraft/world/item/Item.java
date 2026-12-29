// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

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
}
