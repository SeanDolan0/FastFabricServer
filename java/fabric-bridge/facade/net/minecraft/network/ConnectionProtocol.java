// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.ConnectionProtocol}.
 */
public enum ConnectionProtocol {
    HANDSHAKING("handshaking"),
    PLAY("play"),
    STATUS("status"),
    LOGIN("login"),
    CONFIGURATION("configuration");

    private final String id;

    ConnectionProtocol(String id) {
        this.id = id;
    }

    public String id() {
        return id;
    }
}
