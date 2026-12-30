// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.registries;

import net.minecraft.core.MappedRegistry;
import net.minecraft.core.Registry;
import net.minecraft.core.WritableRegistry;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.core.registries.BuiltinRegistryBuilder}.
 */
public class BuiltinRegistryBuilder {
    final WritableRegistry<Registry<?>> registry =
            new MappedRegistry<>(ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("root")));

    public BuiltinRegistryBuilder() {}

    void createContents() {}

    void freeze() {
        registry.freeze();
    }

    <T extends Registry<?>> void validate(T reg) {}

    public Registry<? extends Registry<?>> build() {
        return registry;
    }

    public void bootStrap() {
        createContents();
        freeze();
        validate(registry);
    }
}
