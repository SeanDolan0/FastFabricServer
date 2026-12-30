// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.gametest.framework;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.level.DataPackConfig;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.gametest.framework.GameTestServer}.
 */
public class GameTestServer {
    public GameTestServer() {}

    public static GameTestServer create() {
        new DataPackConfig(new ArrayList<>(List.of("vanilla")), new ArrayList<>());
        return new GameTestServer();
    }
}
