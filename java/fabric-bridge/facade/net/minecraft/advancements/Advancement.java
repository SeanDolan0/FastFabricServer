// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements;

import com.google.common.collect.ImmutableMap;
import java.util.Map;
import java.util.Optional;
import net.minecraft.advancements.triggers.Criterion;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.advancements.Advancement}.
 */
public record Advancement(
        Optional<Identifier> parent,
        Optional<DisplayInfo> display,
        AdvancementRewards rewards,
        Map<String, Criterion<?>> criteria,
        AdvancementRequirements requirements,
        boolean sendsTelemetryEvent) {

    public static class Builder {
        private Optional<Identifier> parent = Optional.empty();
        private Optional<DisplayInfo> display = Optional.empty();
        private AdvancementRewards rewards = AdvancementRewards.EMPTY;
        private ImmutableMap.Builder<String, Criterion<?>> criteria = ImmutableMap.builder();
        private Optional<AdvancementRequirements> requirements = Optional.empty();
        private boolean sendsTelemetryEvent;

        public Builder() {}

        public Builder parent(Identifier parent) {
            this.parent = Optional.ofNullable(parent);
            return this;
        }

        public Builder display(DisplayInfo display) {
            this.display = Optional.ofNullable(display);
            return this;
        }

        public Builder rewards(AdvancementRewards rewards) {
            this.rewards = rewards == null ? AdvancementRewards.EMPTY : rewards;
            return this;
        }

        public Builder addCriterion(String name, Criterion<?> criterion) {
            this.criteria.put(name, criterion);
            return this;
        }

        public Builder requirements(AdvancementRequirements requirements) {
            this.requirements = Optional.ofNullable(requirements);
            return this;
        }

        public Builder sendsTelemetryEvent(boolean sendsTelemetryEvent) {
            this.sendsTelemetryEvent = sendsTelemetryEvent;
            return this;
        }

        public AdvancementHolder build(Identifier id) {
            Map<String, Criterion<?>> built = criteria.buildOrThrow();
            Advancement adv = new Advancement(
                    parent,
                    display,
                    rewards,
                    built,
                    requirements.orElse(AdvancementRequirements.EMPTY),
                    sendsTelemetryEvent);
            return new AdvancementHolder(id, adv);
        }
    }
}
