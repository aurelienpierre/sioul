// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A page's scroll kept on this device between starts (docs/android.md,
// "Starting"): where `view` was scrolled is kept with how each page was left
// (`viewNumber("scroll.<key>")`, never shared) when the page is left and when
// Sioul goes to the background (Android may end it there), never at each
// movement; at the next start it is given back once, as soon as the content
// is tall enough to hold it, and only in the first moments the content shows:
// a list that has shown its top for a while, or that the person moved first,
// never jumps.
//
// One beside each scrolling view whose place is kept: `view` is the
// ListView, or the ScrollView or Flickable its rows scroll in.
//
// In memory only (`writes: false`), for a page let go while Sioul runs
// (PageKeeper.qml): nothing is read or written; the page gives `place()` in its
// `keptState()` and hands it back to `restore(place)` when it is made again,
// given back the same way, once the content holds it.

import QtQuick
import QtQuick.Templates as T

Item {
    id: kept

    required property var sioul
    // Its name among the page's kept numbers ("porch", "tasks-now", "tasks-list"); none in memory only.
    property string key: ""
    // Kept on this device between starts; false: in memory only, by the page (`place`, `restore`).
    property bool writes: true
    // A place handed back by the page made again (`restore`), plus one; 0: none.
    property real given: 0
    // The view whose scroll is kept.
    property Item view: null

    // The Flickable that scrolls.
    readonly property Flickable flick: (kept.view as Flickable) ?? (kept.view as T.ScrollView)?.contentItem as Flickable ?? null
    // The place to give back, as kept (its distance from the top, plus one; 0: none), read once;
    // or as the page handed it back.
    readonly property real wanted: kept.given > 0 ? kept.given : kept.writes && kept.sioul && typeof kept.sioul.viewNumber === "function" ? kept.sioul.viewNumber(kept.name) : 0
    // Given back, or no longer to give: the person moved first, or the content showed a while.
    property bool done: false
    readonly property string name: "scroll." + kept.key

    width: 0
    height: 0

    Component.onCompleted: kept.give()
    onFlickChanged: kept.give()

    function give() {
        if (kept.done || kept.wanted <= 0 || kept.flick === null)
            return
        if (kept.flick.contentHeight > 0 && !late.running)
            late.start()
        // A ListView lays its new rows out at its next polish: laid out now, so that its height holds.
        const rows = kept.flick as ListView
        if (rows !== null)
            rows.forceLayout()
        const y = kept.wanted - 1
        if (kept.flick.contentHeight - kept.flick.height < y)
            return
        kept.flick.contentY = kept.flick.originY + y
        // A view that goes back to its top after its rows came (a ListView given a new model)
        // is put back once more at the next turn of the event loop; then it is done.
        if (again.tried)
            kept.done = true
        else
            again.restart()
    }

    // Where the view is now, as `restore` takes it back (its distance from the top, plus one).
    function place() {
        return kept.flick === null ? 0 : Math.max(0, Math.round(kept.flick.contentY - kept.flick.originY)) + 1
    }

    // A place handed back by a page made again (`place()` before it was let go): given back once
    // the content holds it, as at a start; never after the person moved, nor once the content
    // showed a while.
    function restore(place) {
        if (!(place > 1))
            return
        late.stop()
        again.tried = false
        kept.done = false
        kept.given = place
        kept.give()
    }

    // No Sioul to keep it in (a page being taken down, its bindings undone): nothing kept (a
    // TypeError in a log of 24 December).
    function save() {
        if (!kept.writes || kept.flick === null || !kept.sioul || typeof kept.sioul.setViewNumber !== "function")
            return
        kept.sioul.setViewNumber(kept.name, Math.max(0, Math.round(kept.flick.contentY - kept.flick.originY)) + 1)
    }

    Timer {
        id: again

        property bool tried: false

        interval: 0
        onTriggered: {
            again.tried = true
            kept.give()
        }
    }

    // The content has shown for a moment without room for the place: none is given back after.
    Timer {
        id: late

        interval: 1500
        onTriggered: kept.done = true
    }

    Connections {
        target: kept.flick
        ignoreUnknownSignals: true

        function onContentHeightChanged() {
            kept.give()
        }
        function onHeightChanged() {
            kept.give()
        }
        function onMovementStarted() {
            kept.done = true
        }
    }
    // Left: kept (the page hidden, or Sioul in the background).
    onVisibleChanged: {
        if (!kept.visible)
            kept.save()
    }
    Connections {
        target: Qt.application

        function onStateChanged() {
            if (Application.state !== Qt.ApplicationActive && kept.visible)
                kept.save()
        }
    }
}
