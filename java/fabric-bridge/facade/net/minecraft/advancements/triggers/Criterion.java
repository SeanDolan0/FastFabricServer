// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements.triggers;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.advancements.triggers.Criterion}.
 */
public record Criterion<T>(Object trigger, T triggerInstance) {}
