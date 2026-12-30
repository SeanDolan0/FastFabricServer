// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import java.util.List;
import java.util.Queue;
import java.util.concurrent.ConcurrentLinkedQueue;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.RegistryAccess;
import net.minecraft.network.Connection;
import net.minecraft.network.ConnectionProtocol;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.config.SynchronizeRegistriesTask;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.ServerConfigurationPacketListenerImpl}.
 */
public class ServerConfigurationPacketListenerImpl extends ServerCommonPacketListenerImpl {
    private ConfigurationTask currentTask;
    private final Queue<ConfigurationTask> configurationTasks = new ConcurrentLinkedQueue<>();

    public ServerConfigurationPacketListenerImpl(
            MinecraftServer server, Connection connection, CommonListenerCookie cookie) {
        super(server, connection, cookie);
    }

    protected void finishCurrentTask(ConfigurationTask.Type type) {
        if (currentTask != null && currentTask.type().equals(type)) {
            currentTask = null;
        }
    }

    @Override
    public ConnectionProtocol protocol() {
        return ConnectionProtocol.CONFIGURATION;
    }

    @Override
    public boolean isAcceptingMessages() {
        return super.isAcceptingMessages();
    }

    public void startConfiguration() {
        new SynchronizeRegistriesTask(List.of(), new LayeredRegistryAccess<>(RegistryAccess.empty()));
    }

    public void returnToWorld() {}

    public void handleConfigurationFinished() {
        RegistryFriendlyByteBuf.decorator(RegistryAccess.empty());
    }
}
