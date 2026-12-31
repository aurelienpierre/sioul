// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The pauses' setup, under their settings (Settings ▸ Pauses, docs/pauses.md):
// a try-out of the pause's screen, which holds nothing; the last pause
// forgotten. What this device's do-not-disturb can do, with the system's
// pages it needs, is What reaches you ▸ Do not disturb's and This phone's
// (DndSetup.qml); shown here only when `deviceShown`.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: setup

    required property var sioul
    required property var theme
    // {on, line, consent, offers: [{key, label}], gnome, forgettable}, read when shown.
    property var report: ({ on: false, line: "", consent: "", offers: [], gnome: false, forgettable: false })

    // The pause's screen as it will be, nothing held.
    signal tried

    // What this device's do-not-disturb can do, said here too.
    property bool deviceShown: true

    // GNOME's yes asked and not written yet: laid over every reading meanwhile, so that the box
    // never flicks back while the settings' writer writes it (review 10 R10-3); null for none.
    property var gnomeAsked: null

    // `written`: "pause.gnome" told written (its problem, or "" written): the press shown is let
    // go when refused or when the files hold it, from this one reading (review 12 R12-10: it was
    // read twice per write, the configuration read and decrypted each time).
    function reload(written) {
        const read = JSON.parse(setup.sioul.pauseSetup() || "null") || setup.report
        if (written !== undefined && setup.gnomeAsked !== null && (written !== "" || read.gnome === setup.gnomeAsked))
            setup.gnomeAsked = null
        setup.report = setup.gnomeAsked === null ? read : Object.assign({}, read, { gnome: setup.gnomeAsked })
    }

    Connections {
        target: setup.sioul
        ignoreUnknownSignals: true

        // Refused, or written as last asked: the files' word read again. A first press written
        // while a second waits keeps the second shown (review 11 R11-10).
        function onSettingWritten(key, problem) {
            if (key !== "pause.gnome" || setup.gnomeAsked === null)
                return
            setup.reload(problem)
        }
    }

    spacing: 6
    Component.onCompleted: setup.reload()
    onVisibleChanged: if (visible) setup.reload()

    Label {
        visible: setup.deviceShown
        Layout.fillWidth: true
        Layout.topMargin: 18
        text: setup.sioul.text("pause-setup-dnd")
        font.pixelSize: 17
        font.weight: Font.DemiBold
        elide: Text.ElideRight
        color: setup.theme.accent
    }
    Label {
        visible: setup.deviceShown && setup.report.line !== ""
        Layout.fillWidth: true
        text: setup.report.line
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    // The system's own pages it needs: each a button.
    Flow {
        visible: setup.deviceShown
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: setup.report.offers.filter(o => o.key !== "desktop")

            delegate: Button {
                id: offer

                required property var modelData

                width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                text: setup.theme.plain(offer.modelData.label)
                onClicked: {
                    setup.sioul.openDnd(offer.modelData.key)
                    setup.reload()
                }
            }
        }
    }
    // GNOME: Sioul switches its Do Not Disturb only with this yes, and back after.
    WrapCheckBox {
        visible: setup.deviceShown && setup.report.offers.some(o => o.key === "desktop")
        Layout.fillWidth: true
        text: setup.report.consent
        checked: setup.report.gnome
        onToggled: {
            setup.gnomeAsked = checked
            setup.report = Object.assign({}, setup.report, { gnome: checked })
            if (setup.sioul.setSetting("pause.gnome", JSON.stringify(checked)) !== "") {
                setup.gnomeAsked = null
                setup.reload()
            }
        }
    }

    // The screen, tried on a calm day.
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        Layout.topMargin: 12
        text: setup.sioul.text("pause-setup-try")
        onClicked: setup.tried()
    }
    Label {
        Layout.fillWidth: true
        text: setup.sioul.text("pause-setup-try-help")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }

    // What Sioul keeps of the last pause, and forgets.
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: setup.report.forgettable
        Layout.topMargin: 12
        flat: true
        text: setup.sioul.text("pause-setup-forget")
        onClicked: {
            setup.sioul.forgetPause()
            setup.reload()
        }
    }
    Label {
        visible: setup.report.forgettable
        Layout.fillWidth: true
        Layout.bottomMargin: 24
        text: setup.sioul.text("pause-setup-forget-help")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
}
