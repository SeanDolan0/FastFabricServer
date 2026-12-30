// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.DataPackConfig}.
 */
public class DataPackConfig {
    public static final DataPackConfig DEFAULT = new DataPackConfig(List.of("vanilla"), List.of());

    private final List<String> enabled;
    private final List<String> disabled;

    public DataPackConfig(List<String> enabled, List<String> disabled) {
        this.enabled = enabled == null ? List.of() : List.copyOf(enabled);
        this.disabled = disabled == null ? List.of() : List.copyOf(disabled);
    }

    public List<String> getEnabled() {
        return enabled;
    }

    public List<String> getDisabled() {
        return disabled;
    }
}
