package org.fastfabric.testmod;

import net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint;
import org.fastfabric.testmod.nested.NestedLib;

public final class TestModPreLaunch implements PreLaunchEntrypoint {
    @Override
    public void onPreLaunch() {
        System.out.println("[m0-testmod] preLaunch fired: " + NestedLib.tag());
    }
}
