// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.players;

import java.util.Map;
import java.util.function.Function;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.network.Connection;
import net.minecraft.network.chat.ChatType;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.PlayerChatMessage;
import net.minecraft.network.protocol.common.ClientboundUpdateTagsPacket;
import net.minecraft.network.protocol.game.ClientboundPlayerAbilitiesPacket;
import net.minecraft.network.protocol.game.ClientboundUpdateRecipesPacket;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Abilities;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.players.PlayerList}.
 */
public class PlayerList {
    private final MinecraftServer server;

    public PlayerList() {
        this(null);
    }

    public PlayerList(MinecraftServer server) {
        this.server = server;
    }

    public MinecraftServer getServer() {
        return server;
    }

    public void placeNewPlayer(Connection connection, ServerPlayer player, CommonListenerCookie cookie) {
        new ClientboundPlayerAbilitiesPacket(new Abilities());
        new ClientboundUpdateRecipesPacket();
    }

    public void broadcastChatMessage(
            PlayerChatMessage message, ServerPlayer sender, ChatType.Bound bound) {}

    public void broadcastChatMessage(
            PlayerChatMessage message, CommandSourceStack source, ChatType.Bound bound) {}

    public void broadcastSystemMessage(
            Component message,
            Function<ServerPlayer, Component> playerMessageFactory,
            boolean bypassHiddenChat) {}

    public void reloadResources() {
        new ClientboundUpdateTagsPacket(Map.of());
    }

    public ServerPlayer respawn(
            ServerPlayer player, boolean keepEverything, Entity.RemovalReason reason) {
        return player;
    }

    public void remove(ServerPlayer player) {}
}
