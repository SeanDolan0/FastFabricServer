// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.InteractionResult}.
 */
public interface InteractionResult {
    Pass PASS = new Pass();
    Success SUCCESS = new Success();
    Success SUCCESS_SERVER = new Success();
    Consume CONSUME = new Consume();
    Fail FAIL = new Fail();

    record Pass() implements InteractionResult {}

    record Success() implements InteractionResult {}

    record Consume() implements InteractionResult {}

    record Fail() implements InteractionResult {}

    default boolean consumesAction() {
        return this instanceof Success || this instanceof Consume;
    }
}
