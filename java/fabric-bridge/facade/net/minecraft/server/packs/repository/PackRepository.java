// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import com.google.common.collect.ImmutableList;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.repository.PackRepository}.
 */
public class PackRepository {
    private final Set<RepositorySource> sources;
    private Map<String, Pack> available = Map.of();
    private List<Pack> selected = List.of();

    public PackRepository(RepositorySource... sources) {
        Set<RepositorySource> set = new LinkedHashSet<>();
        if (sources != null) {
            Collections.addAll(set, sources);
        }
        this.sources = set;
    }

    public void reload() {
        Map<String, Pack> map = new LinkedHashMap<>();
        for (RepositorySource source : sources) {
            source.loadPacks(pack -> map.put(pack.getId(), pack));
        }
        this.available = Collections.unmodifiableMap(map);
        this.selected = rebuildSelected(getSelectedIds());
    }

    private List<Pack> rebuildSelected(Collection<String> selectedIds) {
        List<Pack> selectedAndPresent = new ArrayList<>();
        if (selectedIds != null) {
            for (String id : selectedIds) {
                Pack pack = available.get(id);
                if (pack != null) {
                    selectedAndPresent.add(pack);
                }
            }
        }
        return ImmutableList.copyOf(selectedAndPresent);
    }

    public boolean addPack(String id) {
        Pack pack = available.get(id);
        if (pack == null || selected.contains(pack)) {
            return false;
        }
        List<Pack> selectedCopy = new ArrayList<>(selected);
        selectedCopy.add(pack);
        selected = ImmutableList.copyOf(selectedCopy);
        return true;
    }

    public boolean removePack(String id) {
        Pack pack = available.get(id);
        if (pack == null || !selected.contains(pack)) {
            return false;
        }
        List<Pack> selectedCopy = new ArrayList<>(selected);
        selectedCopy.remove(pack);
        selected = ImmutableList.copyOf(selectedCopy);
        return true;
    }

    public Collection<String> getAvailableIds() {
        return available.keySet();
    }

    public Collection<Pack> getAvailablePacks() {
        return available.values();
    }

    public Collection<String> getSelectedIds() {
        List<String> ids = new ArrayList<>(selected.size());
        for (Pack p : selected) {
            ids.add(p.getId());
        }
        return ids;
    }

    public Collection<Pack> getSelectedPacks() {
        return selected;
    }

    public Pack getPack(String id) {
        return available.get(id);
    }
}
