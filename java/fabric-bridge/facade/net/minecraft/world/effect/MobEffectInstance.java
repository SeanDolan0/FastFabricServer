// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.effect;

import net.minecraft.core.Holder;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.effect.MobEffectInstance}.
 */
public class MobEffectInstance {
    private final Holder<MobEffect> effect;
    private int duration;

    public MobEffectInstance(Holder<MobEffect> effect) {
        this(effect, 0);
    }

    public MobEffectInstance(Holder<MobEffect> effect, int duration) {
        this.effect = effect;
        this.duration = duration;
    }

    public Holder<MobEffect> getEffect() {
        return effect;
    }

    public int getDuration() {
        return duration;
    }
}
