package org.fastfabric.testmod;

import net.fabricmc.api.ModInitializer;
import org.fastfabric.testmod.nested.NestedLib;

public final class TestModMain implements ModInitializer {
    @Override
    public void onInitialize() {
        System.out.println("[m0-testmod] main fired: " + NestedLib.tag());
    }
}
