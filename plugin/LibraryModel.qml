pragma Singleton

import QtQuick
import qs.Common
import qs.Services

Item {
    id: root

    // Current list of normalized browse entries.
    property var items: []
    // Navigation breadcrumb: [{ id, name }]
    property var stack: []
    // "artists" | "playlists" | "search"
    property string mode: "artists"
    property bool loading: false
    property string query: ""
    property string errorText: ""

    signal changed()

    function _songSubtitle(item) {
        const parts = [];
        if (item.artist) parts.push(item.artist);
        if (item.album) parts.push(item.album);
        return parts.join(" • ");
    }

    function _mapBrowse(item) {
        const type = item.itemType || (item.isDir ? "folder" : "song");
        let subtitle = "";
        if (type === "song")
            subtitle = _songSubtitle(item);
        else if (type === "album")
            subtitle = item.artist || "";
        return {
            id: item.id || "",
            name: item.name || item.title || "Unknown",
            subtitle: subtitle,
            coverId: item.coverArtId || item.coverArt || item.cover_art || "",
            itemType: type,
            durationSec: item.duration || 0
        };
    }

    function _mapChild(child) {
        return {
            id: child.id || "",
            name: child.title || "Unknown",
            subtitle: _songSubtitle(child),
            coverId: child.coverArt || child.cover_art || "",
            itemType: "song",
            durationSec: child.duration || 0
        };
    }

    function _applyBrowseList(data) {
        const arr = (data && data.items) ? data.items : [];
        items = arr.map(_mapBrowse);
        changed();
    }

    function openArtists() {
        mode = "artists";
        stack = [];
        items = [];
        errorText = "";
        loading = true;
        changed();
        SubsonicService.browse("", function(err, data) {
            loading = false;
            if (err) {
                errorText = err.message;
                items = [];
                changed();
                return;
            }
            _applyBrowseList(data);
        });
    }

    function openPlaylists() {
        mode = "playlists";
        stack = [];
        items = [];
        errorText = "";
        loading = true;
        changed();
        SubsonicService.getPlaylists(function(err, data) {
            loading = false;
            if (err) {
                errorText = err.message;
                items = [];
                changed();
                return;
            }
            const arr = (data && data.playlist) ? data.playlist : [];
            items = arr.map(function(p) {
                return {
                    id: p.id || "",
                    name: p.name || "Playlist",
                    subtitle: (p.songCount || 0) + " canciones",
                    coverId: p.coverArt || "",
                    itemType: "playlist",
                    durationSec: p.duration || 0
                };
            });
            changed();
        });
    }

    function search(q) {
        query = q;
        mode = "search";
        stack = [];
        items = [];
        errorText = "";
        if (!q || q.trim().length === 0) {
            changed();
            return;
        }
        loading = true;
        changed();
        SubsonicService.search(q.trim(), "", function(err, data) {
            loading = false;
            if (err) {
                errorText = err.message;
                items = [];
                changed();
                return;
            }
            _applyBrowseList(data);
        });
    }

    function openItem(item) {
        if (!item) return;
        if (item.itemType === "song") {
            playItem(item);
            return;
        }
        if (item.itemType === "playlist") {
            _openPlaylist(item);
            return;
        }
        _openDir(item);
    }

    function _openDir(item) {
        stack = stack.concat([{ id: item.id, name: item.name }]);
        items = [];
        errorText = "";
        loading = true;
        changed();
        SubsonicService.browse(item.id, function(err, data) {
            loading = false;
            if (err) {
                errorText = err.message;
                items = [];
                changed();
                return;
            }
            _applyBrowseList(data);
        });
    }

    function _openPlaylist(item) {
        stack = stack.concat([{ id: item.id, name: item.name }]);
        items = [];
        errorText = "";
        loading = true;
        changed();
        SubsonicService.getPlaylist(item.id, function(err, data) {
            loading = false;
            if (err) {
                errorText = err.message;
                items = [];
                changed();
                return;
            }
            const arr = (data && data.song) ? data.song : [];
            items = arr.map(_mapChild);
            changed();
        });
    }

    function goBack() {
        if (stack.length === 0) return;
        const newStack = stack.slice(0, stack.length - 1);
        stack = newStack;
        if (newStack.length === 0) {
            if (mode === "playlists") openPlaylists();
            else if (mode === "search") search(query);
            else openArtists();
            return;
        }
        const parent = newStack[newStack.length - 1];
        items = [];
        errorText = "";
        loading = true;
        changed();
        SubsonicService.browse(parent.id, function(err, data) {
            loading = false;
            if (err) {
                errorText = err.message;
                items = [];
                changed();
                return;
            }
            _applyBrowseList(data);
        });
    }

    function playItem(item) {
        if (!item || item.itemType !== "song") return;
        SubsonicService.play(item.id, "replace", function(err) {
            if (!err) QueueModel.refresh();
        });
    }

    function addToQueue(item) {
        if (!item || item.itemType !== "song") return;
        SubsonicService.addToQueue(item.id, function(err) {
            if (!err) QueueModel.refresh();
        });
    }

    function songIds() {
        const ids = [];
        for (let i = 0; i < items.length; i++) {
            if (items[i].itemType === "song" && items[i].id)
                ids.push(items[i].id);
        }
        return ids;
    }

    function playAllSongs() {
        const ids = songIds();
        if (ids.length === 0) return;
        SubsonicService.playTracks(ids, true, function(err) {
            if (!err) QueueModel.refresh();
        });
    }

    function breadcrumb() {
        if (stack.length === 0) {
            if (mode === "playlists") return "Playlists";
            if (mode === "search") return "Resultados";
            return "Artistas";
        }
        return stack[stack.length - 1].name;
    }
}
