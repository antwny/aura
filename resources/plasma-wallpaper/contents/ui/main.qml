import QtQuick
import QtMultimedia
import org.kde.plasma.plasmoid

WallpaperItem {
    id: wallpaper
    anchors.fill: parent

    readonly property url videoSource: configuration.VideoSource || ""
    readonly property url posterSource: configuration.PosterSource || ""
    readonly property bool paused: configuration.Paused === true
    readonly property bool muted: configuration.Muted !== false
    readonly property real volume: Math.max(0, Math.min(1, Number(configuration.Volume) || 0))
    readonly property int scaleMode: Number(configuration.FillMode)
    property bool frameReady: false
    property bool failed: false

    function reconcilePlayback() {
        if (!videoSource || paused) {
            player.pause()
        } else if (player.playbackState !== MediaPlayer.PlayingState) {
            player.play()
        }
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
    }

    Image {
        id: poster
        anchors.fill: parent
        source: wallpaper.posterSource
        asynchronous: true
        cache: false
        fillMode: wallpaper.scaleMode === 0 ? Image.Stretch
                  : wallpaper.scaleMode === 1 ? Image.PreserveAspectFit
                  : Image.PreserveAspectCrop
        visible: !wallpaper.frameReady || wallpaper.failed
    }

    VideoOutput {
        id: video
        anchors.fill: parent
        // Keep the sink active while the poster covers startup and seek frames.
        opacity: wallpaper.frameReady && !wallpaper.failed ? 1 : 0
        fillMode: wallpaper.scaleMode === 0 ? VideoOutput.Stretch
                  : wallpaper.scaleMode === 1 ? VideoOutput.PreserveAspectFit
                  : VideoOutput.PreserveAspectCrop
    }

    Connections {
        target: video.videoSink
        function onVideoFrameChanged(frame) {
            wallpaper.frameReady = true
        }
    }

    MediaPlayer {
        id: player
        source: wallpaper.videoSource
        videoOutput: video
        loops: MediaPlayer.Infinite
        audioOutput: AudioOutput {
            muted: wallpaper.muted
            volume: wallpaper.volume
        }
        onErrorOccurred: function(error, errorString) {
            wallpaper.failed = true
            console.warn("Aura wallpaper playback:", errorString)
        }
        onMediaStatusChanged: Qt.callLater(wallpaper.reconcilePlayback)
    }

    // Qt can finish loading a source after the initial play() call, or miss
    // a play() issued while the decoder is being recreated after a pause.
    Timer {
        interval: 400
        repeat: true
        running: !!wallpaper.videoSource && !wallpaper.paused && !wallpaper.failed
                 && player.playbackState !== MediaPlayer.PlayingState
        onTriggered: {
            if (player.mediaStatus !== MediaPlayer.LoadingMedia)
                wallpaper.reconcilePlayback()
        }
    }

    onVideoSourceChanged: {
        frameReady = false
        failed = false
        Qt.callLater(reconcilePlayback)
    }
    onPausedChanged: reconcilePlayback()
    Component.onCompleted: reconcilePlayback()
}
