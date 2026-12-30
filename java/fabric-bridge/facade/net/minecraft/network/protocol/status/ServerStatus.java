// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.protocol.status;

import com.mojang.serialization.Codec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import java.util.Objects;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.protocol.status.ServerStatus}.
 */
public class ServerStatus {
    public static final Codec<ServerStatus> CODEC = RecordCodecBuilder.create(instance ->
            instance.group(Codec.STRING.fieldOf("description").forGetter(ServerStatus::description))
                    .apply(instance, ServerStatus::new));

    private final String description;

    public ServerStatus(String description) {
        this.description = description == null ? "" : description;
    }

    public String description() {
        return description;
    }

    @Override
    public boolean equals(Object obj) {
        return obj instanceof ServerStatus other && description.equals(other.description);
    }

    @Override
    public int hashCode() {
        return Objects.hash(description);
    }

    @Override
    public String toString() {
        return "ServerStatus[description=" + description + "]";
    }
}
