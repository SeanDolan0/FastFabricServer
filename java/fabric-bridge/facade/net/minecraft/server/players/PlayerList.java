// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.players;

import java.util.Map;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.common.ClientboundUpdateTagsPacket;
import net.minecraft.network.protocol.game.ClientboundPlayerAbilitiesPacket;
import net.minecraft.network.protocol.game.ClientboundUpdateRecipesPacket;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.world.entity.player.Abilities;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.players.PlayerList}.
 */
public class PlayerList {
    public PlayerList() {}

    public void placeNewPlayer(Connection connection, ServerPlayer player, CommonListenerCookie cookie) {
        new ClientboundPlayerAbilitiesPacket(new Abilities());
        new ClientboundUpdateRecipesPacket();
    }

    public void reloadResources() {
        new ClientboundUpdateTagsPacket(Map.of());
    }
}
