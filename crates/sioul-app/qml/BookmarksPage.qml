// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Bookmarks (« Signets », docs/bookmarks.md), on a computer: knowledge about
// the world the person keeps, web pages and files. Calm first: the folders
// on the left (FolderTree.qml, as Letters has them: each with how many it
// holds, the one chosen kept on this device), the bookmarks of the folder
// chosen on the right, newest
// change first, each row its title, its host or file name, its categories
// and one line of its last capture. Nothing stale, no count in red. Add
// (＋): a web address or a file, two lines saying what goes here and what
// goes in Papers and Letters. A row opens its card (BookmarkCard.qml); a web
// bookmark opens in Sioul's own view with the capture bar
// (BookmarkView.qml). Everything lives in the sealed store.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    property var shown: ({ store: "wait", problem: "", folders: [], bookmarks: [], categories: [], unread: 0 })
    // The folder chosen in the tree ("" for every bookmark), the words and category filtering.
    readonly property string folder: folderTree.selected
    property string words: ""
    // The categories ticked in the head's Catégorie; none: every bookmark.
    property var categories: []
    // The order: "name" (the usual), "made", "changed"; reversed or not; kept on this device.
    property string sortBy: "name"
    property bool reversed: false
    // The bookmark whose page is open in Sioul's view; null for the list.
    property var viewing: null
    property string line: ""

    readonly property var rows: page.shown.bookmarks.filter(b => {
        if (page.folder !== "" && b.folder !== page.folder && !b.folder.startsWith(page.folder + "/"))
            return false
        if (page.categories.length > 0 && !page.categories.some(c => b.categories.includes(c)))
            return false
        const w = page.words.trim().toLowerCase()
        return w === "" || (b.title + " " + b.address + " " + b.file + " " + b.note).toLowerCase().includes(w)
    }).sort((a, b) => {
        // A date the bookmark lacks puts it last.
        const by = page.sortBy === "name" ? a.title.localeCompare(b.title) : (b[page.sortBy] || "").localeCompare(a[page.sortBy] || "")
        return page.reversed ? -by : by
    })

    function keepDisplay() {
        page.sioul.setViewDisplay("bookmarks", JSON.stringify({ categories: page.categories, sort: page.sortBy === "name" ? "" : page.sortBy, reverse: page.reversed }))
    }

    Connections {
        target: page.sioul

        function onViewDisplaysChanged() {
            const kept = JSON.parse(page.sioul.viewDisplay("bookmarks") || "{}")
            page.categories = kept.categories || []
            page.sortBy = kept.sort || "name"
            page.reversed = kept.reverse === true
        }
    }

    // The calls to Rust waiting for their answers, by ticket: each made on
    // the bookmarks' own thread, never the window's (review of the bookmarks, B1).
    property var waiting: ({})

    // A call to Rust (`bookmarksCall`); `then(answer)` once answered.
    function call(action, args, then) {
        const ticket = page.sioul.bookmarksCall(action, JSON.stringify(args))
        if (then)
            page.waiting[ticket] = then
    }

    // A bookmark's drag: its title at the pointer, let go once on the line under it.
    function followDrag(at) {
        bookmarkGhost.x = at.x
        bookmarkGhost.y = at.y
    }
    function dropBookmark() {
        if (!bookmarkGhost.Drag.active)
            return
        // Tree lines made anew under a still pointer (a folded folder opened) learn of the drag first.
        bookmarkGhost.x += 1
        bookmarkGhost.x -= 1
        bookmarkGhost.Drag.drop()
        bookmarkGhost.Drag.active = false
    }

    // What follows the pointer while a bookmark is dragged: its title; the drag's source.
    Label {
        id: bookmarkGhost

        property string bookmarkId: ""

        objectName: "bookmarkDragGhost"
        visible: bookmarkGhost.Drag.active
        z: 10
        padding: 4
        textFormat: Text.PlainText
        elide: Text.ElideRight
        width: Math.min(implicitWidth, 240)
        color: page.theme.text
        background: Rectangle {
            radius: page.theme.radius
            color: page.theme.surface
            border.width: 1
            border.color: page.theme.accent
        }
        Drag.keys: ["sioul-bookmark"]
        Drag.hotSpot.x: 8
        Drag.hotSpot.y: 8
    }

    // A bookmark put in a folder (a drop on the tree's line): its folder changed as its card
    // changes it, on the bookmarks' own thread; one change, said with its Undo there.
    function fileInto(id, folder) {
        if (id === "")
            return
        page.call("change", { id: id, asked: JSON.stringify({ folder: folder }) }, problem => {
            if (problem === "")
                page.reload()
        })
    }

    // An act of the folder tree (FolderTree.qml): a new folder, a rename or a move asked
    // in the one dialog; a delete at once when the folder is empty, asked once otherwise.
    function folderAct(act, path) {
        if (act === "make")
            folderAsk.ask("make", "", path)
        else if (act === "rename")
            folderAsk.ask("rename", path)
        else if (act === "move")
            folderAsk.ask("move", path, path.indexOf("/") > 0 ? path.slice(0, path.lastIndexOf("/")) : "")
        else {
            const inside = (page.shown.bookmarks || []).filter(b => b.folder === path || b.folder.startsWith(path + "/")).length
            if (inside === 0)
                page.removeFolder(path, false)
            else {
                folderDelete.path = path
                folderDelete.sentence = page.sioul.textWith("bookmarks-folder-delete-ask", "name", path.split("/").pop())
                folderDelete.open()
            }
        }
    }

    function removeFolder(path, withBookmarks) {
        page.call("folder", { action: "remove", path: path, to: "", with: withBookmarks }, problem => {
            page.line = problem
            if (problem === "" && (folderTree.selected === path || folderTree.selected.startsWith(path + "/")))
                folderTree.choose("")
            page.reload()
        })
    }

    // The page's data again; `then()` once it came.
    function reload(then) {
        page.call("page", {}, answer => {
            page.shown = JSON.parse(answer)
            if (then)
                then()
        })
    }

    // A bookmark's card, by its id.
    function openCard(id) {
        bookmarkCard.folders = page.shown.folders
        bookmarkCard.show(id)
    }

    // A web bookmark's page in Sioul's view; `captureNow`: one page captured once loaded.
    function openView(id, captureNow) {
        const mark = page.shown.bookmarks.find(b => b.id === id)
        if (!mark || mark.address === "")
            return
        page.viewing = mark
        viewLoader.active = true
        viewLoader.item.show(mark, captureNow)
    }

    // A pinned site's page, from its ⋮ (SiteMenu.qml): its bookmark found by its address, else made, then shown in the view, the capture bar ready.
    function captureFromSite(address, title) {
        page.reload(() => {
            const mark = page.shown.bookmarks.find(b => b.address === address)
            if (mark) {
                page.openView(mark.id, false)
                return
            }
            const asked = { title: title, address: address, folder: page.folder, categories: "", note: "" }
            page.call("add", { asked: JSON.stringify(asked) }, text => {
                const answer = JSON.parse(text)
                if (answer.problem !== "") {
                    page.line = answer.problem
                    return
                }
                page.reload(() => page.openView(answer.id, false))
            })
        })
    }

    // The add form, opened (the demo's pictures); from Add… (`fill`, `work::add_fill`),
    // its title and its tie, the address typed by you.
    // « Un signet vers le web » or « … vers un fichier… » (NewMenu.qml, `kind`: "web" or
    // "file"): the form without a choice to make; for a file, its chooser first.
    function startAdd(fill, kind) {
        addForm.begin(page.folder)
        addForm.file = kind === "file"
        if (fill) {
            titleField.text = fill.title || ""
            addForm.tie = fill.tie || ""
        }
        if (addForm.file)
            fileChooser.open()
    }

    function closeView() {
        if (viewLoader.item)
            viewLoader.item.leave()
        page.viewing = null
        page.reload()
    }

    onVisibleChanged: if (visible) page.reload()
    Component.onCompleted: {
        page.reload()
        page.sioul.reloadViewDisplays()
    }

    // The border between the folders and the list (16 December 2026), which drags (CardEdge.qml):
    // the folders between 160 and 400 points, kept on this device per size of the window.
    CardEdge {
        id: bookmarksTreeEdge

        objectName: "treeEdge"
        visible: bookmarksColumns.visible && folderTree.visible && !page.window.compact
        x: bookmarksColumns.x + folderTree.x + folderTree.width + bookmarksColumns.spacing / 2 - width / 2
        y: bookmarksColumns.y
        height: bookmarksColumns.height
        sioul: page.sioul
        theme: page.theme
        side: "right"
        lined: true
        keyBase: "pane-width.bookmarks.tree"
        least: 160
        most: 400
        naturalWidth: 240
        areaWidth: page.width
        windowWidth: page.Window.window ? page.Window.window.width : page.width
        name: page.sioul.text("column-width")
        help: page.sioul.text("column-width-help")
    }

    // The list.
    RowLayout {
        id: bookmarksColumns

        visible: page.viewing === null
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // The folders (FolderTree.qml, as Letters has them): every bookmark first, then
        // each folder with how many it holds; the folder chosen is kept on this device.
        FolderTree {
            id: folderTree

            objectName: "bookmarkFolders"
            Layout.preferredWidth: bookmarksTreeEdge.columnWidth
            Layout.fillHeight: true
            sioul: page.sioul
            theme: page.theme
            all: page.sioul.text("bookmarks-all")
            allIcon: "bookmarks-organize"
            folders: page.shown.folders
            items: page.shown.bookmarks
            folderOf: b => b.folder
            keptAs: "bookmarks-folder"
            ready: page.shown.store === "open"
            makes: page.shown.store === "open"
            onAsked: (act, path) => page.folderAct(act, path)
            // A folder dragged onto another: as « Déplacer vers… » there.
            onMoved: (path, into) => folderAsk.acted("move", path, "", into)
            // A bookmark dragged from the list onto a folder: its folder changed, as its card does.
            takes: ["sioul-bookmark"]
            onTook: (into, source) => page.fileInto(source.bookmarkId, into)
        }

        // The bookmarks of the folder chosen.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            // The one head (ViewHead.qml): Chercher, Catégorie, the order; ⋮ (Exporter…) and ⚙.
            // No title (the rail names the page), no « Ajouter » (« Nouveau ▸ Un signet »).
            ViewHead {
                id: head

                objectName: "bookmarksHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                searchText: page.words
                filtersSet: page.categories.length > 0 ? 1 : 0
                onSearched: words => page.words = words
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: {
                    page.categories = []
                    page.keepDisplay()
                }
                moreActions: [
                    Action {
                        text: page.sioul.text("bookmarks-export")
                        enabled: page.shown.store === "open" && page.shown.bookmarks.length > 0
                        onTriggered: exportFolder.open()
                    }
                ]
                // Its categories' icons and colours (`looks.bookmark`, docs/looks.md).
                settings: SettingsButton {
                    sioul: page.sioul
                    theme: page.theme
                    view: "bookmarks"
                }
                sort: SortDrop {
                    sioul: page.sioul
                    theme: page.theme
                    options: [{ id: "name", text: page.sioul.text("view-sort-name") }, { id: "made", text: page.sioul.text("view-sort-created") }, { id: "changed", text: page.sioul.text("view-sort-changed") }]
                    chosen: page.sortBy
                    reverse: page.reversed
                    onPicked: id => {
                        page.sortBy = id
                        page.keepDisplay()
                    }
                    onReversed: on => {
                        page.reversed = on
                        page.keepDisplay()
                    }
                }

                FilterDrop {
                    visible: (page.shown.categories || []).length > 0
                    sioul: page.sioul
                    theme: page.theme
                    kind: "category"
                    name: page.sioul.text("view-filter-category")
                    options: (page.shown.categories || []).map(c => ({ id: c, text: c }))
                    // None ticked by you: every one shows, the usual state.
                    chosen: page.categories.length > 0 ? page.categories : (page.shown.categories || [])
                    usual: page.shown.categories || []
                    onPicked: ids => {
                        page.categories = ids.length === (page.shown.categories || []).length ? [] : ids
                        page.keepDisplay()
                    }
                }
            }
            // What goes here, and what goes in Papers and Letters: said while nothing is kept, and in the add form.
            Label {
                visible: page.shown.bookmarks.length === 0 || page.shown.problem !== "" || page.line !== ""
                Layout.fillWidth: true
                text: page.line !== "" ? page.line : (page.shown.problem !== "" ? page.shown.problem : page.sioul.text("bookmarks-help"))
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.shown.problem !== "" ? page.theme.warm : page.theme.muted
            }
            ListView {
                id: list

                objectName: "bookmarkList"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 6
                model: page.rows
                delegate: Rectangle {
                    id: row

                    required property var modelData

                    objectName: "bookmarkRow:" + row.modelData.id
                    width: list.width
                    implicitHeight: rowColumn.implicitHeight + 16
                    color: area.containsMouse ? page.theme.hover : page.theme.surface
                    border.color: page.theme.line
                    radius: 4
                    Accessible.role: Accessible.Button
                    Accessible.name: row.modelData.title

                    MouseArea {
                        id: area

                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: page.openCard(row.modelData.id)

                        // Dragged onto a folder of the tree (FolderTree.qml's `takes`): its title follows the pointer.
                        DragHandler {
                            id: rowDrag

                            objectName: "bookmarkRowDrag"
                            enabled: !(page.window && page.window.compact)
                            target: null
                            onActiveChanged: {
                                if (rowDrag.active) {
                                    bookmarkGhost.bookmarkId = row.modelData.id
                                    bookmarkGhost.text = row.modelData.title
                                    page.followDrag(area.mapToItem(page, rowDrag.centroid.position.x, rowDrag.centroid.position.y))
                                    bookmarkGhost.Drag.active = true
                                } else {
                                    page.dropBookmark()
                                }
                            }
                            onCentroidChanged: {
                                if (rowDrag.active)
                                    page.followDrag(area.mapToItem(page, rowDrag.centroid.position.x, rowDrag.centroid.position.y))
                            }
                        }
                    }
                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 8

                        ColumnLayout {
                            id: rowColumn

                            Layout.fillWidth: true
                            spacing: 2

                            Label {
                                Layout.fillWidth: true
                                text: row.modelData.title
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: page.theme.text
                            }
                            Label {
                                Layout.fillWidth: true
                                text: [row.modelData.place].concat(row.modelData.line !== "" ? [row.modelData.line] : []).join(" · ")
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            // Its categories, each with its icon and colour if given (TagChip.qml, docs/looks.md).
                            Loader {
                                active: (row.modelData.categories || []).length > 0
                                visible: active
                                Layout.fillWidth: true

                                sourceComponent: Component {
                                    Flow {
                                        objectName: "bookmarkTags"
                                        spacing: 6

                                        Repeater {
                                            model: row.modelData.categories

                                            delegate: TagChip {
                                                required property string modelData

                                                theme: page.theme
                                                kind: "bookmark"
                                                name: modelData
                                                prefix: "#"
                                                framed: false
                                                quiet: true
                                                pixelSize: 12
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Button {
                            visible: row.modelData.address !== ""
                            text: page.sioul.text("bookmarks-open")
                            onClicked: page.openView(row.modelData.id, false)
                        }
                    }
                }
            }
        }
    }

    // A web bookmark's page, in Sioul's view: made the first time one is opened (it starts Chromium).
    Loader {
        id: viewLoader

        active: false
        visible: page.viewing !== null
        anchors.fill: parent
        sourceComponent: BookmarkView {
            sioul: page.sioul
            theme: page.theme
            window: page.window
            onCloseAsked: page.closeView()
            onCaptured: page.reload()
            onReadAsked: capture => {
                page.openCard(page.viewing.id)
                bookmarkCard.read(capture)
            }
        }
    }

    BookmarkCard {
        id: bookmarkCard

        sioul: page.sioul
        theme: page.theme
        onSaved: page.reload()
        onOpenAsked: id => page.openView(id, false)
    }

    // Add: a web address or a file.
    SafeDialog {
        id: addForm

        property bool file: false
        property string chosen: ""
        property string problem: ""
        // The address of what Add… made it from, tied once made ("" for none).
        property string tie: ""
        // Asked, not answered yet (a PDF is read first): Add waits.
        property bool busy: false

        function begin(folder) {
            addForm.tie = ""
            tieHold.clear()
            addForm.busy = false
            addForm.file = false
            addForm.chosen = ""
            addForm.problem = ""
            addressField.text = ""
            titleField.text = ""
            folderField.text = folder
            categoriesField.text = ""
            captureNow.checked = true
            addForm.open()
            addressField.forceActiveFocus()
        }

        function make() {
            if (addForm.busy)
                return
            const asked = { title: titleField.text, folder: folderField.text, categories: categoriesField.text, note: "" }
            if (addForm.file)
                asked.file = addForm.chosen
            else
                asked.address = addressField.text
            const file = addForm.file
            const now = captureNow.checked
            // What Add… gave and what « Lier à… » holds, once each.
            const ties = (addForm.tie !== "" ? [addForm.tie] : []).concat(tieHold.ties.filter(t => t !== addForm.tie))
            addForm.busy = true
            page.call("add", { asked: JSON.stringify(asked) }, text => {
                addForm.busy = false
                const answer = JSON.parse(text)
                addForm.problem = answer.problem
                if (answer.problem !== "")
                    return
                // Tied to what it was made from (Add…) and to what « Lier à… » held, as "Link to…" ties.
                if (answer.id)
                    for (const tie of ties)
                        page.sioul.linkThings(tie, page.sioul.uriOf("bookmark", answer.id))
                addForm.tie = ""
                tieHold.clear()
                addForm.close()
                page.reload(() => {
                    if (!file && now)
                        page.openView(answer.id, true)
                })
            })
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(560, (parent ? addForm.roomWidth : 560) - 2 * page.theme.gap)
        title: page.sioul.text("bookmarks-add")

        contentItem: ColumnLayout {
            spacing: 10

            Label {
                Layout.fillWidth: true
                text: page.sioul.text("bookmarks-help")
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
            TextField {
                id: addressField

                objectName: "bookmarkAddressField"
                visible: !addForm.file
                Layout.fillWidth: true
                placeholderText: page.sioul.text("bookmarks-field-address-hint")
                onAccepted: addForm.make()
            }
            RowLayout {
                visible: addForm.file
                Layout.fillWidth: true

                Button {
                    text: page.sioul.text("bookmarks-choose-file")
                    onClicked: fileChooser.open()
                }
                Label {
                    Layout.fillWidth: true
                    text: addForm.chosen.substring(addForm.chosen.lastIndexOf("/") + 1)
                    textFormat: Text.PlainText
                    elide: Text.ElideMiddle
                    color: page.theme.text
                }
            }
            TextField {
                id: titleField

                Layout.fillWidth: true
                placeholderText: page.sioul.text("bookmarks-field-title-hint")
            }
            TextField {
                id: folderField

                Layout.fillWidth: true
                placeholderText: page.sioul.text("bookmarks-field-folder-hint")
            }
            TextField {
                id: categoriesField

                Layout.fillWidth: true
                placeholderText: page.sioul.text("bookmarks-field-categories-hint")
            }
            CheckBox {
                id: captureNow

                visible: !addForm.file
                text: page.sioul.text("bookmarks-capture-now")
            }
            Label {
                visible: addForm.problem !== ""
                Layout.fillWidth: true
                text: addForm.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }
            RowLayout {
                Layout.fillWidth: true

                Item {
                    Layout.fillWidth: true
                }
                // « Lier à… »: what it is kept with (creation design §2, step 8).
                TieHold {
                    id: tieHold

                    sioul: page.sioul
                    theme: page.theme
                    // Add only makes bookmarks: none of its own to leave out yet (review 9 R9-4).
                    kind: "bookmark"
                }
                Button {
                    text: page.sioul.text("ui-cancel")
                    onClicked: addForm.close()
                }
                Button {
                    objectName: "bookmarkAddSave"
                    text: page.sioul.text("ui-add")
                    enabled: !addForm.busy && (addForm.file ? addForm.chosen !== "" : addressField.text.trim() !== "")
                    onClicked: addForm.make()
                }
            }
        }
    }

    // A folder made, renamed or moved (TreeDialog.qml, the one dialog of every tree).
    TreeDialog {
        id: folderAsk

        sioul: page.sioul
        theme: page.theme
        places: folderTree.places
        onActed: (mode, path, name, into) => {
            const to = mode === "rename" ? (path.indexOf("/") > 0 ? path.slice(0, path.lastIndexOf("/") + 1) : "") + name : mode === "move" ? (into === "" ? "" : into + "/") + path.split("/").pop() : (into === "" ? "" : into + "/") + name
            page.call("folder", { action: mode === "make" ? "add" : "rename", path: mode === "make" ? to : path, to: to, with: false }, problem => {
                folderAsk.problem = problem
                if (problem !== "")
                    return
                folderAsk.close()
                if (mode !== "make" && (folderTree.selected === path || folderTree.selected.startsWith(path + "/")))
                    folderTree.choose(to + folderTree.selected.slice(path.length))
                page.reload()
            })
        }
    }
    // A folder holding bookmarks deleted only once asked: what goes with it.
    ConfirmDialog {
        id: folderDelete

        property string path: ""

        sioul: page.sioul
        theme: page.theme
        action: page.sioul.text("tree-delete").replace("…", "")
        onConfirmed: page.removeFolder(folderDelete.path, true)
    }


    FileDialog {
        id: fileChooser

        onAccepted: addForm.chosen = String(fileChooser.selectedFile)
    }

    FolderDialog {
        id: exportFolder

        onAccepted: {
            page.call("export", { folder: String(exportFolder.selectedFolder) }, text => {
                const answer = JSON.parse(text)
                page.line = answer.problem !== "" ? answer.problem : answer.line
            })
        }
    }

    Connections {
        target: page.sioul

        function onBookmarksAnswered(ticket, answer) {
            const then = page.waiting[ticket]
            if (then === undefined)
                return
            delete page.waiting[ticket]
            then(answer)
        }
    }
}
