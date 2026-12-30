// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import net.minecraft.network.chat.Component;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.Connection}.
 */
public class Connection {
    private boolean memoryConnection;
    private Component disconnectReason;

    public Connection() {}

    public boolean isMemoryConnection() {
        return memoryConnection;
    }

    public void setMemoryConnection(boolean memoryConnection) {
        this.memoryConnection = memoryConnection;
    }

    public void disconnect(Component reason) {
        this.disconnectReason = reason;
    }

    public Component getDisconnectReason() {
        return disconnectReason;
    }
}
