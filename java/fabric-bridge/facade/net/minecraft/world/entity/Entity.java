// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import java.util.UUID;
import net.minecraft.core.BlockPos;
import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.Util;
import net.minecraft.util.debug.DebugValueSource;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.entity.EntityAccess;
import net.minecraft.world.level.portal.TeleportTransition;
import net.minecraft.world.phys.Vec3;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.Entity}.
 *
 * <p>{@code fabric-lifecycle-events-v1}'s classtweaker injects {@code EntityLoadData}
 * onto this class at load time inside KnotClassLoader.
 * {@code fabric-permission-api-v1}'s classtweaker injects {@code PermissionContextOwner}.
 */
public class Entity implements EntityAccess, DebugValueSource {
    private final EntityType<?> type;
    private final Level level;
    private UUID uuid = Util.NIL_UUID;

    public Entity(EntityType<?> type, Level level) {
        this.type = type;
        this.level = level;
    }

    public EntityType<?> getType() {
        return type;
    }

    public Level level() {
        return level;
    }

    public UUID getUUID() {
        return uuid;
    }

    public void setUUID(UUID uuid) {
        this.uuid = uuid == null ? Util.NIL_UUID : uuid;
    }

    public String getPlainTextName() {
        return uuid.toString();
    }

    public Vec3 position() {
        return Vec3.ZERO;
    }

    public BlockPos blockPosition() {
        return BlockPos.containing(position());
    }

    public ItemStack getPickResult() {
        return ItemStack.EMPTY;
    }

    protected void spawnSprintParticle() {
        BlockPos pos = blockPosition();
        new BlockParticleOption(null, new BlockState(new Block()));
    }

    public Entity teleport(TeleportTransition transition) {
        if (transition == null || !(level instanceof ServerLevel sl)) {
            return this;
        }
        return teleportCrossDimension(sl, transition.newLevel(), transition);
    }

    protected Entity teleportCrossDimension(
            ServerLevel from, ServerLevel to, TeleportTransition transition) {
        return this;
    }

    public boolean killedEntity(ServerLevel level, LivingEntity victim, DamageSource source) {
        return true;
    }

    public enum RemovalReason {
        KILLED,
        DISCARDED,
        UNLOADED_TO_CHUNK,
        UNLOADED_WITH_PLAYER,
        CHANGED_DIMENSION
    }

    @Override
    public void registerDebugValues(ServerLevel level, DebugValueSource.Registration registration) {}
}
