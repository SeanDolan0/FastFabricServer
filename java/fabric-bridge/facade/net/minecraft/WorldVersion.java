// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.WorldVersion}.
 */
public interface WorldVersion {
    String id();

    String name();

    record Simple(String id) implements WorldVersion {
        @Override
        public String name() {
            return id;
        }
    }
}
