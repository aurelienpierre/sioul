// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A folder chosen in Sioul itself, on Android: the system's picker refuses
// the phone's storage (Murena's, among others) and gives addresses, not
// paths. The phone's folders are read through "All files access"; one your
// other devices already share through says so.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: browser

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The folder shown: its path, its parent's, its folders, and whether it can be
    // read.
    property var shown: ({ path: "", parent: "", folders: [], readable: true })
    // Whether Android gives Sioul "All files access": without it, the phone's folders
    // cannot be read.
    property bool access: true

    // A folder chosen, by its path.
    signal chosen(string path)

    // Opens in `path`, else in the phone's storage.
    function begin(path) {
        browser.access = browser.sioul.filesAccess()
        browser.go(path || "")
        browser.open()
    }

    // The folder at `path` shown, its list scrolled back to the top.
    function go(path) {
        browser.shown = JSON.parse(browser.sioul.foldersIn(path))
        list.positionViewAtBeginning()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? browser.roomWidth : 460) - 2 * browser.theme.gap)
    height: Math.min(560, (parent ? browser.roomHeight : 560) - 2 * browser.theme.gap)
    title: browser.sioul.text("folder-browser-title")

    // Back from Android's switch for "All files access": the folders read again.
    Connections {
        target: Qt.application

        function onStateChanged() {
            if (browser.opened && Application.state === Qt.ApplicationActive) {
                browser.access = browser.sioul.filesAccess()
                browser.go(browser.shown.path)
            }
        }
    }

    header: DialogHead {
        sioul: browser.sioul
        theme: browser.theme
        title: browser.title
        closes: false
    }

    contentItem: ColumnLayout {
        spacing: 8

        Label {
            visible: !browser.access
            Layout.fillWidth: true
            text: browser.sioul.text("share-files-access")
            wrapMode: Text.Wrap
            color: browser.theme.text
        }
        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: !browser.access
            highlighted: true
            text: browser.sioul.text("share-files-allow")
            onClicked: browser.sioul.askFilesAccess()
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            ToolButton {
                enabled: browser.shown.parent !== ""
                icon.name: "go-up"
                icon.color: browser.theme.text
                display: AbstractButton.IconOnly
                Accessible.name: browser.sioul.text("folder-browser-up")
                onClicked: browser.go(browser.shown.parent)
            }
            // A folder's name is plain text.
            Label {
                Layout.fillWidth: true
                text: browser.shown.path
                textFormat: Text.PlainText
                elide: Text.ElideLeft
                color: browser.theme.muted
            }
        }
        ListView {
            id: list

            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: browser.shown.folders
            boundsBehavior: Flickable.StopAtBounds

            delegate: ItemDelegate {
                id: row

                required property var modelData

                width: ListView.view.width
                icon.name: "folder"
                icon.color: browser.theme.text
                text: browser.theme.plain(row.modelData.sealed ? row.modelData.name + "  ·  " + browser.sioul.text("folder-browser-shared") : row.modelData.name)
                onClicked: browser.go(row.modelData.path)
            }
        }
        Label {
            visible: list.count === 0
            Layout.fillWidth: true
            text: browser.sioul.text(browser.shown.readable ? "folder-browser-empty" : "folder-browser-unreadable")
            wrapMode: Text.Wrap
            color: browser.theme.muted
        }
    }

    footer: DialogFoot {
        sioul: browser.sioul
        theme: browser.theme
        mainText: browser.sioul.text("folder-browser-choose")
        mainEnabled: browser.shown.path !== "" && browser.shown.readable
        onAccepted: {
            browser.close()
            browser.chosen(browser.shown.path)
        }
        onRejected: browser.reject()
    }
}
