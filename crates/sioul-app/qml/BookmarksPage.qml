// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Bookmarks (« Signets », docs/bookmarks.md): knowledge about
// the world the person keeps, web pages and files. Calm first: the folders
// on the left (FolderTree.qml, as Letters has them: each with how many it
// holds, the one chosen kept on this device), the bookmarks of the folder
// chosen on the right, newest
// change first, each row its title, its host or file name, its categories
// and one line of its last capture. Nothing stale, no count in red. Add
// (＋): a web address or a file, two lines saying what goes here and what
// goes in Papers and Letters. A row opens its side card (ThingCard.qml, its
// captures a block of it: BookmarkBlock.qml), where a web bookmark is made
// too; a file's keeps this page's form. A web bookmark opens in Sioul's own
// view with the capture bar (BookmarkView.qml). Everything lives in the
// sealed store. On a phone (its files sealed): the folders folded above the
// list, a web bookmark opened in the phone's browser (android/BookmarkView.qml),
// nothing captured, no browser's file read in nor list written out.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // Narrow, a phone or a small window: the folders fold above the list.
    readonly property bool compact: page.window.compact === true || page.width < 640
    // A phone, whose choosers give no path that Rust can read: nothing brought in nor written out.
    property bool onPhone: Qt.platform.os === "android"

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

    // The page's ⚙, open at one of its settings (the palette, SettingDoor.qml), or closed.
    function openSettings(open, key) {
        bookmarksSettings.show(open)
        if (open && key)
            Qt.callLater(() => bookmarksSettings.scrollTo(key))
    }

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
    // Let go after a while unseen (PageKeeper.qml): never while a call waits for its answer (`waiting`
    // changes in place: asked when the keeper looks) or a page is open in Sioul's view.
    function keepMade() {
        return Object.keys(page.waiting).length > 0 || page.viewing !== null
    }
    // Made again, its folder kept as at a start (`bookmarks-folder`) and its place in the list
    // given back, held in the keeper's memory (never written).
    function keptState() {
        return { list: listScroll.place() }
    }
    function restoreState(state) {
        if (state)
            listScroll.restore(state.list)
    }
    KeptScroll {
        id: listScroll

        sioul: page.sioul
        writes: false
        view: list
    }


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

    // A browser's exported file read into the bookmarks: its line here when nothing was added.
    function importFrom(file) {
        page.line = page.sioul.text("bookmarks-import-reading")
        page.call("import", { file: file }, line => {
            page.line = line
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

    // A bookmark's side card, by its id; `read`: a capture read in it as it opens.
    function openCard(id, read) {
        const mark = page.shown.bookmarks.find(b => b.id === id)
        page.window.openCard({ kind: "bookmark", itemId: id, title: mark ? mark.title : "", read: read || "" })
    }

    // A bookmark just made (its side card's « La capturer maintenant », its « Ouvrir »): the
    // page read again, then its page in Sioul's view.
    function showBookmark(id, captureNow) {
        page.reload(() => page.openView(id, captureNow === true))
    }

    // A web bookmark's page in Sioul's view; `captureNow`: one page captured once loaded.
    function openView(id, captureNow) {
        const mark = page.shown.bookmarks.find(b => b.id === id)
        // A file's, or one no longer kept: its card, which opens the file or says it is gone.
        if (!mark || mark.address === "") {
            page.viewing = null
            page.window.openCard({ kind: "bookmark", itemId: id })
            return
        }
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

    // A new bookmark (the demo's pictures, « Nouveau »): on its side card where you are, in the
    // folder shown, its title and its tie from Add… (`fill`, `work::add_fill`); a file's (`kind`
    // "file") on the same card, its file's chooser first (its `file` spot, made from the file
    // chosen once the card is left: `sheets::Sheet::stand_in`).
    function startAdd(fill, kind) {
        const ref = { kind: "bookmark", making: true, fill: { folder: page.folder, title: fill ? fill.title || "" : "", tie: fill ? fill.tie || "" : "" } }
        if (kind === "file")
            ref.choose = "file"
        page.window.openCard(ref)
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

    // The folders (FolderTree.qml, as Letters has them): every bookmark first, then
    // each folder with how many it holds; the folder chosen is kept on this device.
    // Beside the list (`sideSlot`), or folded above it (`foldSlot`).
    FolderTree {
        id: folderTree

        objectName: "bookmarkFolders"
        parent: page.compact ? foldSlot : sideSlot
        Layout.fillWidth: true
        Layout.fillHeight: !page.compact
        sioul: page.sioul
        theme: page.theme
        all: page.sioul.text("bookmarks-all")
        allIcon: "bookmarks-organize"
        folders: page.shown.folders
        items: page.shown.bookmarks
        folderOf: b => b.folder
        keptAs: "bookmarks-folder"
        ready: page.shown.store === "open"
        folds: page.compact
        makes: !page.compact && page.shown.store === "open"
        onAsked: (act, path) => page.folderAct(act, path)
        // A folder dragged onto another: as « Déplacer vers… » there.
        onMoved: (path, into) => folderAsk.acted("move", path, "", into)
        // A bookmark dragged from the list onto a folder: its folder changed, as its card does.
        takes: ["sioul-bookmark"]
        onTook: (into, source) => page.fileInto(source.bookmarkId, into)
    }

    // The border between the folders and the list (16 December 2026), which drags (CardEdge.qml):
    // the folders between 160 and 400 points, kept on this device per size of the window.
    CardEdge {
        id: bookmarksTreeEdge

        objectName: "treeEdge"
        visible: bookmarksColumns.visible && sideSlot.visible
        x: bookmarksColumns.x + sideSlot.x + sideSlot.width + bookmarksColumns.spacing / 2 - width / 2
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

    // ⋮: a browser's bookmarks read in, these written out in a folder.
    Action {
        id: importAction

        text: page.sioul.text("bookmarks-import")
        enabled: page.shown.store === "open"
        onTriggered: importFile.open()
    }
    Action {
        id: exportAction

        text: page.sioul.text("bookmarks-export")
        enabled: page.shown.store === "open" && page.shown.bookmarks.length > 0
        onTriggered: exportFolder.open()
    }

    // The list.
    RowLayout {
        id: bookmarksColumns

        visible: page.viewing === null
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // The folders' place beside the list.
        ColumnLayout {
            id: sideSlot

            visible: !page.compact
            Layout.preferredWidth: bookmarksTreeEdge.columnWidth
            Layout.maximumWidth: bookmarksTreeEdge.columnWidth
            Layout.fillHeight: true
        }

        // The bookmarks of the folder chosen.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            // The one head (ViewHead.qml): Chercher, Catégorie, the order; ⋮ (Depuis un navigateur…, Les écrire dans un dossier…) and ⚙.
            // No title (the rail names the page), no « Ajouter » (« Nouveau ▸ Un signet »).
            ViewHead {
                id: head

                objectName: "bookmarksHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "bookmarks#in-short"
                manualAbout: page.sioul.text("ui-bookmarks")
                searchText: page.words
                filtersSet: page.categories.length > 0 ? 1 : 0
                onSearched: words => page.words = words
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: {
                    page.categories = []
                    page.keepDisplay()
                }
                moreActions: page.onPhone ? [] : [importAction, exportAction]
                // Its categories' icons and colours (`looks.bookmark`, docs/looks.md).
                settings: SettingsButton {
                    id: bookmarksSettings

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
            RowLayout {
                visible: page.shown.bookmarks.length === 0 || page.shown.problem !== "" || page.line !== ""
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: page.line !== "" ? page.line : (page.shown.problem !== "" ? page.shown.problem : page.sioul.text("bookmarks-help-short"))
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: page.shown.problem !== "" ? page.theme.warm : page.theme.muted
                }
                ManualButton {
                    sioul: page.sioul
                    theme: page.theme
                    about: page.sioul.text("ui-bookmarks")
                    notes: [page.line === "" && page.shown.problem === "" ? { text: page.sioul.text("bookmarks-help") } : null]
                }
            }
            // On a phone with none: how its computers' come.
            Label {
                objectName: "bookmarksPhoneEmpty"
                visible: page.onPhone && page.shown.store === "open" && page.shown.bookmarks.length === 0 && page.line === ""
                Layout.fillWidth: true
                text: page.sioul.text("bookmarks-phone-empty")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
            // On a phone: the folders, behind one button that says where you are; unfolded, half
            // the page at most, scrolled there.
            Flickable {
                id: foldArea

                visible: page.compact
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(foldSlot.implicitHeight, page.height / 2)
                contentWidth: width
                contentHeight: foldSlot.implicitHeight
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                clip: true

                ColumnLayout {
                    id: foldSlot

                    width: foldArea.width
                }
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
                    implicitHeight: rowLine.implicitHeight + 16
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
                            enabled: !page.compact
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
                        id: rowLine

                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 8

                        ColumnLayout {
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

    // A web bookmark's page, in Sioul's view: made the first time one is opened (it starts Chromium;
    // on a phone, given to its browser: android/BookmarkView.qml).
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
            onReadAsked: capture => page.openCard(page.viewing.id, capture)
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


    // The file a browser exported, read into the bookmarks: said, with Undo, once done.
    FileDialog {
        id: importFile

        nameFilters: [page.sioul.text("bookmarks-import-kinds") + " (*.html *.htm)", page.sioul.text("ui-all-files") + " (*)"]
        onAccepted: page.importFrom(String(importFile.selectedFile))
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
        ignoreUnknownSignals: true

        function onBookmarksAnswered(ticket, answer) {
            const then = page.waiting[ticket]
            if (then === undefined)
                return
            delete page.waiting[ticket]
            then(answer)
        }
        // A bookmark made, changed, removed or put back on its side card: the list read again.
        function onThingWritten(token, answer) {
            if (page.visible && JSON.parse(answer || "{}").kind === "bookmark")
                page.reload()
        }
        function onThingMade(token, answer) {
            if (page.visible && JSON.parse(answer || "{}").kind === "bookmark")
                page.reload()
        }
        // Your other devices' bookmarks came in.
        function onSharedIn(stores) {
            if (page.visible && stores.indexOf("bookmarks/") >= 0)
                page.reload()
        }
    }
}
