// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import net.minecraft.core.BlockPos;
import net.minecraft.network.Connection;
import net.minecraft.network.ConnectionProtocol;
import net.minecraft.network.PacketListener;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.game.ServerboundInteractPacket;
import net.minecraft.network.protocol.game.ServerboundPickItemFromBlockPacket;
import net.minecraft.network.protocol.game.ServerboundPickItemFromEntityPacket;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerGamePacketListenerImpl}.
 */
public class ServerGamePacketListenerImpl extends ServerCommonPacketListenerImpl {
    public ServerPlayer player;

    public ServerGamePacketListenerImpl(
            MinecraftServer server, Connection connection, CommonListenerCookie cookie) {
        super(server, connection, cookie);
    }

    @Override
    public ConnectionProtocol protocol() {
        return ConnectionProtocol.PLAY;
    }

    @Override
    public void send(Packet<?> packet) {}

    public void handlePickItemFromBlock(ServerboundPickItemFromBlockPacket packet) {
        BlockState state = new BlockState(new Block());
        ItemStack stack = state.getCloneItemStack(null, packet.pos(), packet.includeData());
        tryPickItem(stack);
    }

    public void handlePickItemFromEntity(ServerboundPickItemFromEntityPacket packet) {
        Entity entity = null;
        if (entity != null) {
            tryPickItem(entity.getPickResult());
        }
    }

    public void handleInteract(ServerboundInteractPacket packet) {
        Entity target = null;
        if (player != null && target != null) {
            player.getItemInHand(packet.hand());
        }
    }

    private void tryPickItem(ItemStack stack) {}

    public <T extends PacketListener> void handleConfigurationAcknowledged(
            ProtocolInfo<T> protocolInfo, T listener) {
        connection.setupInboundProtocol(protocolInfo, listener);
    }
}
