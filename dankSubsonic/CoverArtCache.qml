import QtQuick
import qs.Common
import qs.Widgets
import qs.DCommon.Widgets

Item {
    id: root
    property string coverId: ""
    property int size: 300
    property bool round: false
    property real radius: round ? (width / 2) : Theme.cornerRadiusS
    property string fallbackIcon: "music_note"
    property color fallbackColor: Theme.surfaceContainerHighest
    property color iconColor: Theme.onSurfaceVariant

    readonly property string imageUrl: coverId ? SubsonicService.coverUrl(coverId, size) : ""

    Image {
        id: coverImage
        anchors.fill: parent
        source: root.imageUrl
        asynchronous: true
        smooth: true
        fillMode: Image.PreserveAspectCrop
        cache: true
        mipmap: true
        visible: root.imageUrl.length > 0 && root.coverId.length > 0
        sourceSize: Qt.size(root.size, root.size)
        Behavior on opacity {
            NumberAnimation { duration: 150 }
        }
        onStatusChanged: {
            if (status === Image.Ready) {
                placeholder.opacity = 0;
                coverImage.opacity = 1;
            } else if (status === Image.Error) {
                placeholder.opacity = 1;
                coverImage.opacity = 0;
            }
        }
    }

    Rectangle {
        id: placeholder
        anchors.fill: parent
        radius: root.radius
        color: root.fallbackColor
        clip: true

        DIcon {
            anchors.centerIn: parent
            name: root.fallbackIcon
            size: Math.min(root.width, root.height) * 0.45
            color: root.iconColor
        }
    }
}