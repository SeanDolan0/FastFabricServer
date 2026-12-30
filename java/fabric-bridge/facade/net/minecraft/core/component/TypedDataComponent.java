// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.component;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.component.TypedDataComponent}.
 */
public record TypedDataComponent<T>(DataComponentType<T> type, T value) {}
