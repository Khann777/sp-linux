pragma Singleton
import Quickshell
import Quickshell.Services.Pipewire
import QtQuick

Singleton {
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool ready: sink?.ready && sink?.audio ? true : false
    readonly property real volume: ready ? sink.audio.volume : 0
    readonly property bool muted: ready ? sink.audio.muted : true
    readonly property var outputs: Pipewire.nodes.values.filter(node => node.isSink && !node.isStream && node.audio)

    readonly property var source: Pipewire.defaultAudioSource
    readonly property var inputs: Pipewire.nodes.values.filter(node => !node.isSink && !node.isStream && node.audio)
    // Программы, которые сейчас играют звук
    readonly property var players: Pipewire.nodes.values.filter(node => node.isSink && node.isStream && node.audio)

    readonly property string icon: !ready || muted || volume === 0 ? "volume-off" : volume < 0.5 ? "volume-low" : "volume"

    function setVolume(value: real): void {
        if (!ready)
            return;
        sink.audio.muted = false;
        sink.audio.volume = Math.max(0, Math.min(1, value));
    }

    function toggleMute(): void {
        if (ready)
            sink.audio.muted = !sink.audio.muted;
    }

    function select(node: var): void {
        Pipewire.preferredDefaultAudioSink = node;
    }

    function selectInput(node: var): void {
        Pipewire.preferredDefaultAudioSource = node;
    }

    // Без этого PipeWire не присылает громкость
    PwObjectTracker {
        objects: [Pipewire.defaultAudioSink]
    }
}
