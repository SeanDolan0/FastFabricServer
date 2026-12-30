// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.network;

import java.util.function.Consumer;
import net.minecraft.network.protocol.Packet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.network.ConfigurationTask}.
 */
public interface ConfigurationTask {
    void start(Consumer<Packet<?>> sender);

    Type type();

    record Type(String id) {}
}
