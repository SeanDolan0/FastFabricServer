// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util.datafix.schemas;

import com.mojang.datafixers.DSL;
import com.mojang.datafixers.types.templates.TypeTemplate;
import java.util.Map;
import java.util.function.Supplier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.datafix.schemas.V2832}.
 */
public class V2832 {
    public V2832() {}

    public void registerTypes() {
        Supplier<TypeTemplate> s0 = () -> DSL.emptyPart();
        Supplier<TypeTemplate> s1 = () -> DSL.emptyPart();
        Supplier<TypeTemplate> s2 = () -> DSL.taggedChoiceLazy("type", DSL.string(), Map.of());
        Supplier<TypeTemplate> s3 = () -> DSL.emptyPart();
        Supplier<TypeTemplate> s4 = () -> DSL.taggedChoiceLazy("type", DSL.string(), Map.of());
        s0.get();
        s1.get();
        s2.get();
        s3.get();
        s4.get();
    }
}
