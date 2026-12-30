// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import net.minecraft.world.level.entity.EntityAccess;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.Entity}.
 *
 * <p>{@code fabric-lifecycle-events-v1}'s classtweaker injects {@code EntityLoadData}
 * onto this class at load time inside KnotClassLoader.
 */
public class Entity implements EntityAccess {
    public Entity() {}
}
