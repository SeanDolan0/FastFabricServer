// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

import java.util.Objects;
import net.minecraft.ChatFormatting;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.MutableComponent}.
 */
public final class MutableComponent implements Component {
    private final StringBuilder text;

    MutableComponent(String initial) {
        this.text = new StringBuilder(initial);
    }

    public MutableComponent append(String suffix) {
        if (suffix != null) {
            text.append(suffix);
        }
        return this;
    }

    public MutableComponent append(Component component) {
        if (component != null) {
            text.append(component.getString());
        }
        return this;
    }

    public MutableComponent withColor(TextColor color) {
        return this;
    }

    public MutableComponent withStyle(ChatFormatting formatting) {
        return this;
    }

    public MutableComponent withStyle(ChatFormatting... formattings) {
        return this;
    }

    @Override
    public String getString() {
        return text.toString();
    }

    @Override
    public boolean equals(Object obj) {
        return obj instanceof MutableComponent other && getString().equals(other.getString());
    }

    @Override
    public int hashCode() {
        return Objects.hashCode(getString());
    }

    @Override
    public String toString() {
        return getString();
    }
}
