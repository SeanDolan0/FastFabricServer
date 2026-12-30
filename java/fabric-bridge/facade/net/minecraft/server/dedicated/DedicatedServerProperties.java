// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.dedicated;

import net.minecraft.world.level.WorldDataConfiguration;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.dedicated.DedicatedServerProperties}.
 */
public class DedicatedServerProperties {
    public final WorldDataConfiguration initialDataConfig;

    public DedicatedServerProperties() {
        this.initialDataConfig = WorldDataConfiguration.DEFAULT;
    }
}
