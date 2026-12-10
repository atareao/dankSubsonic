pragma Singleton

import QtQuick
import Quickshell
import qs.Common
import qs.Services

Item {
    id: root

    readonly property string pluginId: "dankSubsonic"

    readonly property var defaults: ({
        baseUrl: "http://127.0.0.1:47821",
        serverUrl: "",
        username: "",
        password: "",
        useApiKey: false,
        apiKey: "",
        mpvSocketPath: "/tmp/mpv-dank-subsonic.sock",
        cacheDirectory: "~/.cache/dms/dank-subsonic",
        preferredQuality: "original"
    })

    property string baseUrl: defaults.baseUrl
    property string serverUrl: defaults.serverUrl
    property string username: defaults.username
    property string password: defaults.password
    property bool useApiKey: defaults.useApiKey
    property string apiKey: defaults.apiKey
    property string mpvSocketPath: defaults.mpvSocketPath
    property string cacheDirectory: defaults.cacheDirectory
    property string preferredQuality: defaults.preferredQuality

    property bool pollingActive: false
    property int pollInterval: 2000

    signal statusChanged(var status)
    signal playbackChanged(bool playing)
    signal errorOccurred(string message)
    signal connectionTested(bool success, string message)

    // Optimistic playback state resolver
    PlaybackOptimism {
        id: playbackOptimism
        graceMs: 3000
    }

    // Expose optimistic playing state for UI binding
    readonly property bool optimisticPlaying: playbackOptimism.playing

    function loadSettings() {
        const load = key => PluginService.loadPluginData(pluginId, key) || defaults[key];
        baseUrl = load("baseUrl");
        serverUrl = load("serverUrl");
        username = load("username");
        password = load("password");
        useApiKey = load("useApiKey") === "true" || load("useApiKey") === true;
        apiKey = load("apiKey");
        mpvSocketPath = load("mpvSocketPath");
        cacheDirectory = load("cacheDirectory");
        preferredQuality = load("preferredQuality");
    }

    Connections {
        target: PluginService
        function onPluginDataChanged(changedPluginId) {
            if (changedPluginId === root.pluginId) {
                root.loadSettings();
            }
        }
    }

    Component.onCompleted: {
        loadSettings();
    }

    function saveSetting(key, value) {
        PluginService.savePluginData(pluginId, key, value);
    }

    function getAuthHeaders() {
        const headers = { "Content-Type": "application/json" };
        if (useApiKey && apiKey) {
            headers["X-Api-Key"] = apiKey;
        } else if (username && password) {
            const credentials = btoa(username + ":" + password);
            headers["Authorization"] = "Basic " + credentials;
        }
        return headers;
    }

    function makeRequest(method, endpoint, data, callback) {
        const xhr = new XMLHttpRequest();
        const url = baseUrl.replace(/\/$/, "") + endpoint;
        xhr.open(method, url, true);
        const headers = getAuthHeaders();
        for (const [key, value] of Object.entries(headers)) {
            xhr.setRequestHeader(key, value);
        }
        xhr.timeout = 10000;
        xhr.onload = function() {
            if (xhr.status >= 200 && xhr.status < 300) {
                try {
                    const response = xhr.responseText ? JSON.parse(xhr.responseText) : {};
                    if (response && response.ok === false) {
                        callback({ message: response.error || "Request failed" }, null);
                    } else if (response && Object.prototype.hasOwnProperty.call(response, "data")) {
                        callback(null, response.data);
                    } else {
                        callback(null, response);
                    }
                } catch (e) {
                    callback({ message: "Failed to parse response: " + e.message }, null);
                }
            } else {
                let errorMsg = "HTTP " + xhr.status;
                try {
                    const err = JSON.parse(xhr.responseText);
                    if (err.error) errorMsg = err.error;
                } catch (e) {
                    errorMsg = xhr.responseText || errorMsg;
                }
                callback({ message: errorMsg }, null);
            }
        };
        xhr.onerror = function() {
            callback({ message: "Network error" }, null);
        };
        xhr.ontimeout = function() {
            callback({ message: "Request timeout" }, null);
        };
        if (data !== undefined && data !== null) {
            xhr.send(JSON.stringify(data));
        } else {
            xhr.send();
        }
    }

    function getStatus(callback) {
        makeRequest("GET", "/api/status", null, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function browse(id, callback) {
        const params = new URLSearchParams();
        if (id) params.append("id", id);
        const qs = params.toString();
        makeRequest("GET", "/api/browse" + (qs ? "?" + qs : ""), null, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    property var lastSearchResults: null

    function search(query, type, callback) {
        if (!query || query.trim().length === 0) {
            if (callback) callback(null, []);
            return;
        }
        const params = new URLSearchParams();
        params.append("query", query);
        if (type) params.append("type", type);
        makeRequest("GET", "/api/search?" + params.toString(), null, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                lastSearchResults = data;
                if (callback) callback(null, data);
            }
        });
    }

    function getRandomSongs(count, callback) {
        const params = new URLSearchParams();
        params.append("size", count);
        makeRequest("GET", "/api/random?" + params.toString(), null, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function play(id, callback) {
        makeRequest("POST", "/api/play", { id: id, play_now: true }, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function addToQueue(id, playNow, callback) {
        makeRequest("POST", "/api/queue/add", { ids: [id], play_now: playNow === true }, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function playTracks(ids, playNow, callback) {
        makeRequest("POST", "/api/queue/add", { ids: ids, play_now: playNow === true }, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function moveInQueue(from, to, callback) {
        makeRequest("POST", "/api/queue/reorder", { from: from, to: to }, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function removeFromQueue(id, callback) {
        makeRequest("POST", "/api/queue/remove", { ids: [id] }, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    // Optimistic control functions
    function controlPlay() {
        const now = Date.now()
        const result = playbackOptimism.command(true, now)
        if (result.changed) {
            playbackChanged(result.state.playing)
        }
        makeRequest("POST", "/api/control/play", null, function(err) {
            if (err) {
                const revert = playbackOptimism.commandFailed()
                if (revert.changed) {
                    playbackChanged(revert.state.playing)
                }
                errorOccurred(err.message);
            }
        });
    }

    function controlPause() {
        const now = Date.now()
        const result = playbackOptimism.command(false, now)
        if (result.changed) {
            playbackChanged(result.state.playing)
        }
        makeRequest("POST", "/api/control/pause", null, function(err) {
            if (err) {
                const revert = playbackOptimism.commandFailed()
                if (revert.changed) {
                    playbackChanged(revert.state.playing)
                }
                errorOccurred(err.message);
            }
        });
    }

    function controlNext() {
        makeRequest("POST", "/api/control/next", null, function(err) {
            if (err) errorOccurred(err.message);
        });
    }

    function controlPrev() {
        makeRequest("POST", "/api/control/prev", null, function(err) {
            if (err) errorOccurred(err.message);
        });
    }

    function controlSeek(ms) {
        makeRequest("POST", "/api/control/seek", { position: ms }, function(err) {
            if (err) errorOccurred(err.message);
        });
    }

    function controlVolume(v) {
        makeRequest("POST", "/api/control/volume", { volume: v }, function(err) {
            if (err) errorOccurred(err.message);
        });
    }

    function getPlaylists(callback) {
        makeRequest("GET", "/api/playlists", null, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function getPlaylist(id, callback) {
        makeRequest("GET", "/api/playlist?id=" + encodeURIComponent(id), null, function(err, data) {
            if (err) {
                errorOccurred(err.message);
                if (callback) callback(err, null);
            } else {
                if (callback) callback(null, data);
            }
        });
    }

    function coverUrl(coverId, size) {
        const params = new URLSearchParams();
        params.append("id", coverId);
        if (size) params.append("size", size);
        return baseUrl.replace(/\/$/, "") + "/api/cover?" + params.toString();
    }

    function testConnection(callback) {
        makeRequest("GET", "/api/status", null, function(err, data) {
            if (err) {
                connectionTested(false, err.message);
                if (callback) callback(false, err.message);
            } else if (data && data.connected === true) {
                connectionTested(true, "Connected to " + (data.serverName || "Subsonic server"));
                if (callback) callback(true, "Connected");
            } else {
                connectionTested(false, "Server not connected");
                if (callback) callback(false, "Server not connected");
            }
        });
    }

    property var pollTimer: Timer {
        interval: root.pollInterval
        running: root.pollingActive
        repeat: true
        onTriggered: {
            root.getStatus(function(err, data) {
                if (!err && data) {
                    const now = Date.now()
                    const result = playbackOptimism.statusUpdate(data.isPlaying === true || data.playing === true, now)
                    if (result.changed) {
                        playbackChanged(result.state.playing)
                    }
                    root.statusChanged(data);
                }
            });
        }
    }

    function startPolling() {
        if (pollingActive) return;
        pollingActive = true;
        pollTimer.running = true;
        getStatus(function(err, data) {
            if (!err && data) {
                const now = Date.now()
                const result = playbackOptimism.statusUpdate(data.isPlaying === true || data.playing === true, now)
                if (result.changed) {
                    playbackChanged(result.state.playing)
                }
                statusChanged(data);
            }
        });
    }

    function stopPolling() {
        pollingActive = false;
        pollTimer.running = false;
    }
}
