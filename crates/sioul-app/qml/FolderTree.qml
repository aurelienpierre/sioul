// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one folder tree at the left of a page (docs/qt-quick.md, "The folder
// tree"; the views' redesign of 16 December 2026, questions 17 to 30): the
// same lines, menu, words and keys wherever a page keeps folders. Its lines
// come from FolderNodes.qml: a virtual first line for everything (`all`),
// above a filet; the sources (`tops`: Letters' states) in their order, in
// bold, with their folders under them; the folders by name, each indented
// by its depth. No heading, no toolbar, no number: the tree is lines.
//
// - Folding: a chevron on each line that holds folders; the sources are
//   open at first and the folders shut; what is open is kept on this device
//   (`sioul.viewText("tree-open.<keptAs>")`, never shared); the way to the
//   line chosen is always open.
// - The line chosen has the rail's selected look (a tint, a 3-point bar in
//   the accent, the name in bold); it narrows the page's list (`selected`,
//   `chosen`), is kept on this device (`keptAs`) and, once gone, clears to
//   `fallback` after the page's data is read (`ready`).
// - A line's menu (a right click, a long press, the Menu key or Shift+F10,
//   ⋮ on the line under the pointer and on the line chosen): « Nouveau
//   dossier dedans… », and on a folder of the person's own (`own`)
//   « Renommer… », « Déplacer vers… », « Supprimer… ». The virtual line has
//   none. The page does each act (`asked(act, path)`; TreeDialog.qml).
// - The last line, « Nouveau dossier… », makes a folder at `newPlace` (the
//   first level, or the source where you are) wherever `makes`.
// - Keys, none of them a letter: ↑ ↓ Home End move, → opens or goes in,
//   ← folds or goes up, Enter chooses (the last line: a new folder), F2
//   renames, Delete asks to delete, Menu or Shift+F10 opens the line's menu.
// - On a phone (`folds`), the tree folds behind one button that says where
//   you are, folded again once a line is chosen. What a page puts inside
//   comes under the lines, folded with them.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: tree

    // Sioul's backend (backend.rs): its words, where the line chosen and what is open are kept.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Kept for pages written before the one tree: no heading is drawn.
    property string title: ""
    // The virtual first line for everything, its path "" ("" for none), and its icon.
    property string all: ""
    property string allIcon: "folder"
    // Sources, in this order, each {path, label, icon}, with the folders under their path.
    property var tops: []
    // Every folder, as "a/b".
    property var folders: []
    // What the folders hold (said to a screen reader), and the folder each is in.
    property var items: []
    property var folderOf: item => item.folder || ""
    // A number on each line: none since the one tree (question 21).
    property bool counted: false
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
    // Whether folders are made here (the last line, « Nouveau dossier dedans… »).
    property bool makes: false
    // Where the last line makes a folder: "" for the first level, else a source's path.
    property string newPlace: ""
    // Whether a line is a folder of the person's own, renamed, moved and deleted from its menu.
    property var own: path => path !== "" && !tree.tops.some(t => t.path === path)
    // The kept line read (`Component.onCompleted`): judged only after.
    property bool started: false
    // The folders opened, by path, and the sources shut (they are open at first), as kept.
    property var opened: ({})
    property var shut: ({})
    // The line the keys are on (a path; "\n" for the last line).
    property string current: tree.selected
    // Its lines (FolderNodes.qml), the way to the line chosen open.
    readonly property var rows: nodes.rows({ all: tree.all, allIcon: tree.allIcon, tops: tree.tops, folders: tree.folders, items: tree.items, folderOf: tree.folderOf, open: tree.openWith(tree.selected) })
    // Every place a folder can go, as TreeDialog.qml offers them: the sources and the folders, all unfolded.
    readonly property var places: nodes.rows({ tops: tree.tops, folders: tree.folders }).map(r => ({ path: r.path, title: r.title, depth: r.depth }))
    // Where you are, from the top down ("Sent › Town hall"): the phone's button says it.
    readonly property string where: {
        const every = nodes.rows({ all: tree.all, tops: tree.tops, folders: tree.folders })
        const parts = tree.selected === "" ? [""] : tree.selected.split("/").map((_, i, names) => names.slice(0, i + 1).join("/"))
        return parts.map(path => (every.find(r => r.path === path) || { title: path.split("/").pop() }).title).join(" › ")
    }
    // What a page puts inside: under the lines.
    default property alias below: belowSlot.data

    // A line chosen, by a click, Enter or `choose`.
    signal chosen(string path)
    // An act of a line's menu, or of the last line: "make" (inside `path`), "rename", "move", "delete".
    signal asked(string act, string path)

    function exists(path) {
        return nodes.rows({ all: tree.all, tops: tree.tops, folders: tree.folders, items: tree.items, folderOf: tree.folderOf }).some(r => r.path === path)
    }

    // What is open: the sources but those shut, the folders opened, the way to `path` too.
    function openWith(path) {
        const open = Object.assign({}, tree.opened)
        for (const top of tree.tops)
            if (tree.shut[top.path] !== true)
                open[top.path] = true
        const parts = path === "" ? [] : path.split("/")
        for (let i = 1; i < parts.length; i++)
            open[parts.slice(0, i).join("/")] = true
        return open
    }

    // A line folded or unfolded, kept on this device: the folders opened, and "-" before a source shut.
    // The way to the line chosen stays open.
    function toggle(path) {
        const top = tree.tops.some(t => t.path === path)
        const open = tree.openWith("")[path] === true
        if (open && tree.selected.startsWith(path + "/"))
            return
        const flip = (set, on) => {
            const next = Object.assign({}, set)
            if (on)
                next[path] = true
            else
                delete next[path]
            return next
        }
        if (top)
            tree.shut = flip(tree.shut, open)
        else
            tree.opened = flip(tree.opened, !open)
        if (tree.keptAs !== "" && typeof tree.sioul.setViewText === "function")
            tree.sioul.setViewText("tree-open." + tree.keptAs, JSON.stringify(Object.keys(tree.opened).concat(Object.keys(tree.shut).map(p => "-" + p)).sort()))
    }

    // A line chosen: kept, the tree folded again on a phone, the page told.
    function choose(path) {
        tree.selected = path
        tree.current = path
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

    // The acts a line's menu offers, in the one order; none for the virtual line.
    function actsOf(path) {
        if (path === "\n" || (path === "" && tree.all !== ""))
            return []
        const out = tree.makes ? ["make"] : []
        return tree.own(path) ? out.concat(["rename", "move", "delete"]) : out
    }

    // A line's menu opened beside `item` (a line, or its ⋮).
    function openMenu(path, item) {
        const acts = tree.actsOf(path)
        if (acts.length === 0)
            return
        lineMenu.path = path
        lineMenu.acts = acts
        lineMenu.popup(item, 0, item.height)
    }

    function findLine(path) {
        for (let i = 0; i < lineRepeater.count; i++) {
            const line = lineRepeater.itemAt(i)
            if (line && line.modelData.path === path)
                return line
        }
        return null
    }

    // The keys: from line to line, open and fold, choose, rename, delete, the menu.
    function key(event) {
        const paths = tree.rows.map(r => r.path).concat(tree.makes ? ["\n"] : [])
        const at = Math.max(0, paths.indexOf(tree.current))
        const row = tree.rows.find(r => r.path === tree.current)
        const go = path => {
            tree.current = path
            event.accepted = true
        }
        if (event.key === Qt.Key_Down)
            go(paths[Math.min(paths.length - 1, at + 1)])
        else if (event.key === Qt.Key_Up)
            go(paths[Math.max(0, at - 1)])
        else if (event.key === Qt.Key_Home)
            go(paths[0])
        else if (event.key === Qt.Key_End)
            go(paths[paths.length - 1])
        else if (event.key === Qt.Key_Right && row && row.children) {
            if (!row.open)
                tree.toggle(row.path)
            else
                tree.current = paths[at + 1]
            event.accepted = true
        } else if (event.key === Qt.Key_Left && row) {
            if (row.open && row.children && row.path !== "" && !tree.selected.startsWith(row.path + "/"))
                tree.toggle(row.path)
            else if (row.path.indexOf("/") > 0)
                tree.current = row.path.slice(0, row.path.lastIndexOf("/"))
            event.accepted = true
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (tree.current === "\n")
                tree.asked("make", tree.newPlace)
            else
                tree.choose(tree.current)
            event.accepted = true
        } else if (event.key === Qt.Key_F2 && tree.actsOf(tree.current).indexOf("rename") >= 0) {
            tree.asked("rename", tree.current)
            event.accepted = true
        } else if (event.key === Qt.Key_Delete && tree.actsOf(tree.current).indexOf("delete") >= 0) {
            tree.asked("delete", tree.current)
            event.accepted = true
        } else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
            const line = tree.findLine(tree.current)
            if (line)
                tree.openMenu(tree.current, line)
            event.accepted = true
        }
    }

    // Once every binding of the change is made (the page's data and `ready` come together).
    onRowsChanged: Qt.callLater(tree.check)
    onReadyChanged: Qt.callLater(tree.check)
    Component.onCompleted: {
        if (tree.keptAs !== "" && typeof tree.sioul.viewText === "function") {
            const kept = tree.sioul.viewText(tree.keptAs)
            if (kept !== "")
                tree.selected = kept
            const keptOpen = tree.sioul.viewText("tree-open." + tree.keptAs)
            if (keptOpen !== "") {
                try {
                    const open = {}
                    const shut = {}
                    for (const path of JSON.parse(keptOpen).map(String)) {
                        if (path.startsWith("-"))
                            shut[path.slice(1)] = true
                        else
                            open[path] = true
                    }
                    tree.opened = open
                    tree.shut = shut
                } catch (e) {
                    // A kept list that does not read: the sources open and the folders shut, as at first.
                }
            }
        }
        tree.current = tree.selected
        tree.started = true
        Qt.callLater(tree.check)
    }

    spacing: 4

    FolderNodes {
        id: nodes
    }

    // A line's menu: the same words in the same order in every tree.
    Menu {
        id: lineMenu

        property string path: ""
        property var acts: []

        objectName: "folderLineMenu"

        Repeater {
            model: lineMenu.acts

            delegate: MenuItem {
                required property string modelData

                objectName: "folderAct:" + modelData
                text: tree.sioul.text(modelData === "make" ? "tree-new-inside" : "tree-" + modelData)
                icon.name: ({ make: "folder-new", rename: "document-edit", move: "go-next", delete: "edit-delete" })[modelData]
                onTriggered: tree.asked(modelData, lineMenu.path)
            }
        }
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
        // The tree is one stop of Tab; the keys move inside it.
        activeFocusOnTab: true
        Keys.onPressed: event => tree.key(event)
        ScrollBar.vertical: TreeScrollBar {
            theme: tree.theme
            policy: flick.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
        }

        // A right click on the room under the lines: a new folder, for whoever tries it.
        TapHandler {
            acceptedButtons: Qt.RightButton
            enabled: tree.makes
            onTapped: tree.asked("make", tree.newPlace)
        }

        Column {
            id: lines

            width: flick.width
            spacing: 0

            Repeater {
                id: lineRepeater

                model: tree.rows

                delegate: ItemDelegate {
                    id: line

                    required property var modelData
                    required property int index
                    readonly property bool counts: tree.counted && line.modelData.count > 0
                    readonly property bool chosenLine: tree.selected === line.modelData.path
                    readonly property bool virtual: line.modelData.path === "" && tree.all !== ""
                    // The filet under the virtual line, when folders follow.
                    readonly property bool filet: line.virtual && line.index + 1 < tree.rows.length

                    objectName: "folderNode:" + line.modelData.path
                    width: lines.width
                    height: 36 + (line.filet ? 9 : 0)
                    bottomInset: line.filet ? 9 : 0
                    bottomPadding: line.filet ? 9 : 0
                    leftPadding: 8 + 16 * line.modelData.depth
                    rightPadding: 4
                    highlighted: line.chosenLine
                    text: tree.theme.plain(line.modelData.title)
                    // Its name, and how many it holds, for a screen reader.
                    Accessible.name: line.modelData.count > 0 ? tree.theme.plain(line.modelData.title) + ", " + line.modelData.count : tree.theme.plain(line.modelData.title)
                    onClicked: tree.choose(line.modelData.path)
                    onPressAndHold: tree.openMenu(line.modelData.path, line)

                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        onTapped: tree.openMenu(line.modelData.path, line)
                    }

                    background: Item {
                        Rectangle {
                            anchors.fill: parent
                            radius: tree.theme.radius
                            color: line.chosenLine ? Qt.rgba(tree.theme.accent.r, tree.theme.accent.g, tree.theme.accent.b, tree.theme.dark ? 0.24 : 0.16) : line.hovered ? tree.theme.hover : "transparent"
                            border.width: line.visualFocus || (flick.activeFocus && tree.current === line.modelData.path) ? 2 : 0
                            border.color: tree.theme.focus

                            // The line chosen, by a shape as well as by a colour (the rail's).
                            Rectangle {
                                objectName: "folderChosenBar"
                                visible: line.chosenLine
                                x: 3
                                width: 3
                                height: 16
                                radius: 1.5
                                anchors.verticalCenter: parent.verticalCenter
                                color: tree.theme.accent
                            }
                        }
                        // The filet between the virtual line and the folders.
                        Rectangle {
                            objectName: "folderFilet"
                            visible: line.filet
                            y: line.height - 5
                            width: parent.width
                            height: 1
                            color: tree.theme.edge
                        }
                    }
                    contentItem: RowLayout {
                        spacing: 6

                        // The folding mark, a chevron, where the line holds folders; its room kept elsewhere.
                        Item {
                            Layout.preferredWidth: 16
                            Layout.preferredHeight: 16

                            Icon {
                                objectName: "folderChevron"
                                visible: line.modelData.children && !line.virtual
                                anchors.centerIn: parent
                                iconName: line.modelData.open ? "go-down" : "go-next"
                                size: 16
                            }
                            TapHandler {
                                enabled: line.modelData.children && !line.virtual
                                onTapped: tree.toggle(line.modelData.path)
                            }
                        }
                        Icon {
                            iconName: line.modelData.icon !== "" ? line.modelData.icon : "inode-directory"
                            size: 16
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.weight: line.chosenLine || line.modelData.top ? Font.DemiBold : Font.Normal
                            color: tree.theme.text
                        }
                        // How many it holds: only where a page still asks for it.
                        Label {
                            objectName: "folderCount"
                            visible: line.counts
                            text: String(line.modelData.count)
                            textFormat: Text.PlainText
                            font.pixelSize: 12
                            color: tree.theme.muted
                        }
                        // ⋮ on the line under the pointer and on the line chosen: the menu, never a long press only.
                        ToolButton {
                            id: more

                            objectName: "folderLineMore"
                            visible: (line.hovered || line.chosenLine) && tree.actsOf(line.modelData.path).length > 0
                            Layout.preferredWidth: 28
                            Layout.preferredHeight: 28
                            icon.name: "overflow-menu"
                            icon.width: 16
                            icon.height: 16
                            Accessible.name: tree.sioul.text("tree-line-menu")
                            onClicked: tree.openMenu(line.modelData.path, more)
                        }
                    }
                }
            }
            // The last line: a new folder at the first level, or at the top of the source where you are.
            ItemDelegate {
                id: lastLine

                objectName: "folderNewLine"
                visible: tree.makes
                width: lines.width
                height: 36
                leftPadding: 8 + 22
                text: tree.sioul.text("folder-new")
                onClicked: tree.asked("make", tree.newPlace)

                background: Rectangle {
                    radius: tree.theme.radius
                    color: lastLine.hovered ? tree.theme.hover : "transparent"
                    border.width: flick.activeFocus && tree.current === "\n" ? 2 : 0
                    border.color: tree.theme.focus
                }
                contentItem: RowLayout {
                    spacing: 6

                    Icon {
                        iconName: "folder-new"
                        size: 16
                    }
                    Label {
                        Layout.fillWidth: true
                        text: lastLine.text
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: tree.theme.muted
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
