pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.Common
import qs.Services
import qs.Widgets
import qs.DCommon.Widgets
import qs.Modules.Plugins
import qs.Modules.DBar.Widgets
import "."

PluginComponent {
    id: root

    readonly property string servicePluginId: SubsonicService.pluginId

    property bool hasMedia: false
    property var currentTrack: null
    property bool playing: false
    property bool connected: false
    property int currentTab: 0

    function formatDuration(seconds) {
        const total = Math.floor(Number(seconds));
        if (!isFinite(total) || total <= 0) return "";
        const minutes = Math.floor(total / 60);
        const secs = total % 60;
        return minutes + ":" + (secs < 10 ? "0" : "") + secs;
    }

    function switchTab(index) {
        currentTab = index;
        if (index === 1) {
            if (LibraryModel.mode !== "artists" || LibraryModel.items.length === 0)
                LibraryModel.openArtists();
        } else if (index === 2) {
            if (LibraryModel.mode !== "playlists")
                LibraryModel.openPlaylists();
        }
    }

    Connections {
        target: SubsonicService
        function onStatusChanged(status) {
            if (!status) return;
            root.connected = status.connected === true;
            root.hasMedia = root.connected && !!status.currentTrack;
            root.currentTrack = status.currentTrack || null;
            QueueModel.fromStatus(status);
        }
        function onErrorOccurred(message) {
            console.warn("DankSubsonic: " + message);
        }
    }

    Connections {
        target: SubsonicService
        function onPlaybackChanged(playing) {
            root.playing = playing
        }
    }

    Component.onCompleted: SubsonicService.startPolling()


    component QueueRow: DListItem {
        id: queueRow
        required property var modelData
        required property int index

        width: ListView.view ? ListView.view.width : 320
        radius: Theme.cornerRadiusS
        surfaceColor: modelData?.isCurrent ? Theme.withAlpha(Theme.primaryContainer, 0.5) : undefined
        onClicked: QueueModel.playAt(modelData.index)

        Row {
            anchors.fill: parent
            anchors.leftMargin: Theme.spacingS
            anchors.rightMargin: Theme.spacingS
            spacing: Theme.spacingS

            CoverArtCache {
                width: Theme.listItemHeight - Theme.spacingXS * 2
                height: width
                anchors.verticalCenter: parent.verticalCenter
                coverId: queueRow.modelData?.coverId || ""
                size: 64
                round: true
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - (Theme.listItemHeight - Theme.spacingXS * 2) - removeBtn.width - Theme.spacingS * 3
                spacing: 2

                StyledText {
                    width: parent.width
                    text: queueRow.modelData?.title || "Unknown Title"
                    font.pixelSize: Theme.fontSizeMedium
                    font.weight: queueRow.modelData?.isCurrent ? Font.Bold : Font.Normal
                    color: Theme.onSurface
                    elide: Text.ElideRight
                }
                StyledText {
                    width: parent.width
                    text: (queueRow.modelData?.artist || "Unknown Artist") + (queueRow.modelData?.album ? " • " + queueRow.modelData.album : "")
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.onSurfaceVariant
                    elide: Text.ElideRight
                }
            }

            DIconButton {
                id: removeBtn
                anchors.verticalCenter: parent.verticalCenter
                iconName: "close"
                size: "s"
                tooltipText: "Quitar de la cola"
                onClicked: QueueModel.removeAt(queueRow.modelData.index)
            }
        }
    }

    component LibraryRow: DListItem {
        id: libRow
        required property var modelData
        required property int index

        readonly property bool isSong: modelData?.itemType === "song"

        width: ListView.view ? ListView.view.width : 320
        radius: Theme.cornerRadiusS
        onClicked: LibraryModel.openItem(modelData)

        Row {
            anchors.fill: parent
            anchors.leftMargin: Theme.spacingS
            anchors.rightMargin: Theme.spacingS
            spacing: Theme.spacingS

            CoverArtCache {
                width: Theme.listItemHeight - Theme.spacingXS * 2
                height: width
                anchors.verticalCenter: parent.verticalCenter
                coverId: libRow.modelData?.coverId || ""
                size: 64
                round: libRow.modelData?.itemType === "artist"
                fallbackIcon: libRow.modelData?.itemType === "artist" ? "person" : (libRow.modelData?.itemType === "playlist" ? "queue_music" : "music_note")
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - (Theme.listItemHeight - Theme.spacingXS * 2) - (libRow.isSong ? (durText.width + addBtn.width + Theme.spacingXS * 2) : 0) - Theme.spacingS * 3
                spacing: 2

                StyledText {
                    width: parent.width
                    text: libRow.modelData?.name || "Unknown"
                    font.pixelSize: Theme.fontSizeMedium
                    color: Theme.onSurface
                    elide: Text.ElideRight
                }
                StyledText {
                    width: parent.width
                    visible: text.length > 0
                    text: libRow.modelData?.subtitle || ""
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.onSurfaceVariant
                    elide: Text.ElideRight
                }
            }

            Row {
                visible: libRow.isSong
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.spacingXS

                StyledText {
                    id: durText
                    anchors.verticalCenter: parent.verticalCenter
                    text: libRow.modelData?.durationSec ? root.formatDuration(libRow.modelData.durationSec) : ""
                    font.pixelSize: Theme.fontSizeSmall
                    color: Theme.onSurfaceVariant
                }

                DIconButton {
                    id: addBtn
                    anchors.verticalCenter: parent.verticalCenter
                    iconName: "playlist_add"
                    size: "s"
                    tooltipText: "Añadir a la cola"
                    onClicked: LibraryModel.addToQueue(libRow.modelData)
                }
            }
        }
    }

    horizontalBarPill: Row {
        spacing: Theme.spacingXS
        height: Theme.barHeight

        DIcon {
            visible: !root.hasMedia
            name: "music_note"
            size: Theme.iconSize
            color: root.connected ? Theme.widgetIconColor : Theme.error
            anchors.verticalCenter: parent.verticalCenter
        }
        StyledText {
            visible: !root.hasMedia
            text: root.connected ? "Subsonic" : "Offline"
            font.pixelSize: Theme.fontSizeSmall
            color: Theme.widgetTextColor
            elide: Text.ElideRight
            width: Math.min(implicitWidth, 200)
            anchors.verticalCenter: parent.verticalCenter
        }

        CoverArtCache {
            visible: root.hasMedia
            width: Theme.iconSizeMedium
            height: width
            anchors.verticalCenter: parent.verticalCenter
            coverId: root.currentTrack?.coverArtId || ""
            size: 64
            round: false
            radius: Theme.cornerRadiusXS
        }

        AudioVisualization {
            visible: root.hasMedia && CavaService.cavaAvailable && SettingsData.audioVisualizerEnabled
            enabled: root.surfaceLive
            width: Theme.iconSizeMedium
            height: Theme.iconSizeMedium
            anchors.verticalCenter: parent.verticalCenter
        }

        DIconButton {
            visible: root.hasMedia
            anchors.verticalCenter: parent.verticalCenter
            iconName: "skip_previous"
            buttonSize: Theme.iconSizeMedium
            iconSize: 12
            widthMode: "narrow"
            iconColor: Theme.widgetIconColor
            tooltipText: "Anterior"
            Accessible.name: "Anterior"
            onClicked: SubsonicService.controlPrev()
        }
        DIconButton {
            visible: root.hasMedia
            anchors.verticalCenter: parent.verticalCenter
            iconName: root.playing ? "pause" : "play_arrow"
            buttonSize: Theme.iconSizeMedium
            iconSize: 12
            widthMode: "narrow"
            iconColor: Theme.widgetIconColor
            tooltipText: root.playing ? "Pausar" : "Reproducir"
            Accessible.name: root.playing ? "Pausar" : "Reproducir"
            onClicked: {
                if (root.playing)
                    SubsonicService.controlPause();
                else
                    SubsonicService.controlPlay();
            }
        }
        DIconButton {
            visible: root.hasMedia
            anchors.verticalCenter: parent.verticalCenter
            iconName: "skip_next"
            buttonSize: Theme.iconSizeMedium
            iconSize: 12
            widthMode: "narrow"
            iconColor: Theme.widgetIconColor
            tooltipText: "Siguiente"
            Accessible.name: "Siguiente"
            onClicked: SubsonicService.controlNext()
        }

        Column {
            visible: root.hasMedia
            width: 180
            anchors.verticalCenter: parent.verticalCenter
            spacing: 0

            StyledText {
                width: parent.width
                text: root.currentTrack?.title || ""
                elide: Text.ElideRight
                font.pixelSize: Theme.barTextSize(root.barThickness, root.barConfig?.fontScale, root.barConfig?.maximizeWidgetText)
                color: Theme.widgetTextColor
            }
            StyledText {
                width: parent.width
                text: root.currentTrack?.artist || ""
                elide: Text.ElideRight
                font.pixelSize: Theme.barTextSize(root.barThickness, root.barConfig?.fontScale, root.barConfig?.maximizeWidgetText)
                color: Theme.widgetTextColor
                opacity: 0.7
            }
        }
    }

    popoutContent: Component {
        Item {
            id: popout
            implicitWidth: 400
            implicitHeight: 560

            Component.onCompleted: {
                QueueModel.refresh();
                LibraryModel.openArtists();
            }

            Row {
                id: header
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.margins: Theme.spacingM
                spacing: Theme.spacingM
                height: 64

                CoverArtCache {
                    width: 64
                    height: 64
                    anchors.verticalCenter: parent.verticalCenter
                    coverId: root.currentTrack?.coverArtId || ""
                    size: 192
                    round: false
                    radius: Theme.cornerRadiusS
                }

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 64 - Theme.spacingM
                    spacing: 2

                    StyledText {
                        width: parent.width
                        text: root.currentTrack?.title || "Sin reproducción"
                        font.pixelSize: Theme.fontSizeLarge
                        font.weight: Font.Bold
                        color: Theme.onSurface
                        elide: Text.ElideRight
                    }
                    StyledText {
                        width: parent.width
                        text: root.currentTrack?.artist || ""
                        color: Theme.onSurfaceVariant
                        elide: Text.ElideRight
                    }
                    StyledText {
                        text: root.connected ? "Conectado" : "Desconectado"
                        font.pixelSize: Theme.fontSizeSmall
                        color: root.connected ? Theme.primary : Theme.error
                    }
                }
            }

            Row {
                id: controls
                anchors.top: header.bottom
                anchors.topMargin: Theme.spacingS
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: Theme.spacingL

                DIconButton { iconName: "skip_previous"; size: "m"; onClicked: SubsonicService.controlPrev() }
                DIconButton {
                    iconName: root.playing ? "pause" : "play_arrow"
                    size: "m"
                    onClicked: { if (root.playing) SubsonicService.controlPause(); else SubsonicService.controlPlay(); }
                }
                DIconButton { iconName: "skip_next"; size: "m"; onClicked: SubsonicService.controlNext() }
            }

            DTabBar {
                id: tabs
                anchors.top: controls.bottom
                anchors.topMargin: Theme.spacingS
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: Theme.spacingM
                anchors.rightMargin: Theme.spacingM
                currentIndex: root.currentTab
                model: [
                    { "text": "Cola", "icon": "queue_music" },
                    { "text": "Artistas", "icon": "person" },
                    { "text": "Playlists", "icon": "playlist_play" },
                    { "text": "Buscar", "icon": "search" }
                ]
                onTabClicked: index => root.switchTab(index)
            }

            Item {
                id: contentArea
                anchors.top: tabs.bottom
                anchors.topMargin: Theme.spacingS
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.leftMargin: Theme.spacingM
                anchors.rightMargin: Theme.spacingM
                anchors.bottomMargin: Theme.spacingM

                // ----- Queue tab -----
                DListView {
                    id: queueList
                    anchors.fill: parent
                    visible: root.currentTab === 0
                    clip: true
                    model: QueueModel.queueItems
                    spacing: Theme.groupedListGap
                    delegate: QueueRow {}
                }

                StyledText {
                    visible: root.currentTab === 0 && QueueModel.queueItems.length === 0
                    anchors.centerIn: parent
                    text: "Cola vacía"
                    color: Theme.onSurfaceVariant
                }

                // ----- Library tabs (Artistas / Playlists / Buscar) -----
                Item {
                    id: libraryArea
                    anchors.fill: parent
                    visible: root.currentTab >= 1

                    Row {
                        id: libTop
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 40
                        spacing: Theme.spacingS

                        DIconButton {
                            id: backBtn
                            visible: LibraryModel.stack.length > 0
                            anchors.verticalCenter: parent.verticalCenter
                            iconName: "arrow_back"
                            size: "s"
                            tooltipText: "Atrás"
                            onClicked: LibraryModel.goBack()
                        }

                        DSearchField {
                            id: searchField
                            visible: root.currentTab === 3
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - (playAllBtn.visible ? playAllBtn.width + Theme.spacingS : 0)
                            placeholderText: "Buscar artistas, álbumes, canciones…"
                            showClearButton: true
                            onTextEdited: searchDebounce.restart()
                            onAccepted: {
                                searchDebounce.stop();
                                LibraryModel.search(text);
                            }
                            onCleared: LibraryModel.search("")
                        }

                        Timer {
                            id: searchDebounce
                            interval: 350
                            repeat: false
                            onTriggered: LibraryModel.search(searchField.text)
                        }

                        StyledText {
                            visible: root.currentTab !== 3
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - (backBtn.visible ? backBtn.width + Theme.spacingS : 0) - (playAllBtn.visible ? playAllBtn.width + Theme.spacingS : 0)
                            text: LibraryModel.breadcrumb()
                            font.pixelSize: Theme.fontSizeMedium
                            font.weight: Font.Bold
                            color: Theme.onSurface
                            elide: Text.ElideRight
                        }

                        DIconButton {
                            id: playAllBtn
                            visible: root.currentTab !== 3 && LibraryModel.songIds().length > 0
                            anchors.verticalCenter: parent.verticalCenter
                            iconName: "play_circle"
                            size: "s"
                            tooltipText: "Reproducir todo"
                            onClicked: LibraryModel.playAllSongs()
                        }
                    }

                    DSpinner {
                        anchors.centerIn: parent
                        visible: LibraryModel.loading
                        running: LibraryModel.loading
                        size: 36
                    }

                    DListView {
                        id: libraryList
                        anchors.top: libTop.bottom
                        anchors.topMargin: Theme.spacingXS
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        visible: !LibraryModel.loading && LibraryModel.items.length > 0
                        clip: true
                        model: LibraryModel.items
                        spacing: Theme.groupedListGap
                        delegate: LibraryRow {}
                    }

                    StyledText {
                        visible: !LibraryModel.loading && LibraryModel.items.length === 0 && LibraryModel.errorText === ""
                        anchors.centerIn: parent
                        text: root.currentTab === 3 ? "Escribe para buscar" : "Sin resultados"
                        color: Theme.onSurfaceVariant
                    }

                    StyledText {
                        visible: LibraryModel.errorText !== ""
                        anchors.centerIn: parent
                        width: parent.width
                        text: LibraryModel.errorText
                        color: Theme.error
                        wrapMode: Text.WordWrap
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }
        }
    }
}
