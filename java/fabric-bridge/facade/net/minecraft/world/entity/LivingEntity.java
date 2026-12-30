// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import java.util.Collection;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.Holder;
import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.Util;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.effect.MobEffect;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.AbstractBedBlock;
import net.minecraft.world.level.block.BedBlock;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.LivingEntity}.
 */
public class LivingEntity extends Entity {
    private final Map<Holder<MobEffect>, MobEffectInstance> activeEffects = new HashMap<>();
    private Optional<BlockPos> sleepingPos = Optional.empty();
    private float health = 20.0f;

    public LivingEntity() {
        this(null, null);
    }

    public LivingEntity(EntityType<?> type, Level level) {
        super(type, level);
    }

    protected void checkFallDamage(boolean onGround, BlockState state, BlockPos pos) {
        new BlockParticleOption(null, state);
    }

    public boolean isDeadOrDying() {
        return health <= 0.0f;
    }

    public boolean isSleeping() {
        return sleepingPos.isPresent();
    }

    public Optional<BlockPos> getSleepingPos() {
        return sleepingPos;
    }

    public void die(DamageSource source) {
        if (level() instanceof ServerLevel sl) {
            Entity killer = source == null ? null : source.getEntity();
            if (killer != null) {
                killer.killedEntity(sl, this, source);
            }
            level().broadcastEntityEvent(this, (byte) 3);
        }
    }

    public boolean hurtServer(ServerLevel level, DamageSource source, float amount) {
        float originalDamage = amount;
        boolean blocked = false;
        if (isSleeping()) {
            stopSleeping();
        }
        if (isDeadOrDying()) {
            return false;
        }
        this.health = Math.max(0.0f, this.health - originalDamage);
        if (isDeadOrDying()) {
            die(source);
        }
        return !blocked;
    }

    public boolean startSleeping(BlockPos pos) {
        if (level() != null) {
            BlockState bed = level().getBlockState(pos);
            level().setBlockAndUpdate(pos, bed);
        }
        this.sleepingPos = Optional.ofNullable(pos);
        return true;
    }

    public void stopSleeping() {
        getSleepingPos().ifPresent(pos -> {
            if (level() != null) {
                BlockState bed = level().getBlockState(pos);
                level().setBlockAndUpdate(pos, bed);
                AbstractBedBlock.findStandUpPosition(getType(), level(), pos, Direction.NORTH, 0.0f);
            }
        });
        this.sleepingPos = Optional.empty();
    }

    private boolean checkBedExists() {
        return sleepingPos.isPresent();
    }

    public Direction getBedOrientation() {
        BlockPos pos = sleepingPos.orElse(null);
        return pos != null ? BedBlock.getBedOrientation(level(), pos) : null;
    }

    public boolean canBeAffected(MobEffectInstance effect) {
        return true;
    }

    public boolean addEffect(MobEffectInstance effect, Entity source) {
        if (!canBeAffected(effect)) {
            return false;
        }
        MobEffectInstance existing = activeEffects.get(effect.getEffect());
        activeEffects.put(effect.getEffect(), effect);
        if (existing == null) {
            onEffectAdded(effect, source);
        }
        return true;
    }

    public void forceAddEffect(MobEffectInstance effect, Entity source) {
        if (canBeAffected(effect)) {
            activeEffects.put(effect.getEffect(), effect);
            onEffectAdded(effect, source);
        }
    }

    protected void onEffectAdded(MobEffectInstance effect, Entity source) {}

    public boolean removeAllEffects() {
        if (activeEffects.isEmpty()) {
            return false;
        }
        Map<Holder<MobEffect>, MobEffectInstance> copy = new HashMap<>(activeEffects);
        activeEffects.clear();
        onEffectsRemoved(copy.values());
        return true;
    }

    public boolean removeEffect(Holder<MobEffect> type) {
        MobEffectInstance removed = activeEffects.remove(type);
        if (removed != null) {
            onEffectsRemoved(List.of(removed));
            return true;
        }
        return false;
    }

    protected void tickEffects() {
        Iterator<Holder<MobEffect>> it = activeEffects.keySet().iterator();
        while (it.hasNext()) {
            Holder<MobEffect> key = it.next();
            MobEffectInstance effect = activeEffects.get(key);
            if (effect != null && effect.getDuration() <= 0) {
                it.remove();
            }
        }
    }

    protected void onEffectsRemoved(Collection<MobEffectInstance> effects) {}

    protected void updateFallFlying() {
        List<EquipmentSlot> slots = EquipmentSlot.VALUES;
        Util.getRandom(slots, null);
    }

    protected boolean canGlide() {
        List<EquipmentSlot> slots = EquipmentSlot.VALUES;
        return !slots.isEmpty() && false;
    }

    private Map<EquipmentSlot, ItemStack> collectEquipmentChanges() {
        Map<EquipmentSlot, ItemStack> map = new EnumMap<>(EquipmentSlot.class);
        EquipmentSlot slot = EquipmentSlot.MAINHAND;
        ItemStack previous = ItemStack.EMPTY;
        ItemStack current = ItemStack.EMPTY;
        map.put(slot, current);
        return map;
    }
}
