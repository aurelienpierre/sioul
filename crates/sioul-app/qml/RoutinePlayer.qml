// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A routine played in a small window of its own that stays on top, on a
// computer: what it shows is RoutinePanel.qml. A phone has no such window:
// the panel shows over the main window's pages (main.qml), and this file is
// left out of its build (build.rs, `desktop_only`).

import QtQuick

SioulWindow {
    id: player

    required property var sioul
    // What the window shows, for the window's images.
    readonly property alias face: panel.face

    // What a step opens: "porch", "sioul:task/<UID>".
    signal openThing(string what)

    function play(routine) {
        panel.play(routine)
    }
    function stop() {
        panel.stop()
    }
    // Whether `session` is the timer this window shows (`RoutinePanel::times`).
    function times(session) {
        return player.visible && panel.times(session)
    }

    title: panel.routine ? panel.routine.title : ""
    width: 340
    height: panel.implicitHeight
    minimumWidth: 300
    flags: Qt.Window | Qt.WindowStaysOnTopHint
    visible: false

    // Closed: hidden, its time standing still until it is played again; its step's timer stopped.
    onClosing: {
        panel.endTimer()
        panel.visible = false
    }
    onVisibleChanged: {
        if (!player.visible || player.screen === null)
            return
        // Out of the way: the bottom right corner of its screen, kept within it
        // (the desktop's available size spans every screen), above a panel.
        const screen = player.screen
        player.x = Math.min(screen.virtualX + screen.width, screen.desktopAvailableWidth) - player.width - 40
        player.y = Math.min(screen.virtualY + screen.height, screen.desktopAvailableHeight) - player.height - 60
    }

    RoutinePanel {
        id: panel

        anchors.fill: parent
        sioul: player.sioul
        theme: player.theme
        onOpenThing: what => player.openThing(what)
        onWantsFront: {
            player.show()
            player.raise()
        }
        onStopped: player.close()
    }
}
