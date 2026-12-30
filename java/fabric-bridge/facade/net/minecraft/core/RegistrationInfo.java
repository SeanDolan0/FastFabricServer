// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import com.mojang.serialization.Lifecycle;
import java.util.Optional;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.RegistrationInfo}.
 */
public record RegistrationInfo(Optional<Object> knownPackInfo, Lifecycle lifecycle) {
    public static final RegistrationInfo BUILT_IN =
            new RegistrationInfo(Optional.empty(), Lifecycle.stable());
}
