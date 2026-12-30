// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import java.util.Objects;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.server.permissions.PermissionSetSupplier;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.phys.Vec2;
import net.minecraft.world.phys.Vec3;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.CommandSourceStack}.
 *
 * <p>{@code fabric-permission-api-v1}'s classtweaker injects {@code PermissionContextOwner}
 * onto this class at load time inside KnotClassLoader.
 */
public class CommandSourceStack implements PermissionSetSupplier {
    private final CommandSource source;
    private final Vec3 worldPosition;
    private final Vec2 rotation;
    private final MinecraftServer server;
    private final ServerLevel level;
    private final PermissionSet permissions;
    private final NamesProvider namesProvider;
    private final Entity entity;
    private final ServerPlayer player;
    private final Component displayName;

    public CommandSourceStack(
            CommandSource source,
            Vec3 worldPosition,
            Vec2 rotation,
            ServerLevel level,
            PermissionSet permissions,
            NamesProvider namesProvider,
            MinecraftServer server,
            Entity entity) {
        this.source = source == null ? CommandSource.NULL : source;
        this.worldPosition = worldPosition == null ? Vec3.ZERO : worldPosition;
        this.rotation = rotation == null ? Vec2.ZERO : rotation;
        this.level = level;
        this.permissions = permissions == null ? PermissionSet.NO_PERMISSIONS : permissions;
        this.namesProvider = namesProvider == null ? new NamesProvider("Server", Component.literal("Server")) : namesProvider;
        this.server = Objects.requireNonNull(server, "server");
        this.entity = entity;
        this.player = null;
        this.displayName = this.namesProvider.displayName();
    }

    public CommandSourceStack(
            MinecraftServer server, ServerLevel level, ServerPlayer player, Component displayName) {
        this.source = CommandSource.NULL;
        this.worldPosition = Vec3.ZERO;
        this.rotation = Vec2.ZERO;
        this.server = Objects.requireNonNull(server, "server");
        this.level = level;
        this.permissions = PermissionSet.NO_PERMISSIONS;
        this.displayName = displayName == null ? Component.literal("Server") : displayName;
        this.namesProvider = new NamesProvider(this.displayName.getString(), this.displayName);
        this.entity = null;
        this.player = player;
    }

    public MinecraftServer getServer() {
        return server;
    }

    public ServerLevel getLevel() {
        return level;
    }

    public ServerPlayer getPlayer() {
        return player;
    }

    public Entity getEntity() {
        return entity;
    }

    public Component getDisplayName() {
        return displayName;
    }

    public String getTextName() {
        return namesProvider.textName();
    }

    public Vec3 getPosition() {
        return worldPosition;
    }

    @Override
    public PermissionSet permissions() {
        return permissions;
    }

    public CommandSourceStack withPermission(PermissionSet newPermissions) {
        return new CommandSourceStack(
                source, worldPosition, rotation, level, newPermissions, namesProvider, server, entity);
    }

    public record NamesProvider(String textName, Component displayName) {}
}
