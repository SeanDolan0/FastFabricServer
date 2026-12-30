// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.state;

import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.properties.Property;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.state.BlockState}.
 */
public class BlockState extends BlockBehaviour.BlockStateBase {
    public BlockState(Block owner) {
        super(owner);
    }

    @Override
    protected BlockState asState() {
        return this;
    }

    @SuppressWarnings("unchecked")
    public <T extends Comparable<T>> T getValue(Property<T> property) {
        if (property != null && property.getValueClass() == Boolean.class) {
            return (T) Boolean.FALSE;
        }
        return null;
    }

    public boolean hasProperty(Property<?> property) {
        return false;
    }

    public <T extends Comparable<T>, V extends T> BlockState setValue(Property<T> property, V value) {
        return this;
    }
}
