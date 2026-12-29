package org.fastfabric.bridge.host;

/**
 * Knot-loaded Mixin verification target in {@code bridge.jar}.
 *
 * <p>Unmutated behavior returns {@code "bridge:" + input}. A Fabric mod targeting this class
 * with Sponge Mixin proves {@code bridge.jar} is owned and transformed by KnotClassLoader.
 */
public final class BridgeTestTarget {
    static final String BASE_PREFIX = "bridge:";

    private BridgeTestTarget() {}

    public static String echo(String input) {
        return BASE_PREFIX + (input == null ? "" : input);
    }
}
