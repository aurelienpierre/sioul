// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Letters page (docs/porch.md, "Paper letters"): your paper post, as
// scans read on a computer, and letters written in Sioul. It opens on the
// letters waiting, each a card (LettersSection.qml), then those filed, by
// year, the newest first. "Add a letter…" asks first which one: a letter
// received (its scan, copied into the folder scans arrive in) or a letter
// to write (LetterEditor.qml), on every device. Its bar links scans where
// they are (never copied: a linked scan that moved or went says so) and
// opens that folder; its ⚙ holds where scans arrive, and what installs the
// reading programs when this computer lacks them. A phone reads no scan: it
// shows the cards a computer read, without linking, and its chooser says
// why a letter received is added on a computer.
// The tree at the left (FolderTree.qml, as Bookmarks has it) shows the
// states (received first, then sent, then drafts), each with the folders
// of the person's own inside it and how many letters each holds; the line
// chosen narrows the list to its letters, its folders' included, and is
// kept on this device. On a phone the tree folds above the list, behind
// one button saying where you are. "Move…" sends a letter to another state
// or folder: its scan moves there (docs/porch.md, "States and folders").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    property var shown: ({ inbox: "", letters: [], filed: [], projects: [], missing: "", reader: "", states: [], folders: [] })
    // The page's data asked once.
    property bool loaded: false
    // A phone, or a window too narrow for the tree beside the list: the tree folds above it.
    readonly property bool compact: page.window.compact === true || page.width < 640
    // The line chosen in the tree: a state ("received"), or a folder of the person's
    // own inside it ("sent/Town hall"); the state and the folder it names.
    readonly property string nodeShown: letterTree.selected
    readonly property string stateShown: page.nodeShown.split("/")[0]
    readonly property string folderShown: page.nodeShown.indexOf("/") < 0 ? "" : page.nodeShown.substring(page.nodeShown.indexOf("/") + 1)
    // A letter's line in the tree: its state, then its folder.
    function nodeOf(letter) {
        const folder = letter.folder || ""
        return (letter.state || "received") + (folder === "" ? "" : "/" + folder)
    }
    // What the tree lets through: the letters of the line chosen, its folders' included.
    function keeps(letter) {
        const node = page.nodeOf(letter)
        return node === page.nodeShown || node.startsWith(page.nodeShown + "/")
    }
    // Every letter, waiting and filed: what the tree counts.
    readonly property var everyLetter: (page.shown.letters || []).concat(...(page.shown.filed || []).map(y => y.letters))
    readonly property var filtered: Object.assign({}, page.shown, {
        letters: (page.shown.letters || []).filter(l => page.keeps(l)),
        filed: (page.shown.filed || []).map(y => ({ year: y.year, letters: y.letters.filter(l => page.keeps(l)) })).filter(y => y.letters.length > 0)
    })
    // The Move dialog's folders, of every state: "All folders", then each folder indented by its depth.
    readonly property var folderLines: [{ path: "", label: page.sioul.text("letters-folders-all") }].concat((page.shown.folders || []).map(f => ({ path: f, label: "\u2003".repeat(f.split("/").length - 1) + f.split("/").pop() })))

    // Where a letter goes: its state and a folder of the person's own; its scan moves there.
    function moveLetter(letter) {
        moveDialog.letter = letter
        moveState.currentIndex = Math.max(0, (page.shown.states || []).findIndex(st => st.id === (letter.state || "received")))
        moveFolder.currentIndex = Math.max(0, page.folderLines.findIndex(l => l.path === (letter.folder || "")))
        newFolder.text = ""
        moveDialog.problem = ""
        moveDialog.title = page.theme.plain(letter.sender)
        moveDialog.open()
    }
    // On a computer, the place and its bar: the folder, linking, the settings; a
    // letter received is added there. A test stands in for a phone by setting it.
    property bool place: Qt.platform.os !== "android"
    // The chooser "Add a letter", for a test to answer.
    // The letter to bring into view once read (`openLetter`), by its id.
    property string wanted: ""
    property alias section: section

    // An act of the folder tree (FolderTree.qml): asked in the one dialog, or a delete at
    // once (the letters never go: they stay in their state, with no folder).
    function folderAct(act, path) {
        folderDialog.letterState = path.split("/")[0] || "received"
        if (act === "make")
            folderDialog.ask("make", "", path)
        else if (act === "rename")
            folderDialog.ask("rename", path)
        else if (act === "move")
            folderDialog.ask("move", path, path.slice(0, path.lastIndexOf("/")))
        else {
            page.sioul.letterDeleteFolder(folderDialog.letterState, path.slice(path.indexOf("/") + 1))
            if (letterTree.selected === path || letterTree.selected.startsWith(path + "/"))
                letterTree.choose(folderDialog.letterState)
        }
    }

    // The letters read off the window's thread (`ask("letters-view")`): the page shows what it
    // has at once and fills in on the answer, its place kept.
    readonly property Asked lettersAsk: Asked {
        sioul: page.sioul
        kind: "letters-view"
        direct: () => typeof page.sioul.letters === "function" ? page.sioul.letters() : ""
        onArrived: text => {
            lettersPlace.keep(() => {
                page.shown = JSON.parse(text)
            })
            page.loaded = true
            if (page.wanted !== "")
                Qt.callLater(page.reveal)
        }
    }

    function reload() {
        page.lettersAsk.again()
        // An answer already shown and unchanged comes no more: a letter asked for is shown now.
        if (page.loaded && page.wanted !== "")
            Qt.callLater(page.reveal)
    }

    // A letter come, answered, filed or taken out: the page keeps its place (ListPlace.qml).
    ListPlace {
        id: lettersPlace

        view: scroll
    }

    // A scan chosen here, copied into the folder: "A letter I received" in the chooser.
    function addScan() {
        section.addScan()
    }

    // Scans kept elsewhere, linked where they are.
    function linkScans() {
        section.linkScans()
    }

    // The letters' editor, made at its first use: a letter of the list (`id`), or a new one ("") in the
    // folder shown, with the fields given (its recipient, from a contact's card) or none.
    function writeLetter(id, fields) {
        section.problem = ""
        editorLoader.active = true
        if (id === "")
            editorLoader.made.newLetter(fields || {}, page.stateShown === "draft" ? page.folderShown : "")
        else
            editorLoader.made.openLetter(id)
    }

    // "Reply by letter": a new draft to the letter's sender, its reference as yours, in its folder,
    // and which letter it answers (`answers`: the two are tied once it is saved).
    function replyLetter(letter) {
        editorLoader.active = true
        editorLoader.made.newLetter({ to_name: letter.sender || "", your_ref: letter.reference || "", answers: letter.id ? "sioul:letter/" + letter.id : "" }, letter.folder || "")
    }

    Loader {
        id: editorLoader

        // What it holds, once made.
        readonly property var made: editorLoader.item

        objectName: "letterEditorLoader"
        active: false
        sourceComponent: LetterEditor {
            sioul: page.sioul
            theme: page.theme
            window: page.window
            onSaved: page.reload()
            onRefused: why => section.problem = why
        }
    }

    // The page's ⚙, open at one of its settings (the palette, SettingDoor.qml).
    function openSettings(open, key) {
        settingsButton.show(true)
        if (key)
            Qt.callLater(() => settingsButton.scrollTo(key))
    }

    // For the window's images: the settings panel, floating over the page.
    function grabSettings(path) {
        settingsButton.grab(path)
    }

    // Let go after a while unseen (PageKeeper.qml): never while a letter's act or its persons
    // chosen wait for their answer (the letters' editor, a dialog, keeps it while open); its
    // folder is kept as at a start (`letters-node`).
    readonly property bool keepMade: Object.keys(section.datedPending).length > 0 || section.forAsked !== ""
    // Made again, its place in the page given back, held in the keeper's memory (never written).
    function keptState() {
        return { scroll: lettersScroll.place() }
    }
    function restoreState(state) {
        if (state)
            lettersScroll.restore(state.scroll)
    }
    KeptScroll {
        id: lettersScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }


    // A letter brought into view: its card, or its row among those filed.
    function openLetter(id) {
        page.wanted = id
        wantedFor.restart()
        page.reload()
    }

    // A letter not read yet (a file a site offered, filed where scans arrive, read
    // within a minute) stays wanted until it shows, then comes into view; for two
    // minutes at most, and not once you left the page: where no program reads
    // scans, it never shows, and the page never jumps to it later.
    Timer {
        id: wantedFor

        interval: 2 * 60 * 1000
        onTriggered: page.wanted = ""
    }

    function reveal() {
        const id = page.wanted
        if (id === "")
            return
        // Under another line of the tree: its state chosen, every folder of it shown.
        const letter = page.everyLetter.find(l => l.id === id)
        if (letter && !page.keeps(letter))
            letterTree.choose(letter.state || "received")
        const found = page.find(column, id)
        if (found === null)
            return
        page.wanted = ""
        lettersPlace.leave()
        scroll.contentItem.contentY = Math.max(0, Math.min(found.mapToItem(column, 0, 0).y, column.height - scroll.availableHeight))
    }

    // The first item under `item` showing the letter `id` (its `letterId`).
    function find(item, id) {
        if (item === null)
            return null
        if (item.letterId !== undefined && item.letterId === id)
            return item
        for (let i = 0; i < item.children.length; i++) {
            const found = page.find(item.children[i], id)
            if (found !== null)
                return found
        }
        return null
    }

    onVisibleChanged: {
        if (page.visible)
            page.reload()
        else
            page.wanted = ""
    }
    Component.onCompleted: page.reload()

    // A scan read, linked or filed, here or by another device: shown at once.
    Connections {
        target: page.sioul

        function onLettersChanged() {
            if (page.visible)
                page.reload()
        }

        // Whom each letter is for, and the persons to choose.
        function onPersonsChanged() {
            if (page.visible)
                page.reload()
        }
    }

    // The states and folders (FolderTree.qml, as Bookmarks has them): the line chosen
    // narrows the list and is kept on this device. Beside the list on a computer
    // (`sideSlot`); on a phone, folded above it (`foldSlot`).
    FolderTree {
        id: letterTree

        objectName: "letterTree"
        parent: page.compact ? foldSlot : sideSlot
        Layout.fillWidth: true
        Layout.fillHeight: !page.compact
        sioul: page.sioul
        theme: page.theme
        tops: (page.shown.states || []).map(st => ({ path: st.id, label: st.label, icon: ({ received: "mail-folder-inbox", sent: "mail-folder-sent", draft: "document-edit" })[st.id] || "" }))
        folders: [].concat(...(page.shown.states || []).map(st => (st.folders || []).map(f => st.id + "/" + f)))
        items: page.everyLetter
        folderOf: letter => page.nodeOf(letter)
        fallback: "received"
        keptAs: "letters-node"
        // The list read (`letters::View::read`): a list that does not read this minute never clears the line kept.
        ready: page.shown.read === true
        folds: page.compact
        // No new folder on a phone, as before the one tree (its scans are read on a computer).
        makes: !page.compact && page.place
        newPlace: letterTree.selected.split("/")[0] || "received"
        own: path => path.indexOf("/") > 0
        // A folder dragged stays in its state, as « Déplacer vers… » keeps it.
        movesTo: (path, into) => path.split("/")[0] === into.split("/")[0]
        onAsked: (act, path) => page.folderAct(act, path)
        onMoved: (path, into) => {
            folderDialog.letterState = path.split("/")[0]
            folderDialog.acted("move", path, "", into)
        }
    }

    // The border between the folders and the list (16 December 2026), which drags (CardEdge.qml):
    // the folders between 160 and 400 points, kept on this device per size of the window.
    CardEdge {
        id: lettersTreeEdge

        objectName: "treeEdge"
        visible: sideSlot.visible
        x: lettersColumns.x + sideSlot.x + sideSlot.width + lettersColumns.spacing / 2 - width / 2
        y: lettersColumns.y
        height: lettersColumns.height
        sioul: page.sioul
        theme: page.theme
        side: "right"
        lined: true
        keyBase: "pane-width.letters.tree"
        least: 160
        most: 400
        naturalWidth: 240
        areaWidth: page.width
        windowWidth: page.Window.window ? page.Window.window.width : page.width
        name: page.sioul.text("column-width")
        help: page.sioul.text("column-width-help")
    }

    RowLayout {
        id: lettersColumns

        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        ColumnLayout {
            id: sideSlot

            visible: !page.compact
            Layout.preferredWidth: lettersTreeEdge.columnWidth
            Layout.maximumWidth: lettersTreeEdge.columnWidth
            Layout.fillHeight: true
        }

        ScrollView {
            id: scroll

            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true

            // A legible column, centred in the page (PageColumn.qml).
            PageColumn {
                id: column

                theme: page.theme
                room: scroll.availableWidth
                spacing: 8

                // The one head (ViewHead.qml): ⋮ (scans linked, the folder opened or chosen) and ⚙
                // at the right. No title (the rail names the page), no line on where scans go (the
                // folder field of ⚙ says it), no « Ajouter une lettre… »: « Nouveau ▸ Une lettre
                // papier » has its two ways, « Une lettre à écrire » and « Une lettre reçue… ».
                ViewHead {
                    id: head

                    objectName: "lettersHead"
                    Layout.fillWidth: true
                    sioul: page.sioul
                    theme: page.theme
                    manual: "papers#paper-letters"
                    manualAbout: page.sioul.text("ui-letters")
                    // The search, the filters and the sort of the letters wait for their list's filter (build report).
                    tools: page.theme.compact
                    searchable: false
                    onNewAsked: page.window.showNewMenu(head.toolsLine)
                    moreActions: [
                        Action {
                            text: page.sioul.text("letters-link")
                            enabled: page.place
                            onTriggered: page.linkScans()
                        },
                        Action {
                            text: page.shown.inbox !== "" ? page.sioul.text("letters-open-folder") : page.sioul.text("letters-choose-folder")
                            enabled: page.place
                            onTriggered: {
                                if (page.shown.inbox === "") {
                                    page.openSettings()
                                    return
                                }
                                section.withFolder(folder => {
                                    if (folder !== "")
                                        Qt.openUrlExternally(page.theme.fileUrl(folder))
                                    else
                                        page.openSettings()
                                })
                            }
                        }
                    ]
                    settings: SettingsButton {
                        id: settingsButton

                        visible: page.place
                        sioul: page.sioul
                        theme: page.theme
                        view: "letters"
                    }
                }
                // Scans waiting, unread: what installs the reader, its command to copy.
                CommandText {
                    visible: page.place && page.shown.missing !== ""
                    Layout.fillWidth: true
                    sioul: page.sioul
                    theme: page.theme
                    text: page.sioul.textWith("letters-no-ocr", "hint", page.shown.missing)
                    color: page.theme.warm
                }
                // On a phone: the tree, folded behind one button saying where you are.
                ColumnLayout {
                    id: foldSlot

                    visible: page.compact
                    Layout.fillWidth: true
                }
                Label {
                    visible: page.filtered.letters.length === 0 && (page.filtered.filed || []).length === 0 && (page.shown.letters.length > 0 || (page.shown.filed || []).length > 0)
                    Layout.fillWidth: true
                    text: page.sioul.text("letters-none-here")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }
                Label {
                    visible: page.shown.letters.length === 0 && (page.shown.filed || []).length === 0
                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    text: page.sioul.text("letters-none")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }

                // The letters waiting: their cards.
                LettersSection {
                    id: section

                    Layout.fillWidth: true
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    shown: page.filtered
                    onChanged: page.reload()
                    onSettingsWanted: page.openSettings()
                    onMoveWanted: letter => page.moveLetter(letter)
                    onWriteWanted: id => page.writeLetter(id)
                    onReplyWanted: letter => page.replyLetter(letter)
                }

                // Then those filed, by year, the newest first: who, what, when, the scan one click away.
                Label {
                    visible: (page.filtered.filed || []).length > 0
                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    text: page.sioul.text("letters-filed")
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    color: page.theme.text
                }
                Repeater {
                    model: page.filtered.filed || []

                    delegate: ColumnLayout {
                        id: year

                        required property var modelData
                        readonly property string placeKey: "year:" + year.modelData.year

                        Layout.fillWidth: true
                        spacing: 4

                        Label {
                            Layout.topMargin: 6
                            text: year.modelData.year
                            textFormat: Text.PlainText
                            font.weight: Font.DemiBold
                            color: page.theme.muted
                        }
                        Repeater {
                            model: year.modelData.letters

                            delegate: ColumnLayout {
                                id: filed

                                required property var modelData
                                readonly property string letterId: filed.modelData.id
                                readonly property string placeKey: filed.letterId

                                Layout.fillWidth: true
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8

                                    Icon {
                                        iconName: "mail-read"
                                    }
                                    // What the scan says (its letterhead) is plain text, as wide as the row lets it.
                                    Label {
                                        Layout.fillWidth: true
                                        Layout.preferredWidth: 0
                                        text: filed.modelData.sender + " · " + filed.modelData.kind_label
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.text
                                    }
                                    Label {
                                        text: filed.modelData.received
                                        textFormat: Text.PlainText
                                        font.pixelSize: 12
                                        color: page.theme.muted
                                    }
                                    Button {
                                        objectName: "letterEdit"
                                        visible: filed.modelData.written === true
                                        flat: true
                                        text: page.sioul.text("letters-edit")
                                        onClicked: page.writeLetter(filed.modelData.id)
                                    }
                                    Button {
                                        visible: filed.modelData.gone !== true
                                        flat: true
                                        text: page.sioul.text("letters-scan")
                                        onClicked: Qt.openUrlExternally(typeof page.sioul.openableUrl === "function" ? page.sioul.openableUrl(filed.modelData.file) : page.theme.fileUrl(filed.modelData.file))
                                    }
                                }
                                // What it is about, on one line.
                                Label {
                                    objectName: "letterSubject"
                                    visible: text !== ""
                                    Layout.fillWidth: true
                                    text: filed.modelData.subject || ""
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    maximumLineCount: 1
                                    color: page.theme.muted
                                }
                                // Its tags, each with its icon and colour if given (TagChip.qml, docs/looks.md),
                                // then "Tags…": on a line of their own, which wraps on a phone.
                                Flow {
                                    objectName: "letterTags"
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Repeater {
                                        model: filed.modelData.tags || []

                                        delegate: TagChip {
                                            required property string modelData

                                            theme: page.theme
                                            kind: "letter"
                                            name: modelData
                                            prefix: "#"
                                            framed: false
                                            quiet: true
                                            pixelSize: 12
                                        }
                                    }
                                    SenderButton {
                                        sioul: page.sioul
                                        theme: page.theme
                                        window: page.window
                                        who: section.senderOf(filed.modelData)
                                    }
                                    Button {
                                        objectName: "letterTagsEdit"
                                        flat: true
                                        text: page.sioul.text("letters-tags")
                                        onClicked: section.editTags(filed.modelData)
                                    }
                                    Button {
                                        objectName: "letterCorrect"
                                        visible: filed.modelData.corrects === true
                                        flat: true
                                        text: page.sioul.text("letters-correct")
                                        onClicked: section.correct(filed.modelData)
                                    }
                                    Button {
                                        objectName: "letterMove"
                                        flat: true
                                        text: page.sioul.text("letters-move")
                                        onClicked: page.moveLetter(filed.modelData)
                                    }
                                }
                                Label {
                                    visible: filed.modelData.gone === true || filed.modelData.linked === true
                                    Layout.fillWidth: true
                                    text: filed.modelData.gone === true ? page.sioul.textWith("letters-gone", "file", filed.modelData.file) : page.sioul.textWith("letters-linked-here", "file", filed.modelData.file)
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 12
                                    color: page.theme.muted
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Where a letter goes: its state, a folder of the person's own (or a new one typed); its scan moves there.
    SafeDialog {
        id: moveDialog

        property var letter: null
        property string problem: ""

        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(480, (parent ? moveDialog.roomWidth : 480) - 2 * page.theme.gap)

        contentItem: ScrollView {
            id: moveDialogScroll

            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: moveDialogScroll.availableWidth
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: page.sioul.text("letters-move-state")
                    font.weight: Font.DemiBold
                    color: page.theme.text
                }
                PlainComboBox {
                    id: moveState

                    objectName: "letterMoveState"
                    Layout.fillWidth: true
                    model: (page.shown.states || []).map(st => page.theme.plain(st.label))
                }
                Label {
                    Layout.fillWidth: true
                    text: page.sioul.text("letters-move-folder")
                    font.weight: Font.DemiBold
                    color: page.theme.text
                }
                PlainComboBox {
                    id: moveFolder

                    objectName: "letterMoveFolder"
                    Layout.fillWidth: true
                    model: [page.sioul.text("letters-folder-none")].concat(page.folderLines.slice(1).map(l => page.theme.plain(l.label)))
                }
                TextField {
                    id: newFolder

                    objectName: "letterMoveNewFolder"
                    Layout.fillWidth: true
                    placeholderText: page.sioul.text("letters-folder-name")
                }
                Label {
                    Layout.fillWidth: true
                    text: page.sioul.text("letters-move-help")
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: page.theme.muted
                }
                Label {
                    visible: moveDialog.problem !== ""
                    Layout.fillWidth: true
                    text: moveDialog.problem
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: page.theme.warm
                }
            }
        }

        footer: DialogFoot {
            sioul: page.sioul
            theme: page.theme
            mainName: "letterMoveSave"
            mainText: page.sioul.text("letters-move-save")
            onAccepted: {
                const state = (page.shown.states || [])[moveState.currentIndex]
                const folder = newFolder.text.trim() !== "" ? newFolder.text.trim() : page.folderLines[moveFolder.currentIndex].path
                moveDialog.problem = page.sioul.letterMove(moveDialog.letter.id, state ? state.id : "received", folder)
                if (moveDialog.problem === "") {
                    moveDialog.close()
                    page.reload()
                }
            }
            onRejected: moveDialog.close()
        }
    }

    // A folder of the person's own made, renamed or moved (TreeDialog.qml, the one
    // dialog of every tree): inside one state, whose folders are its places.
    TreeDialog {
        id: folderDialog

        sioul: page.sioul
        theme: page.theme
        top: false
        places: letterTree.places.filter(p => p.path.split("/")[0] === folderDialog.letterState)

        property string letterState: "received"

        onActed: (mode, path, name, into) => {
            const inside = p => p.indexOf("/") > 0 ? p.slice(p.indexOf("/") + 1) : ""
            const join = (parent, leaf) => parent === "" ? leaf : parent + "/" + leaf
            if (mode === "make") {
                folderDialog.problem = page.sioul.letterNewFolder(folderDialog.letterState, join(inside(into), name))
                if (folderDialog.problem === "") {
                    folderDialog.close()
                    page.reload()
                }
                return
            }
            const from = inside(path)
            const parent = from.indexOf("/") > 0 ? from.slice(0, from.lastIndexOf("/")) : ""
            const to = mode === "rename" ? join(parent, name) : join(inside(into), from.split("/").pop())
            page.sioul.letterMoveFolder(folderDialog.letterState, from, to)
            folderDialog.close()
            if (letterTree.selected === path || letterTree.selected.startsWith(path + "/"))
                letterTree.choose(folderDialog.letterState + "/" + to + letterTree.selected.slice(path.length))
        }
    }

}
