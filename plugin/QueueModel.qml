pragma Singleton

import QtQuick
import qs.Common
import qs.Services

Item {
    id: root

    readonly property string pluginId: "dankSubsonic"

    property var queueItems: []
    property string currentTrackId: ""
    property bool loading: false

    signal queueRefreshed()
    signal errorOccurred(string message)

    function _mapEntry(item, index) {
        const rawDuration = item.duration !== undefined && item.duration !== null ? Number(item.duration) : 0;
        return {
            trackId: item.id || "",
            title: item.title || "Unknown Title",
            artist: item.artist || "Unknown Artist",
            album: item.album || "Unknown Album",
            durationMs: isFinite(rawDuration) ? rawDuration * 1000 : 0,
            coverId: item.coverArt || item.cover_art || item.cover_id || "",
            isCurrent: (item.id || "") !== "" && (item.id || "") === root.currentTrackId,
            index: index
        };
    }

    function refresh() {
        if (loading) return;
        loading = true;
        SubsonicService.makeRequest("GET", "/api/queue", null, function(err, data) {
            loading = false;
            if (err) {
                errorOccurred(err.message);
                queueItems = [];
                queueRefreshed();
            } else {
                const entries = (data && data.entry) ? data.entry : [];
                queueItems = entries.map(root._mapEntry);
                queueRefreshed();
            }
        });
    }

    function setCurrentTrackId(id) {
        currentTrackId = id || "";
        for (let i = 0; i < queueItems.length; i++) {
            const item = queueItems[i];
            item.isCurrent = item.trackId !== "" && item.trackId === currentTrackId;
        }
        queueItems = queueItems.slice();
    }

    function fromStatus(status) {
        if (!status) return;
        setCurrentTrackId(status.currentTrack ? status.currentTrack.id : "");
        refresh();
    }

    function playAt(index) {
        if (index < 0 || index >= queueItems.length) return;
        const item = queueItems[index];
        SubsonicService.play(item.trackId, "replace", function(err) {
            if (!err) {
                currentTrackId = item.trackId;
                refresh();
            }
        });
    }

    function removeAt(index) {
        if (index < 0 || index >= queueItems.length) return;
        const item = queueItems[index];
        SubsonicService.removeFromQueue(item.trackId, function(err) {
            if (!err) refresh();
        });
    }

    function moveItem(fromIndex, toIndex) {
        if (fromIndex < 0 || fromIndex >= queueItems.length) return;
        if (toIndex < 0 || toIndex >= queueItems.length) return;
        if (fromIndex === toIndex) return;
        SubsonicService.moveInQueue(fromIndex, toIndex, function(err) {
            if (!err) refresh();
        });
    }

    function addTrack(trackId) {
        SubsonicService.addToQueue(trackId, function(err) {
            if (!err) refresh();
        });
    }

    function getCurrentItem() {
        for (let i = 0; i < queueItems.length; i++) {
            if (queueItems[i].isCurrent) return queueItems[i];
        }
        return null;
    }
}
