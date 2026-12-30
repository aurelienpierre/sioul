// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one folder tree at the left of a page (docs/qt-quick.md, "The folder
// tree"; the views' redesign of 16 December 2026, questions 17 to 30): the
// same lines, menu, words and keys wherever a page keeps folders. Its lines
// come from FolderNodes.qml: the virtual lines, a first one for everything
// (`all`) and the page's other views (`virtuals`), above a filet; the sources (`tops`: Letters' states) in their order, in
// bold, with their folders under them; the folders by name, each indented
// by its depth. A page says more of a line with `look` (Mail: a source's
// colour, what is unread, a folder kept on its server only). No heading, no toolbar, no number: the tree is lines.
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
// - Drag and drop (design "Folder trees", "Drag and drop"): a folder of the
//   person's own, dragged onto another line, goes inside it (`moved(path,
//   into)`; onto a source, to its first level), never into itself nor into
//   a folder it holds, nor onto the virtual line, and only where `movesTo`
//   allows (Letters: inside its state). The things of the page dropped on a
//   line (their drag's keys in `takes`) go into it (`took(into, source)`).
//   The line under the drag has the accent's frame; a folded line under a
//   drag that stays opens. Nothing is dragged from one tree to another
//   (each tree's own key), nor on a phone. Every drop has its menu line.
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
    // The other virtual lines under it, each {path, label, icon, takes}: views, not folders, without a
    // menu; a path that starts with "/", which no folder's does; `takes`: the page's things drop there.
    property var virtuals: []
    // Sources, in this order, each {path, label, icon}, with the folders under their path.
    property var tops: []
    // Every folder, as "a/b".
    property var folders: []
    // The folders in the order given, not by name (Mail's: by purpose).
    property bool ordered: false
    // What the page says of a line by its path, or null: {title, icon, quiet (its name muted), cloud (kept
    // on a server only), dot (something unread), dotFolded (said only while folded), colour (a dot before
    // the name, for an icon), fold (a press on its name folds it: it has no list of its own)}.
    property var look: path => null
    // The page's own lines of a menu, under the tree's: [{id, text, icon}], told as `asked(id, path)`.
    property var extras: path => []
    // Whether a folder can be made inside this line, and whether it takes the page's things.
    property var makesIn: path => true
    property var takesOn: path => true
    // Whether a source is open before it was ever folded or unfolded.
    property var opensFirst: path => true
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
    // Off, only what is open is kept under that name: the page says the line chosen (`show`; Mail).
    property bool keepsLine: true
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
    readonly property var rows: nodes.rows({ all: tree.all, allIcon: tree.allIcon, tops: tree.tops, virtuals: tree.virtuals, folders: tree.folders, ordered: tree.ordered, look: tree.look, items: tree.items, folderOf: tree.folderOf, open: tree.openWith(tree.selected) })
    // Every place a folder can go, as TreeDialog.qml offers them: the sources and the folders, all unfolded.
    readonly property var places: nodes.rows({ tops: tree.tops, folders: tree.folders, ordered: tree.ordered, look: tree.look }).filter(r => tree.makesIn(r.path)).map(r => ({ path: r.path, title: r.title, depth: r.depth }))
    // Where you are, from the top down ("Sent › Town hall"): the phone's button says it.
    readonly property string where: {
        const every = nodes.rows({ all: tree.all, virtuals: tree.virtuals, tops: tree.tops, folders: tree.folders, look: tree.look })
        const parts = tree.selected === "" || tree.selected.startsWith("/") ? [tree.selected] : tree.selected.split("/").map((_, i, names) => names.slice(0, i + 1).join("/"))
        return parts.map(path => (every.find(r => r.path === path) || { title: path.split("/").pop() }).title).join(" › ")
    }
    // The line chosen, as drawn: its name, its icon, its source's colour (TreeDrop.qml says them).
    readonly property var chosenRow: tree.rows.find(r => r.path === tree.selected) || { path: tree.selected, title: tree.selected.split("/").pop(), icon: "", look: {} }
    // The height of its lines, for a popup that holds the tree.
    readonly property alias linesHeight: lines.implicitHeight
    // The lines and what the page lays under them (`below`): the room a sheet asks for (TreeDrop.qml).
    readonly property real wholeHeight: lines.implicitHeight + (belowSlot.visible ? belowSlot.implicitHeight + tree.spacing : 0)
    // Where a folder may be dropped, beyond the tree's own rule (not itself, not inside itself, not
    // where it is, not the virtual line): Letters keeps a folder in its state.
    property var movesTo: (path, into) => true
    // The keys of the page's own things a line takes when dropped on it ([] for none).
    property var takes: []
    // A folder's drag, kept apart from every other tree's.
    readonly property string dragKey: "sioul-folder-tree:" + (tree.keptAs !== "" ? tree.keptAs : tree.objectName)
    // What a page puts inside: under the lines.
    default property alias below: belowSlot.data

    // A line chosen, by a click, Enter or `choose`.
    signal chosen(string path)
    // An act of a line's menu, or of the last line: "make" (inside `path`), "rename", "move", "delete".
    signal asked(string act, string path)
    // A folder dropped on a line: `into` is a folder, a source, or "" (the first level).
    signal moved(string path, string into)
    // A thing of the page dropped on a line (`takes`): its drag's source.
    signal took(string into, var source)

    // Whether the folder `path` may go into the line `into` (a drop, as « Déplacer vers… » offers it).
    function canMove(path, into) {
        if (!tree.own(path) || path === into || into.startsWith(path + "/") || (into === "" && tree.all !== "") || into.startsWith("/") || !tree.makesIn(into))
            return false
        const parent = path.indexOf("/") > 0 ? path.slice(0, path.lastIndexOf("/")) : ""
        return parent !== into && tree.movesTo(path, into) === true
    }

    function exists(path) {
        return nodes.rows({ all: tree.all, virtuals: tree.virtuals, tops: tree.tops, folders: tree.folders, items: tree.items, folderOf: tree.folderOf }).some(r => r.path === path)
    }

    // The name of a line, as drawn.
    function nameOf(path) {
        return (tree.look(path) || {}).title || path.split("/").pop()
    }

    // What is open: the sources but those shut, the folders opened, the way to `path` too.
    function openWith(path) {
        const open = Object.assign({}, tree.opened)
        for (const top of tree.tops)
            if (tree.shut[top.path] !== true && tree.opensFirst(top.path))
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
        if (top) {
            tree.shut = flip(tree.shut, open)
            tree.opened = flip(tree.opened, !open && !tree.opensFirst(path))
        } else
            tree.opened = flip(tree.opened, !open)
        if (tree.keptAs !== "" && typeof tree.sioul.setViewText === "function")
            tree.sioul.setViewText("tree-open." + tree.keptAs, JSON.stringify(Object.keys(tree.opened).concat(Object.keys(tree.shut).map(p => "-" + p)).sort()))
    }

    // A line chosen: kept, the tree folded again on a phone, the page told.
    function choose(path) {
        if ((tree.look(path) || {}).fold === true) {
            tree.current = path
            tree.toggle(path)
            return
        }
        tree.selected = path
        tree.current = path
        tree.keep()
        if (tree.folds)
            tree.unfolded = false
        tree.chosen(path)
    }

    // The line of what the page shows now, said by the page: nothing is told back.
    function show(path) {
        tree.selected = path
        tree.current = path
    }

    // The line chosen, kept on this device; the fallback is kept as none.
    function keep() {
        if (tree.keptAs !== "" && tree.keepsLine && typeof tree.sioul.setViewText === "function")
            tree.sioul.setViewText(tree.keptAs, tree.selected === tree.fallback ? "" : tree.selected)
    }

    // A folder renamed or moved by the page: the line chosen and what is open follow it, the
    // page's list not read again yet (the line is judged once it is: `check`).
    property string followed: ""
    function goWith(from, to) {
        const there = path => path === from || path.startsWith(from + "/") ? to + path.slice(from.length) : path
        const open = {}
        for (const path of Object.keys(tree.opened))
            open[there(path)] = true
        tree.opened = open
        tree.followed = there(tree.selected) === tree.selected ? "" : there(tree.selected)
    }

    // A line chosen that is gone: back to the fallback, and forgotten.
    function check() {
        if (!tree.started || !tree.keepsLine || !tree.ready || tree.selected === tree.fallback || tree.exists(tree.selected))
            return
        // Renamed or moved: to its new place, once read.
        if (tree.followed !== "" && tree.exists(tree.followed)) {
            tree.selected = tree.followed
            tree.current = tree.followed
            tree.followed = ""
            tree.keep()
            tree.chosen(tree.selected)
            return
        }
        tree.choose(tree.fallback)
    }

    // The acts a line's menu offers, in the one order; none for the virtual line.
    function actsOf(path) {
        if (path === "\n" || (path === "" && tree.all !== "") || path.startsWith("/"))
            return []
        const out = tree.makes && tree.makesIn(path) ? ["make"] : []
        return tree.own(path) ? out.concat(["rename", "move", "delete"]) : out
    }

    // A line's menu opened beside `item` (a line, or its ⋮).
    function openMenu(path, item) {
        const acts = tree.actsOf(path)
        const more = path === "\n" ? [] : tree.extras(path)
        if (acts.length + more.length === 0)
            return
        lineMenu.path = path
        lineMenu.more = more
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
            const kept = tree.keepsLine ? tree.sioul.viewText(tree.keptAs) : ""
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
    SioulMenu {
        id: lineMenu

        property string path: ""
        property var acts: []
        property var more: []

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
        // The page's own lines, under a filet.
        MenuSeparator {
            visible: lineMenu.more.length > 0 && lineMenu.acts.length > 0
            height: visible ? implicitHeight : 0
        }
        Repeater {
            model: lineMenu.more

            delegate: MenuItem {
                required property var modelData

                objectName: "folderAct:" + modelData.id
                text: tree.theme.plain(modelData.text)
                icon.name: modelData.icon || ""
                onTriggered: tree.asked(modelData.id, lineMenu.path)
            }
        }
    }

    // On a phone: where you are, the tree folded behind it.
    Loader {
        active: tree.folds
        visible: tree.folds
        Layout.fillWidth: true

        sourceComponent: Component {
            Button {
                id: fold

                objectName: "folderTreeFold"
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
        }
    }
    // The ghost at the pointer, and the drop where it is let go, once.
    function follow(at) {
        ghost.x = at.x
        ghost.y = at.y
    }
    function drop() {
        if (!ghost.Drag.active)
            return
        // Lines made anew under a still pointer (a folded line opened) learn of the drag first.
        ghost.x += 1
        ghost.x -= 1
        ghost.Drag.drop()
        ghost.Drag.active = false
    }

    // What follows the pointer while a folder is dragged: its name, the drag's source.
    Label {
        id: ghost

        property string path: ""

        objectName: "folderDragGhost"
        parent: tree
        visible: ghost.Drag.active
        z: 10
        padding: 4
        text: tree.nameOf(ghost.path)
        textFormat: Text.PlainText
        color: tree.theme.text
        background: Rectangle {
            radius: tree.theme.radius
            color: tree.theme.surface
            border.width: 1
            border.color: tree.theme.accent
        }
        Drag.keys: [tree.dragKey]
        Drag.hotSpot.x: 8
        Drag.hotSpot.y: 8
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
        Accessible.role: Accessible.Tree
        Accessible.name: tree.sioul.text("tree-folders")
        Keys.onPressed: event => tree.key(event)
        ScrollBar.vertical: TreeScrollBar {
            theme: tree.theme
            policy: flick.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
        }

        // The pointer watched over the lines without taking it: it moves a folder's drag and
        // lets it go, whatever lines are made anew meanwhile.
        Item {
            parent: flick
            anchors.fill: parent
            z: 5

            PointHandler {
                id: pointer

                acceptedButtons: Qt.LeftButton
                onPointChanged: {
                    if (ghost.Drag.active)
                        tree.follow(flick.mapToItem(tree, pointer.point.position.x, pointer.point.position.y))
                }
                onActiveChanged: {
                    if (!pointer.active)
                        tree.drop()
                }
            }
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
                    readonly property bool virtual: line.modelData.virtual === true
                    // Under the tint, the line's other marks, as the page says them.
                    readonly property var look: line.modelData.look
                    // Views and folds take no drop of a folder; a view takes the page's things only where it says so.
                    readonly property bool takesThings: line.virtual ? tree.virtuals.some(v => v.path === line.modelData.path && v.takes === true) : tree.takesOn(line.modelData.path)
                    // The filet under the last virtual line, when folders follow.
                    readonly property bool filet: line.virtual && line.index + 1 < tree.rows.length && tree.rows[line.index + 1].virtual !== true

                    objectName: "folderNode:" + line.modelData.path
                    width: lines.width
                    height: 36 + (line.filet ? 9 : 0)
                    bottomInset: line.filet ? 9 : 0
                    // No padding of the style's above: the content sits at the middle of the line's look.
                    topPadding: 0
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

                    // A folder of the person's own dragged by its line (never on a phone).
                    DragHandler {
                        id: lineDrag

                        objectName: "folderLineDrag"
                        enabled: !tree.folds && tree.own(line.modelData.path)
                        target: null
                        // It starts the drag; the pointer's watcher (`pointer`) follows it and drops it,
                        // since a folded line opening under the drag makes the lines anew.
                        onActiveChanged: {
                            if (lineDrag.active) {
                                ghost.path = line.modelData.path
                                tree.follow(line.mapToItem(tree, lineDrag.centroid.position.x, lineDrag.centroid.position.y))
                                ghost.Drag.active = true
                            } else {
                                tree.drop()
                            }
                        }
                    }

                    // A folder or a thing of the page dropped here goes inside; a view takes the page's things only
                    // where it says so. A thing over a fold that takes none opens it.
                    DropArea {
                        id: lineDrop

                        objectName: "folderDrop"
                        anchors.fill: parent
                        enabled: !line.virtual || line.takesThings
                        keys: [tree.dragKey].concat(tree.takes)
                        onEntered: drag => {
                            const folder = drag.keys.indexOf(tree.dragKey) >= 0
                            drag.accepted = folder ? tree.canMove(drag.source.path, line.modelData.path) : line.takesThings
                            if (!folder && !line.takesThings && line.modelData.children && !line.modelData.open)
                                Qt.callLater(tree.toggle, line.modelData.path)
                        }
                        onDropped: drop => {
                            if (drop.keys.indexOf(tree.dragKey) >= 0) {
                                if (tree.canMove(drop.source.path, line.modelData.path))
                                    tree.moved(drop.source.path, line.modelData.path)
                            } else {
                                tree.took(line.modelData.path, drop.source)
                            }
                            drop.accept()
                        }
                    }
                    // A folded line under a drag that stays opens.
                    Timer {
                        objectName: "folderDropOpen"
                        interval: 700
                        running: lineDrop.containsDrag && line.modelData.children && !line.modelData.open
                        onTriggered: tree.toggle(line.modelData.path)
                    }

                    background: Item {
                        Rectangle {
                            anchors.fill: parent
                            radius: tree.theme.radius
                            color: line.chosenLine ? Qt.rgba(tree.theme.accent.r, tree.theme.accent.g, tree.theme.accent.b, tree.theme.dark ? 0.24 : 0.16) : line.hovered ? tree.theme.hover : "transparent"
                            // The line under a drag: the accent's frame of 2 points (Mail's).
                            border.width: lineDrop.containsDrag || line.visualFocus || (flick.activeFocus && tree.current === line.modelData.path) ? 2 : 0
                            border.color: lineDrop.containsDrag ? tree.theme.accent : tree.theme.focus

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
                        // A source's colour (Mail: the one its messages carry on their edge).
                        Rectangle {
                            objectName: "folderColour"
                            visible: line.look.colour !== undefined
                            Layout.preferredWidth: 10
                            Layout.preferredHeight: 10
                            Layout.leftMargin: 3
                            Layout.rightMargin: 3
                            radius: 5
                            color: line.look.colour !== undefined ? line.look.colour : "transparent"
                        }
                        Icon {
                            visible: line.look.colour === undefined && line.look.fold !== true
                            iconName: line.modelData.icon !== "" ? line.modelData.icon : "inode-directory"
                            size: 16
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.weight: line.chosenLine || (line.modelData.top && !line.virtual) ? Font.DemiBold : Font.Normal
                            color: line.look.quiet === true && !line.chosenLine ? tree.theme.muted : tree.theme.text
                        }
                        // Something unread, said without a number: folded, a source says it for what it holds.
                        Rectangle {
                            objectName: "folderDot"
                            visible: line.look.dot === true || (line.look.dotFolded === true && !line.modelData.open)
                            Layout.preferredWidth: 7
                            Layout.preferredHeight: 7
                            Layout.rightMargin: more.visible ? 0 : 8
                            radius: 3.5
                            color: tree.theme.accent
                        }
                        // Kept on its server only, its tip saying so.
                        Icon {
                            objectName: "folderCloud"
                            visible: line.look.cloud === true && !more.visible
                            Layout.rightMargin: 4
                            iconName: "folder-cloud"
                            tip: tree.sioul.text("folder-server-only")
                            size: 16
                            opacity: 0.7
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
                            visible: (line.hovered || line.chosenLine) && tree.actsOf(line.modelData.path).length + tree.extras(line.modelData.path).length > 0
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
                topPadding: 0
                bottomPadding: 0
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
        // A layout fills by itself: it takes what it holds, the lines the rest.
        Layout.fillHeight: false
        spacing: 4
    }
}
