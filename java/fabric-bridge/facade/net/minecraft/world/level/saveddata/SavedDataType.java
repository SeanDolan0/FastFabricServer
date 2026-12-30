// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.saveddata;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.saveddata.SavedDataType}.
 */
public record SavedDataType<T extends SavedData>(String id) {}
