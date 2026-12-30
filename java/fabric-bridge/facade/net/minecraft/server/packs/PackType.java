// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.PackType}.
 */
public enum PackType {
    CLIENT_RESOURCES("assets"),
    SERVER_DATA("data");

    private final String directory;

    PackType(String directory) {
        this.directory = directory;
    }

    public String getDirectory() {
        return directory;
    }
}
