// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Bookmarks (« Signets », docs/bookmarks.md), on a computer: knowledge about
// the world the person keeps, web pages and files. Calm first: the folders
// on the left, the bookmarks of the folder chosen on the right, newest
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
    // The folder chosen ("" for every bookmark), the words and category filtering.
    property string folder: ""
    property string words: ""
    property string category: ""
    // The bookmark whose page is open in Sioul's view; null for the list.
    property var viewing: null
    property string line: ""

    readonly property var rows: page.shown.bookmarks.filter(b => {
        if (page.folder !== "" && b.folder !== page.folder && !b.folder.startsWith(page.folder + "/"))
            return false
        if (page.category !== "" && !b.categories.includes(page.category))
            return false
        const w = page.words.trim().toLowerCase()
        return w === "" || (b.title + " " + b.address + " " + b.file + " " + b.note).toLowerCase().includes(w)
    })

    // The calls to Rust waiting for their answers, by ticket: each made on
    // the bookmarks' own thread, never the window's (review of the bookmarks, B1).
    property var waiting: ({})

    // A call to Rust (`bookmarksCall`); `then(answer)` once answered.
    function call(action, args, then) {
        const ticket = page.sioul.bookmarksCall(action, JSON.stringify(args))
        if (then)
            page.waiting[ticket] = then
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
    function startAdd(fill) {
        addForm.begin(page.folder)
        if (fill) {
            titleField.text = fill.title || ""
            addForm.tie = fill.tie || ""
        }
    }

    function closeView() {
        if (viewLoader.item)
            viewLoader.item.leave()
        page.viewing = null
        page.reload()
    }

    onVisibleChanged: if (visible) page.reload()
    Component.onCompleted: page.reload()

    // The list.
    RowLayout {
        visible: page.viewing === null
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // The folders.
        ColumnLayout {
            Layout.preferredWidth: 220
            Layout.fillHeight: true
            spacing: 4

            Label {
                text: page.sioul.text("bookmarks-folders")
                font.weight: Font.DemiBold
                color: page.theme.muted
            }
            ListView {
                id: folderList

                objectName: "bookmarkFolders"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: [""].concat(page.shown.folders)
                delegate: ItemDelegate {
                    id: folderRow

                    required property string modelData

                    width: folderList.width
                    leftPadding: 8 + 14 * (folderRow.modelData === "" ? 0 : folderRow.modelData.split("/").length - 1)
                    highlighted: page.folder === folderRow.modelData
                    text: folderRow.modelData === "" ? page.sioul.text("bookmarks-all") : page.theme.plain(folderRow.modelData.substring(folderRow.modelData.lastIndexOf("/") + 1))
                    onClicked: page.folder = folderRow.modelData
                }
            }
            Button {
                enabled: page.shown.store === "open"
                text: page.sioul.text("bookmarks-folder-new")
                icon.name: "folder-new"
                onClicked: folderAsk.ask("add", page.folder)
            }
            Button {
                visible: page.folder !== ""
                flat: true
                text: page.sioul.text("bookmarks-folder-rename")
                onClicked: folderAsk.ask("rename", page.folder)
            }
            Button {
                visible: page.folder !== ""
                flat: true
                text: page.sioul.text("bookmarks-folder-remove")
                onClicked: {
                    page.call("folder", { action: "remove", path: page.folder, to: "", with: false }, problem => {
                        page.line = problem
                        if (problem === "")
                            page.folder = ""
                        page.reload()
                    })
                }
            }
        }

        // The bookmarks of the folder chosen.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: page.sioul.text("ui-bookmarks")
                    font.pixelSize: 22
                    elide: Text.ElideRight
                    color: page.theme.text
                }
                Button {
                    objectName: "bookmarkAdd"
                    enabled: page.shown.store === "open"
                    text: page.sioul.text("bookmarks-add")
                    icon.name: "list-add"
                    onClicked: addForm.begin(page.folder)
                }
                Button {
                    enabled: page.shown.store === "open" && page.shown.bookmarks.length > 0
                    flat: true
                    text: page.sioul.text("bookmarks-export")
                    onClicked: exportFolder.open()
                }
                // Its categories' icons and colours (`looks.bookmark`, docs/looks.md).
                SettingsButton {
                    sioul: page.sioul
                    theme: page.theme
                    view: "bookmarks"
                }
            }
            RowLayout {
                visible: page.shown.bookmarks.length > 0
                Layout.fillWidth: true
                spacing: 8

                TextField {
                    objectName: "bookmarkWords"
                    Layout.fillWidth: true
                    placeholderText: page.sioul.text("bookmarks-filter-words")
                    onTextChanged: page.words = text
                }
                ComboBox {
                    visible: (page.shown.categories || []).length > 0
                    model: [page.sioul.text("bookmarks-filter-any")].concat((page.shown.categories || []).map(c => page.theme.plain(c)))
                    onActivated: index => page.category = index === 0 ? "" : page.shown.categories[index - 1]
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
            const tie = addForm.tie
            addForm.busy = true
            page.call("add", { asked: JSON.stringify(asked) }, text => {
                addForm.busy = false
                const answer = JSON.parse(text)
                addForm.problem = answer.problem
                if (answer.problem !== "")
                    return
                // Made by Add…: tied to what it was made from, as "Link to…" ties.
                if (tie !== "" && answer.id)
                    page.sioul.linkThings(tie, page.sioul.uriOf("bookmark", answer.id))
                addForm.tie = ""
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
            RowLayout {
                spacing: 8

                RadioButton {
                    objectName: "bookmarkAddAddress"
                    checked: !addForm.file
                    text: page.sioul.text("bookmarks-add-address")
                    onToggled: addForm.file = !checked
                }
                RadioButton {
                    objectName: "bookmarkAddFile"
                    checked: addForm.file
                    text: page.sioul.text("bookmarks-add-file")
                    onToggled: addForm.file = checked
                }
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

    // A folder made or renamed, asked in one field.
    SafeDialog {
        id: folderAsk

        property string action: "add"
        property string from: ""

        function ask(action, from) {
            folderAsk.action = action
            folderAsk.from = from
            folderName.text = action === "rename" ? from : (from === "" ? "" : from + "/")
            folderAsk.open()
            folderName.forceActiveFocus()
        }

        function done() {
            const action = folderAsk.action
            const to = folderName.text
            page.call("folder", { action: action, path: action === "rename" ? folderAsk.from : to, to: to, with: false }, problem => {
                page.line = problem
                if (problem === "" && action === "rename")
                    page.folder = to
                page.reload()
            })
            folderAsk.close()
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: page.sioul.text(folderAsk.action === "rename" ? "bookmarks-folder-rename" : "bookmarks-folder-new")

        contentItem: ColumnLayout {
            spacing: 8

            TextField {
                id: folderName

                Layout.preferredWidth: 320
                placeholderText: page.sioul.text("bookmarks-field-folder-hint")
                onAccepted: folderAsk.done()
            }
            RowLayout {
                Item {
                    Layout.fillWidth: true
                }
                Button {
                    text: page.sioul.text("ui-cancel")
                    onClicked: folderAsk.close()
                }
                Button {
                    text: page.sioul.text("ui-save")
                    enabled: folderName.text.trim() !== ""
                    onClicked: folderAsk.done()
                }
            }
        }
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
