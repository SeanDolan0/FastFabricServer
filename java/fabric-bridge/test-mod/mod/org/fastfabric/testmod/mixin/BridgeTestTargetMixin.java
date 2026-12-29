package org.fastfabric.testmod.mixin;

import org.fastfabric.bridge.host.BridgeTestTarget;
import org.fastfabric.testmod.nested.NestedLib;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Proves Sponge Mixin transforms {@code bridge.jar} classes inside KnotClassLoader and that
 * transformed code can call into a Jar-in-Jar nested dependency.
 */
@Mixin(value = BridgeTestTarget.class, remap = false)
public final class BridgeTestTargetMixin {
    private BridgeTestTargetMixin() {}

    @Inject(method = "echo", at = @At("RETURN"), cancellable = true, remap = false)
    private static void ffs$mutateEcho(String input, CallbackInfoReturnable<String> cir) {
        cir.setReturnValue("mixin[" + NestedLib.tag() + "]:" + cir.getReturnValue());
    }
}
