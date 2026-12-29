package org.fastfabric.testmod;

import net.fabricmc.api.DedicatedServerModInitializer;
import org.fastfabric.testmod.nested.NestedLib;

public final class TestModServer implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        System.out.println("[m0-testmod] server fired: " + NestedLib.tag());
        System.err.println("[m0-testmod] stderr probe: " + NestedLib.tag());
    }
}
