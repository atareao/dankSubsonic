import QtQuick
import qs.Common
import qs.Modules.Plugins
import qs.DCommon.Widgets

PluginSettings {
    id: root
    pluginId: SubsonicService.pluginId

    component SectionTitle: Column {
        id: section
        property string text: ""
        width: parent.width
        spacing: Theme.spacingM

        StyledRect {
            width: parent.width
            height: Theme.dividerWidth
            radius: 0
            color: Theme.outlineVariant
        }

        StyledText {
            width: parent.width
            text: section.text
            font.pixelSize: Theme.fontSizeMedium
            font.weight: Theme.fontWeightMedium
            color: Theme.primary
            elide: Text.ElideRight
        }
    }

    SectionTitle {
        text: "Server Connection"
    }

    StringSetting {
        settingKey: "serverUrl"
        label: "Server URL"
        description: "Base URL of your Navidrome/Subsonic server (e.g., https://navidrome.example.com)"
        defaultValue: SubsonicService.defaults.serverUrl
        placeholder: "https://navidrome.example.com"
        validator: function(text) {
            if (!text) return true;
            try {
                const url = new URL(text);
                return url.protocol === "http:" || url.protocol === "https:";
            } catch (e) {
                return false;
            }
        }
        onValidChanged: {
            if (!valid && text.length > 0) {
                ToastService.showWarning("Invalid URL", "Please enter a valid HTTP/HTTPS URL");
            }
        }
    }

    StringSetting {
        settingKey: "username"
        label: "Username"
        description: "Subsonic/Navidrome username"
        defaultValue: SubsonicService.defaults.username
        placeholder: "username"
    }

    StringSetting {
        settingKey: "password"
        label: "Password"
        description: "Subsonic/Navidrome password"
        defaultValue: SubsonicService.defaults.password
        placeholder: "password"
        echoMode: TextInput.Password
    }

    SectionTitle {
        text: "API Key (Alternative Auth)"
    }

    ToggleSetting {
        settingKey: "useApiKey"
        label: "Use API Key"
        description: "Enable API key authentication instead of username/password (Navidrome only)"
        defaultValue: SubsonicService.defaults.useApiKey
        onToggled: {
            apiKeySetting.visible = checked;
        }
    }

    StringSetting {
        id: apiKeySetting
        settingKey: "apiKey"
        label: "API Key"
        description: "Navidrome API key (generate in Navidrome settings)"
        defaultValue: SubsonicService.defaults.apiKey
        placeholder: "API key"
        visible: SubsonicService.useApiKey
        echoMode: TextInput.Password
    }

    SectionTitle {
        text: "Playback & Cache"
    }

    StringSetting {
        settingKey: "mpvSocketPath"
        label: "mpv Socket Path"
        description: "Unix socket for mpv IPC communication"
        defaultValue: SubsonicService.defaults.mpvSocketPath
        placeholder: "/tmp/mpv-dank-subsonic.sock"
    }

    StringSetting {
        settingKey: "cacheDirectory"
        label: "Cache Directory"
        description: "Directory for cover art and metadata cache"
        defaultValue: SubsonicService.defaults.cacheDirectory
        placeholder: "~/.cache/dms/dank-subsonic"
    }

    EnumSetting {
        settingKey: "preferredQuality"
        label: "Preferred Quality"
        description: "Audio quality for streaming (requires server transcoding support)"
        defaultValue: SubsonicService.defaults.preferredQuality
        options: [
            { value: "original", label: "Original (no transcoding)" },
            { value: "high", label: "High (320 kbps)" },
            { value: "medium", label: "Medium (192 kbps)" },
            { value: "low", label: "Low (128 kbps)" }
        ]
    }

    SectionTitle {
        text: "Connection Test"
    }

    Row {
        spacing: Theme.spacingM
        DButton {
            text: "Test Connection"
            iconName: "wifi_find"
            variant: "tonal"
            onClicked: {
                SubsonicService.testConnection(function(success, message) {
                    if (success) {
                        ToastService.showSuccess("Connection Successful", message);
                    } else {
                        ToastService.showError("Connection Failed", message);
                    }
                });
            }
        }

        StyledText {
            id: connectionStatus
            anchors.verticalCenter: parent.verticalCenter
            text: ""
            font.pixelSize: Theme.fontSizeSmall
            color: Theme.onSurfaceVariant
        }
    }

    Connections {
        target: SubsonicService
        function onConnectionTested(success, message) {
            connectionStatus.text = success ? "✓ " + message : "✗ " + message;
            connectionStatus.color = success ? Theme.tertiary : Theme.error;
        }
    }
}