import QtQuick
import Quickshell
import qs.Common
import qs.Services
import qs.Widgets
import qs.DCommon.Widgets
import "."

QtObject {
    id: root

    property var pluginService: null
    property string pluginId: "dankSubsonic"
    property string trigger: ""
    property var lastQuery: ""
    property int debounceMs: 300
    property var pendingSearch: null

    signal itemsChanged

    Component.onCompleted: {
        if (!pluginService) return;
        trigger = pluginService.loadPluginData(pluginId, "trigger", "♪");
    }

    function getItems(query) {
        if (!query || query.trim().length === 0) {
            return getEmptyItems();
        }

        const trimmedQuery = query.trim();
        lastQuery = trimmedQuery;

        if (pendingSearch) {
            clearTimeout(pendingSearch);
        }

        pendingSearch = setTimeout(function() {
            performSearch(trimmedQuery);
        }, debounceMs);

        return getLoadingItems(trimmedQuery);
    }

    function performSearch(query) {
        SubsonicService.search(query, "", function(err, data) {
            if (err) {
                root.itemsChanged();
                return;
            }
            root.itemsChanged();
        });
    }

    function getEmptyItems() {
        return [{
            name: "Search Navidrome…",
            icon: "material:music_note",
            comment: "Type to search artists, albums, songs, playlists",
            action: "none",
            categories: ["Dank Subsonic"]
        }];
    }

    function getLoadingItems(query) {
        return [{
            name: "Searching…",
            icon: "material:hourglass_empty",
            comment: "Searching for \"" + query + "\"",
            action: "none",
            categories: ["Dank Subsonic"]
        }];
    }

    function buildResultItems(query) {
        const results = [];
        const data = getLastSearchResults();
        if (!data) return getEmptyItems();

        const addSection = (title, items, iconName, type) => {
            if (!items || !items.length) return;
            results.push({
                name: title,
                icon: "material:" + iconName,
                comment: items.length + " result(s)",
                action: "section:" + type,
                categories: ["Dank Subsonic"],
                isSection: true
            });
            items.forEach(item => {
                results.push(buildItem(item, type));
            });
        };

        addSection("Artists", data.artists, "person", "artist");
        addSection("Albums", data.albums, "album", "album");
        addSection("Songs", data.songs, "music_note", "song");
        addSection("Playlists", data.playlists, "queue_music", "playlist");

        if (results.length === 0) {
            return [{
                name: "No results",
                icon: "material:search_off",
                comment: "No matches for \"" + query + "\"",
                action: "none",
                categories: ["Dank Subsonic"]
            }];
        }

        return results;
    }

    function getLastSearchResults() {
        if (!SubsonicService || !SubsonicService.lastSearchResults) return null;
        return SubsonicService.lastSearchResults;
    }

    function buildItem(item, type) {
        const id = item.id;
        const title = item.name || item.title || "Unknown";
        const subtitle = item.artist || item.albumArtist || "";
        const coverId = item.coverArt || item.cover_id || "";
        const duration = item.duration ? formatDuration(item.duration) : "";

        let comment = subtitle;
        if (duration) comment = subtitle ? subtitle + " • " + duration : duration;

        return {
            name: title,
            icon: coverId ? "image:" + SubsonicService.coverUrl(coverId, 64) : "material:music_note",
            comment: comment,
            action: "play:" + type + ":" + id,
            categories: ["Dank Subsonic"],
            trackId: id,
            coverId: coverId,
            itemType: type,
            duration: duration
        };
    }

    function formatDuration(seconds) {
        const total = Math.floor(Number(seconds));
        if (!isFinite(total) || total <= 0) return "";
        const minutes = Math.floor(total / 60);
        const secs = total % 60;
        return minutes + ":" + (secs < 10 ? "0" : "") + secs;
    }

    function executeItem(item) {
        if (!item?.action) return;
        const actionParts = item.action.split(":");
        const actionType = actionParts[0];
        const actionData = actionParts.slice(1).join(":");

        switch (actionType) {
        case "play":
            const type = actionParts[1];
            const id = actionParts[2];
            handlePlayAction(type, id, item);
            break;
        case "play_next":
            handlePlayNextAction(item);
            break;
        case "add_to_queue":
            handleAddToQueueAction(item);
            break;
        default:
            break;
        }
    }

    function handlePlayAction(type, id, item) {
        let queueMode = "replace";
        if (item.modifiers && item.modifiers.shift) {
            queueMode = "next";
        } else if (item.modifiers && item.modifiers.control) {
            queueMode = "append";
        }
        SubsonicService.play(id, queueMode, function(err) {
            if (!err) {
                SubsonicService.startPolling();
                ToastService.showInfo("Dank Subsonic", "Playing " + (item.name || "track"));
            }
        });
    }

    function handlePlayNextAction(item) {
        SubsonicService.addToQueue(item.trackId, function(err) {
            if (!err) {
                ToastService.showInfo("Dank Subsonic", "Added to play next");
            }
        });
    }

    function handleAddToQueueAction(item) {
        SubsonicService.addToQueue(item.trackId, function(err) {
            if (!err) {
                ToastService.showInfo("Dank Subsonic", "Added to queue");
            }
        });
    }

    onTriggerChanged: {
        if (!pluginService) return;
        pluginService.savePluginData(pluginId, "trigger", trigger);
    }
}