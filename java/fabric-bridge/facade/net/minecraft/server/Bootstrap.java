// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.Bootstrap}.
 */
public class Bootstrap {
    private Bootstrap() {}

    public static void bootStrap() {
        wrapStreams();
    }

    private static void wrapStreams() {}
}
