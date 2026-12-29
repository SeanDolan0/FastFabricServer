package org.fastfabric.testmod.nested;

/**
 * Tiny library embedded via Fabric Jar-in-Jar (META-INF/jars/nested-lib.jar).
 */
public final class NestedLib {
    private NestedLib() {}

    public static String tag() {
        return "jij-ok";
    }
}
