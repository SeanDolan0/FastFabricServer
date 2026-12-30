// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import net.minecraft.advancements.AdvancementHolder;
import net.minecraft.server.level.ServerPlayer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.PlayerAdvancements}.
 */
public class PlayerAdvancements {
    private ServerPlayer player;

    public void setPlayer(ServerPlayer player) {
        this.player = player;
    }

    public ServerPlayer getPlayer() {
        return player;
    }

    public boolean award(AdvancementHolder advancement, String criterionKey) {
        return true;
    }
}
