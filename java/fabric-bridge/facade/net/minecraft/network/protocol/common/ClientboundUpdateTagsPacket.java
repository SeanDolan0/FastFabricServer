// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.common;

import java.util.Map;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.protocol.common.ClientboundUpdateTagsPacket}.
 */
public class ClientboundUpdateTagsPacket {
    private final Map<?, ?> tags;

    public ClientboundUpdateTagsPacket(Map<?, ?> tags) {
        this.tags = tags;
    }

    public Map<?, ?> getTags() {
        return tags;
    }
}
