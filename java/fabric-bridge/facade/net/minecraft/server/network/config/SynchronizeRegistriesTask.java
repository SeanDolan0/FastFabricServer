// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network.config;

import java.util.List;
import java.util.Set;
import java.util.function.Consumer;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.configuration.ClientboundSelectKnownPacks;
import net.minecraft.server.network.ConfigurationTask;
import net.minecraft.server.packs.repository.KnownPack;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.network.config.SynchronizeRegistriesTask}.
 */
public class SynchronizeRegistriesTask implements ConfigurationTask {
    public static final Type TYPE = new Type("synchronize_registries");

    private final List<KnownPack> requestedPacks;
    private final LayeredRegistryAccess<?> registries;

    public SynchronizeRegistriesTask(
            List<KnownPack> requestedPacks, LayeredRegistryAccess<?> registries) {
        this.requestedPacks = requestedPacks == null ? List.of() : List.copyOf(requestedPacks);
        this.registries = registries;
    }

    @Override
    public Type type() {
        return TYPE;
    }

    @Override
    public void start(Consumer<Packet<?>> sender) {
        if (requestedPacks.isEmpty()) {
            sendRegistries(sender, Set.of());
        } else {
            sender.accept(new ClientboundSelectKnownPacks(requestedPacks));
        }
    }

    public void handleResponse(List<KnownPack> acceptedPacks, Consumer<Packet<?>> sender) {
        sendRegistries(sender, Set.copyOf(acceptedPacks));
    }

    protected void sendRegistries(Consumer<Packet<?>> sender, Set<KnownPack> acceptedPacks) {}

    public LayeredRegistryAccess<?> registries() {
        return registries;
    }
}
