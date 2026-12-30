// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs;

import net.minecraft.server.packs.repository.Pack;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.PackSelectionConfig}.
 */
public record PackSelectionConfig(boolean required, Pack.Position defaultPosition, boolean fixedPosition) {}
