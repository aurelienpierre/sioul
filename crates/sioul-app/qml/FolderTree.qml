// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The folder tree at the left of a page (docs/qt-quick.md, "The folder
// tree"): the Bookmarks page's folders, the Letters page's states and
// folders. Its lines come from FolderNodes.qml, as the Notes page's do: one
// line a folder, indented by its depth, with how many things it holds, its
// own folders' included (`counted`); `all` names a first line for
// everything, `tops` lines of their own (Letters' states) with their
// folders under them. A line chosen narrows the page's list (`selected`,
// `chosen`).
//
// The line chosen is kept on this device between sessions (`keptAs`, a name
// for `sioul.viewText`); one that no longer exists (renamed or removed, here,
// on another device or in a file manager) clears itself to `fallback` once
// the page's data is read (`ready`), and is forgotten. On a phone (`folds`),
// the tree folds behind one button that says where you are, unfolded by it
// and folded again once a line is chosen, as a page's filters fold behind
// "Filters" (PageHead.qml). What a page puts inside (its "New folder…")
// comes under the lines, folded with them.
//
//     FolderTree {
//         sioul: page.sioul
//         theme: page.theme
//         title: page.sioul.text("bookmarks-folders")
//         all: page.sioul.text("bookmarks-all")
//         folders: page.shown.folders
//         items: page.shown.bookmarks
//         keptAs: "bookmarks-folder"
//         onChosen: path => …
//
//         Button { text: …; onClicked: … }
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: tree

    // Sioul's backend (backend.rs): where the line chosen is kept.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The heading above the lines ("" for none), already in your words.
    property string title: ""
    // A first line for everything, its path "" ("" for none), and its icon.
    property string all: ""
    property string allIcon: "folder"
    // Lines of their own, in this order, each {path, label, icon}, with the folders under their path.
    property var tops: []
    // Every folder, as "a/b".
    property var folders: []
    // What the folders hold, counted on their lines, and the folder each is in.
    property var items: []
    property var folderOf: item => item.folder || ""
    // The count on each line (none for an empty folder).
    property bool counted: true
    // The line chosen when none is kept, or the kept one is gone.
    property string fallback: ""
    // The line chosen, by its path.
    property string selected: tree.fallback
    // The name it is kept under on this device ("" for not kept).
    property string keptAs: ""
    // The page's data read: until then, a kept line is not judged gone.
    property bool ready: true
    // On a phone: folded behind one button.
    property bool folds: false
    property bool unfolded: false
    // The kept line read (`Component.onCompleted`): judged only after.
    property bool started: false
    // Its lines (FolderNodes.qml), every folder unfolded.
    readonly property var rows: nodes.rows({ all: tree.all, allIcon: tree.allIcon, tops: tree.tops, folders: tree.folders, items: tree.items, folderOf: tree.folderOf })
    // Where you are, from the top down ("Sent › Town hall"): the phone's button says it.
    readonly property string where: {
        const parts = tree.selected === "" ? [""] : tree.selected.split("/").map((_, i, names) => names.slice(0, i + 1).join("/"))
        return parts.map(path => (tree.rows.find(r => r.path === path) || { title: path.split("/").pop() }).title).join(" › ")
    }
    // What a page puts inside: under the lines.
    default property alias below: belowSlot.data

    // A line chosen, by a click or by `choose`.
    signal chosen(string path)

    function exists(path) {
        return tree.rows.some(r => r.path === path)
    }

    // A line chosen: kept, the tree folded again on a phone, the page told.
    function choose(path) {
        tree.selected = path
        tree.keep()
        if (tree.folds)
            tree.unfolded = false
        tree.chosen(path)
    }

    // The line chosen, kept on this device; the fallback is kept as none.
    function keep() {
        if (tree.keptAs !== "" && typeof tree.sioul.setViewText === "function")
            tree.sioul.setViewText(tree.keptAs, tree.selected === tree.fallback ? "" : tree.selected)
    }

    // A line chosen that is gone: back to the fallback, and forgotten.
    function check() {
        if (!tree.started || !tree.ready || tree.selected === tree.fallback || tree.exists(tree.selected))
            return
        tree.choose(tree.fallback)
    }

    // Once every binding of the change is made (the page's data and `ready` come together).
    onRowsChanged: Qt.callLater(tree.check)
    onReadyChanged: Qt.callLater(tree.check)
    Component.onCompleted: {
        if (tree.keptAs !== "" && typeof tree.sioul.viewText === "function") {
            const kept = tree.sioul.viewText(tree.keptAs)
            if (kept !== "")
                tree.selected = kept
        }
        tree.started = true
        Qt.callLater(tree.check)
    }

    spacing: 4

    FolderNodes {
        id: nodes
    }

    Label {
        visible: tree.title !== "" && !tree.folds
        Layout.fillWidth: true
        text: tree.title
        textFormat: Text.PlainText
        elide: Text.ElideRight
        font.weight: Font.DemiBold
        color: tree.theme.muted
    }
    // On a phone: where you are, the tree folded behind it.
    Button {
        id: fold

        objectName: "folderTreeFold"
        visible: tree.folds
        Layout.fillWidth: true
        checkable: true
        checked: tree.unfolded
        text: tree.theme.plain(tree.where)
        icon.name: "folder-open"
        onClicked: {
            tree.unfolded = !tree.unfolded
            // A click flips its own tick: it stays the fold's.
            fold.checked = Qt.binding(() => tree.unfolded)
        }
    }
    Flickable {
        id: flick

        objectName: "folderTreeLines"
        visible: !tree.folds || tree.unfolded
        Layout.fillWidth: true
        Layout.fillHeight: !tree.folds
        Layout.preferredHeight: tree.folds ? lines.implicitHeight : -1
        contentWidth: width
        contentHeight: lines.implicitHeight
        interactive: !tree.folds && contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ScrollBar.vertical: TreeScrollBar {
            theme: tree.theme
            policy: flick.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
        }

        Column {
            id: lines

            width: flick.width
            spacing: 2

            Repeater {
                model: tree.rows

                delegate: ItemDelegate {
                    id: line

                    required property var modelData
                    readonly property bool counts: tree.counted && line.modelData.count > 0

                    objectName: "folderNode:" + line.modelData.path
                    width: lines.width
                    leftPadding: 8 + 16 * line.modelData.depth
                    rightPadding: 8
                    highlighted: tree.selected === line.modelData.path
                    text: tree.theme.plain(line.modelData.title)
                    // Its name, then how many it holds, for a screen reader.
                    Accessible.name: line.counts ? tree.theme.plain(line.modelData.title) + ", " + line.modelData.count : tree.theme.plain(line.modelData.title)
                    onClicked: tree.choose(line.modelData.path)

                    background: Rectangle {
                        color: line.highlighted ? tree.theme.hover : line.hovered ? tree.theme.surface : "transparent"
                        radius: tree.theme.radius
                        border.color: line.visualFocus ? tree.theme.focus : "transparent"
                    }
                    contentItem: RowLayout {
                        spacing: 6

                        Icon {
                            iconName: line.modelData.icon !== "" ? line.modelData.icon : "inode-directory"
                            size: 16
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.weight: line.modelData.top ? Font.DemiBold : Font.Normal
                            color: tree.theme.text
                        }
                        // How many it holds, its folders' included: quiet, never a call to act.
                        Label {
                            objectName: "folderCount"
                            visible: line.counts
                            text: String(line.modelData.count)
                            textFormat: Text.PlainText
                            font.pixelSize: 12
                            color: tree.theme.muted
                        }
                    }
                }
            }
        }
    }
    ColumnLayout {
        id: belowSlot

        visible: (!tree.folds || tree.unfolded) && belowSlot.children.length > 0
        Layout.fillWidth: true
        spacing: 4
    }
}
