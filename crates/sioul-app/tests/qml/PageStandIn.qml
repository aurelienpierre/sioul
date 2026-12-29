// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A page stood in for (tst_pagerelease.qml): two fields to type in, a button, a popup with a
// field of its own, what it was asked (`heard`), and the hooks PageKeeper.qml calls (`keepMade`,
// `leaving`, `keptState`, `restoreState`).

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: page

    property string name: ""
    // What reached it, in order: the calls through `withPage`, "restored:<state>", "leaving".
    property var heard: []
    property bool keepMade: false
    // Its typed words its own to keep (PageKeeper.qml's `typedKept`).
    property bool typedKept: false
    // What it gives as it goes (null: it has no state of its own to give).
    property var state: null
    property alias field: field
    property alias other: other
    property alias button: button
    property alias popup: popup
    property alias popupField: popupField
    // A form made the first time it is asked (as Later.qml makes them), a popup.
    property alias later: later

    width: 300
    height: 200

    function hear(what) {
        page.heard = page.heard.concat([what])
    }

    // Whether `leaving()` wrote what waits (false: a save that failed).
    property bool written: true
    function leaving() {
        page.hear("leaving")
        return page.written
    }

    function keptState() {
        return page.state
    }

    function restoreState(state) {
        if (state !== null)
            page.hear("restored:" + JSON.stringify(state))
    }

    TextField {
        id: field

        objectName: "standInField"
        width: 200
    }

    TextField {
        id: other

        y: 50
        width: 200
    }

    Button {
        id: button

        y: 100
        text: "Fill"
    }

    Loader {
        id: later

        active: false
        sourceComponent: Component {
            Popup {
                width: 120
                height: 60
            }
        }
    }

    Popup {
        id: popup

        width: 220
        height: 80

        TextField {
            id: popupField

            width: 200
        }
    }
}
