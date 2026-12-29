// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one dialog of every folder tree (docs/qt-quick.md, "The folder tree"):
// « Nouveau dossier… » and « Renommer… » ask a name; a new folder and
// « Déplacer vers… » ask where, « Dans », among the tree's places (`places`,
// each {path, title, depth}), « Premier niveau » first where the tree has
// one (`top`). No path is typed with « / ». The page does the act
// (`acted(mode, path, name, into)`) and says what went wrong in `problem`,
// or closes it.
//
//     TreeDialog {
//         id: folderAsk
//         sioul: page.sioul
//         theme: page.theme
//         places: folderTree.places
//         onActed: (mode, path, name, into) => …
//     }
//     folderAsk.ask("make", "", parent)

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // Sioul's backend (backend.rs): its words.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Where a folder may go: each {path, title, depth}, in the tree's order.
    property var places: []
    // Whether the first level is a place (Notes, Bookmarks); "" is its path.
    property bool top: true
    // The name of a folder by its path, filled in for a rename.
    property var nameOf: path => path.split("/").pop()
    // "make", "rename" or "move".
    property string mode: "make"
    // The folder renamed or moved.
    property string path: ""
    // The place chosen in « Dans ».
    property string into: ""
    // What went wrong, said by the page; "" for nothing.
    property string problem: ""
    // The places offered: the first level first, then the tree's, never the folder moved nor its own.
    readonly property var offered: {
        const out = dialog.top ? [{ path: "", title: dialog.sioul.text("tree-top"), depth: 0 }] : []
        for (const p of dialog.places)
            if (dialog.mode !== "move" || (p.path !== dialog.path && !p.path.startsWith(dialog.path + "/")))
                out.push(p)
        return out
    }

    // The act asked, done by the page.
    signal acted(string mode, string path, string name, string into)

    // Opened for `mode` on `path`, the place `into` chosen first.
    function ask(mode, path, into) {
        dialog.mode = mode
        dialog.path = path
        dialog.into = into === undefined ? "" : into
        dialog.problem = ""
        nameField.text = mode === "rename" ? dialog.nameOf(path) : ""
        dialog.open()
        if (mode !== "move")
            nameField.forceActiveFocus()
    }

    function accept() {
        if (dialog.mode !== "move" && nameField.text.trim() === "")
            return
        dialog.acted(dialog.mode, dialog.path, nameField.text.trim(), dialog.into)
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    title: dialog.sioul.text(dialog.mode === "rename" ? "tree-rename" : dialog.mode === "move" ? "tree-move" : "folder-new")
    width: Math.min(420, (parent ? dialog.roomWidth : 420) - 2 * dialog.theme.gap)

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 8

            TextField {
                id: nameField

                objectName: "folderDialogName"
                visible: dialog.mode !== "move"
                Layout.fillWidth: true
                placeholderText: dialog.sioul.text("tree-name")
                Keys.onReturnPressed: dialog.accept()
                Keys.onEnterPressed: dialog.accept()
            }
            Label {
                visible: dialog.mode !== "rename"
                text: dialog.sioul.text("tree-in")
                textFormat: Text.PlainText
                font.weight: Font.DemiBold
            }
            ComboBox {
                id: placeField

                objectName: "folderDialogInto"
                visible: dialog.mode !== "rename"
                Layout.fillWidth: true
                model: dialog.offered
                textRole: "title"
                valueRole: "path"
                currentIndex: Math.max(0, dialog.offered.findIndex(p => p.path === dialog.into))
                onActivated: index => dialog.into = dialog.offered[index].path
                delegate: ItemDelegate {
                    required property var modelData
                    required property int index

                    width: placeField.width
                    leftPadding: 8 + 16 * (modelData.depth || 0)
                    text: dialog.theme.plain(modelData.title)
                    highlighted: placeField.highlightedIndex === index
                }
            }
            Label {
                visible: dialog.problem !== ""
                Layout.fillWidth: true
                text: dialog.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.warm
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainName: "folderDialogDo"
        mainEnabled: dialog.mode === "move" || nameField.text.trim() !== ""
        mainText: dialog.sioul.text(dialog.mode === "rename" ? "tree-rename" : dialog.mode === "move" ? "tree-move" : "folder-new-make").replace("…", "")
        onAccepted: dialog.accept()
        onRejected: dialog.close()
    }
}
