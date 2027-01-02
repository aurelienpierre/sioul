// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Clients (docs/clients.md, "The view"; clientsview.rs): the people you work
// for, under the word you call them. « Aujourd'hui », the clients of today's
// and tomorrow's appointments, in their order, each a press away from writing
// its session; « Tous », every client, the archived folded at the end, and
// one search over every file (names, notes, records, attachments), which
// says where the words are. At the right, the one open (ClientFile.qml); on a
// phone it takes the page and Back closes it. A client this device holds the
// billing profile of alone opens its side card. Everything is read and
// written off the window's thread (`ask`, `clientAct`).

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

    property var shown: ({ state: "open", problem: "", word: "", visits: [], clients: [], archived: [] })
    // The clients of today and tomorrow ("today"), every client ("all"), or a question over their records ("count").
    property string tab: "today"
    property string query: ""
    // What the search found over every file; null until its answer.
    property var found: null
    property bool archivedShown: false
    property string problem: ""
    // The client open, by its id, and its page as Rust made it last (`view::Whole`); null until then.
    property string openId: ""
    property var file: null
    // The part of the client's file to open once the page is read ("note/<id>", `openPart`), and the
    // attachment to bring in sight, by its id; "" none.
    property string partAsked: ""
    property string pointed: ""
    // What this place is called: your own word, else « Clients ».
    readonly property string called: (page.shown.word || "") !== "" ? page.shown.word : page.sioul.text("ui-clients")
    readonly property bool searching: page.tab === "all" && page.query.trim() !== ""
    // Why the lists are not whole, or an act refused; and whether an empty list says that there is none.
    readonly property string problemSaid: page.problem !== "" ? page.problem : page.shown.problem || ""
    readonly property bool listsWhole: page.shown.state !== "wait" && (page.shown.problem || "") === "" && (page.shown.unread || "") === ""
    readonly property var visitsNow: (page.shown.visits || []).filter(v => !v.tomorrow)
    readonly property var visitsThen: (page.shown.visits || []).filter(v => v.tomorrow)

    // The page's ⚙, open at one of its settings (the palette, SettingDoor.qml), or closed.
    function openSettings(open, key) {
        clientsSettings.show(open)
        if (open && key)
            Qt.callLater(() => clientsSettings.scrollTo(key))
    }

    // On a phone, the client open takes the page; Back closes it (main.qml).
    readonly property bool canGoBack: page.openId !== ""
    readonly property string barManual: page.openId !== "" ? "client-files#a-clients-file" : ""
    // Something of a client's file is in sight: their page, a record's or a note's form, what a
    // search found, the answer of Count and the records behind it. The phone's Recents keep
    // Sioul's picture out meanwhile (RecentsGuard.qml, main.qml).
    readonly property bool fileShown: rowDialog.visible || noteDialog.visible || (page.visible && (page.openId !== "" || (page.searching && page.found !== null) || (page.tab === "count" && countView.answer !== null)))
    function back() {
        page.partAsked = ""
        page.openId = ""
        page.file = null
    }

    // What is asked of the forms' thread (`clientAct`) and not yet answered: what its answer does, by token.
    property var pending: ({})
    property int asks: 0
    // Let go after a while unseen (PageKeeper.qml): never while an act waits for its answer or a
    // form is open; made again as it was, held in the keeper's memory (never written).
    readonly property bool keepMade: Object.keys(page.pending).length > 0 || rowDialog.visible || noteDialog.visible || joinDialog.visible || templates.visible || fileView.unsaved
    function keptState() {
        return { tab: page.tab, query: page.query, question: countView.question, archived: page.archivedShown, open: page.openId, list: listScroll.place(), detail: page.openId !== "" ? detailScroll.place() : 0 }
    }
    function restoreState(state) {
        if (!state)
            return
        page.tab = state.tab || "today"
        page.query = state.query || ""
        if (state.question)
            countView.take(state.question)
        page.archivedShown = state.archived === true
        if (state.open) {
            page.open(state.open)
            detailScroll.restore(state.detail)
        }
        listScroll.restore(state.list)
    }
    KeptScroll {
        id: listScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }
    KeptScroll {
        id: detailScroll

        sioul: page.sioul
        writes: false
        view: detail
    }

    readonly property Asked viewAsk: Asked {
        sioul: page.sioul
        kind: "clients-view"
        onArrived: text => listPlace.keep(() => {
            page.shown = JSON.parse(text)
        })
    }
    readonly property Asked fileAsk: Asked {
        sioul: page.sioul
        kind: page.openId !== "" ? "client-file" : ""
        args: page.openId !== "" ? JSON.stringify({ id: page.openId }) : ""
        onArrived: text => page.fileCame(text)
    }
    readonly property Asked searchAsk: Asked {
        sioul: page.sioul
        kind: page.searching ? "clients-search" : ""
        args: page.searching ? JSON.stringify({ words: page.query.trim() }) : ""
        onArrived: text => {
            const got = JSON.parse(text)
            if (page.searching && got.words === page.query.trim())
                page.found = got
        }
    }

    // The client's page came: shown when it is the one open; one no longer there closes, its reason said.
    function fileCame(text) {
        const got = JSON.parse(text)
        if (got.id !== page.openId)
            return
        if (got.gone) {
            page.problem = got.problem || ""
            page.back()
            return
        }
        detailPlace.keep(() => {
            page.file = got
        })
        const part = page.partAsked
        page.partAsked = ""
        if (part !== "")
            page.showPart(part)
    }
    // A part of the file open: a note's or a record's form, an attachment in sight in its folder, a
    // kind's records or the description, which the page shows. One no longer there is said.
    function showPart(part) {
        const at = part.split("/")
        const folders = page.file.folders || []
        const records = page.file.databases || []
        const holds = (list, id) => (list || []).some(thing => thing.id === id)
        if (at[0] === "note") {
            const folder = folders.find(f => holds(f.notes, at[1]))
            if (folder)
                return page.openNote(page.openId, at[1], folder.id)
        } else if (at[0] === "file") {
            if (folders.some(f => holds(f.files, at[1]))) {
                page.pointed = at[1]
                return
            }
        } else if (at[0] === "db" && at.length === 3) {
            if (records.some(kind => (kind.rows || []).some(row => row.id === at[2] && row.kind === at[1])))
                return page.openRow(page.openId, at[1], at[2], null)
        } else {
            return
        }
        page.problem = page.sioul.text("clients-part-gone")
    }
    // A line of the file brought in sight.
    function bringInSight(item) {
        const flick = detail.contentItem
        const y = item.mapToItem(fileView, 0, 0).y
        flick.contentY = Math.max(0, Math.min(y - detail.height / 3, flick.contentHeight - flick.height))
    }

    function reload() {
        page.viewAsk.again()
        if (page.openId !== "")
            page.fileAsk.again()
        if (page.searching)
            page.searchAsk.again()
        if (countView.active)
            countView.reload()
    }

    // The words typed, searched a moment after the last letter: every file is read at each search.
    Timer {
        id: searchSoon

        interval: 250
        onTriggered: page.searchAsk.again()
    }
    function search(words) {
        page.query = words
        page.found = null
        if (words.trim() === "")
            return
        page.tab = "all"
        searchSoon.restart()
    }

    // One client's page; a client of the profiles alone, its side card.
    function open(id) {
        if (id.startsWith("profile:")) {
            page.window.openCard({ kind: "client", itemId: id })
            return
        }
        if (id !== page.openId)
            page.file = null
        page.partAsked = ""
        page.pointed = ""
        page.problem = ""
        page.openId = id
        page.fileAsk.again()
    }

    // What an address names ("sioul:client/<id>", then "/note/<id>", "/file/<id>" or
    // "/db/<kind>/<record>"): the client's page, then that part of it, looked for in the file as it
    // is read now, never in the page last made.
    function openPart(address) {
        const at = address.slice("sioul:client/".length).split("/").map(decodeURIComponent)
        page.open(at[0])
        if (at.length === 1 || page.openId !== at[0])
            return
        page.fileAsk.againSaid()
        page.partAsked = at.slice(1).join("/")
    }

    // An act, its answer handed to `then` (an object with its `id`, its `problem`…); its problem said.
    function act(name, asked, then) {
        page.asks += 1
        const token = "client-act " + Date.now() + " " + page.asks
        const pending = Object.assign({}, page.pending)
        pending[token] = then || (() => {})
        page.pending = pending
        page.problem = ""
        page.sioul.clientAct(token, name, JSON.stringify(asked))
    }
    function heard(token, text) {
        if (!Object.prototype.hasOwnProperty.call(page.pending, token))
            return
        const then = page.pending[token]
        const pending = Object.assign({}, page.pending)
        delete pending[token]
        page.pending = pending
        const answer = JSON.parse(text || "{}")
        page.problem = answer.problem || ""
        then(answer)
        page.reload()
    }

    // A record's form: one there (`id`), or a new one of `kind`; `visit`, the appointment it is
    // written about: its day, its hour and its ties given.
    function openRow(client, kind, id, visit) {
        rowDialog.begin({ client: client, kind: kind, id: id || "", visit: visit || null })
    }
    function openNote(client, id, folder) {
        noteDialog.begin({ client: client, id: id || "", folder: folder || "", folders: page.file ? page.file.folders || [] : [] })
    }
    // What a search found: the client's page, and the note or the record that holds the words.
    function openFound(row) {
        page.open(row.client)
        if (row.opens === "row")
            page.openRow(row.client, row.kind, row.id, null)
        else if (row.opens === "note")
            page.openNote(row.client, row.id, "")
    }
    // The session of an appointment: its record when one is written already, else a new one.
    function openSession(visit) {
        const at = (visit.row || "").split("/")
        if (at.length === 2)
            page.openRow(visit.client, at[0], at[1], null)
        else
            page.openRow(visit.client, page.file.session_kind, "", visit)
    }

    // A client's menu: what is rarely done.
    function archive(on) {
        page.act("archive", { client: page.openId, on: on })
    }
    // Erasing asks first, by name, saying what goes and what stays; nothing undoes it.
    function askErase() {
        page.act("erase-asks", { client: page.openId }, answer => {
            if (answer.problem !== "")
                return
            eraseAsk.client = answer.id
            eraseAsk.ask(page.sioul.textWith("clients-erase-title", "name", answer.name), answer.says, page.sioul.text("clients-erase-do"))
        })
    }

    // « Same client as… »: the other chosen among the clients kept here, then asked first, by both
    // names; joined, the page shows the one kept, whichever it is.
    function pickSame() {
        const others = (page.shown.clients || []).concat(page.shown.archived || []).filter(c => !c.card && c.id !== page.openId)
        joinDialog.client = page.openId
        joinDialog.clientName = page.file ? page.file.name : ""
        joinDialog.begin(page.sioul.textWith("clients-join-who", "name", joinDialog.clientName), others)
    }
    function askJoin(client, name, other) {
        joinAsk.client = client
        joinAsk.other = other.id
        joinAsk.ask(page.sioul.textArgs("clients-join-title", JSON.stringify({ name: name, other: other.name })), page.sioul.text("clients-join-says"), page.sioul.text("clients-join-do"))
    }

    onVisibleChanged: {
        if (page.visible)
            page.reload()
        // Another page chosen before the file was read: its part never opens over that one.
        else
            page.partAsked = ""
    }
    Component.onCompleted: page.reload()

    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            page.heard(token, answer)
        }
        function onClientsChanged() {
            if (page.visible)
                page.reload()
        }
        function onLinksChanged() {
            if (page.visible)
                page.reload()
        }
        function onInvoicesChanged() {
            if (page.visible)
                page.reload()
        }
    }

    ConfirmDialog {
        id: eraseAsk

        property string client: ""

        sioul: page.sioul
        theme: page.theme
        onConfirmed: page.act("erase", { client: eraseAsk.client }, answer => {
            if (answer.problem === "" && page.openId === eraseAsk.client)
                page.back()
        })
    }
    ConfirmDialog {
        id: joinAsk

        property string client: ""
        property string other: ""

        sioul: page.sioul
        theme: page.theme
        onConfirmed: page.act("join", { client: joinAsk.client, other: joinAsk.other }, answer => {
            if (answer.problem !== "")
                return
            page.sioul.status = page.sioul.text("clients-said-joined")
            if (page.openId === joinAsk.client || page.openId === joinAsk.other)
                page.open(answer.id)
        })
    }
    FileDialog {
        id: attachPicker

        objectName: "clientsAttachPicker"

        property string client: ""
        // Who asked for them, told the answer; null the page itself.
        property var then: null

        title: page.sioul.text("clients-attach-title")
        fileMode: FileDialog.OpenFiles
        onAccepted: page.act("attach", { client: attachPicker.client, folder: "", files: Array.from(attachPicker.selectedFiles, f => f.toString()) }, attachPicker.then)
    }
    // Files of this device's added to the open client's file, or to `client`'s for a record's form,
    // which `then` tells of them.
    function attach(client, then) {
        attachPicker.client = client || page.openId
        attachPicker.then = then || null
        attachPicker.open()
    }
    FileDialog {
        id: savePicker

        property var asked: ({})

        title: page.sioul.text("ui-save-as")
        fileMode: FileDialog.SaveFile
        onAccepted: page.act("save-as", Object.assign({ to: savePicker.selectedFile.toString() }, savePicker.asked), answer => {
            if (answer.problem === "")
                page.sioul.status = page.sioul.textWith("ui-saved", "path", answer.said || "")
        })
    }
    function saveFile(id, name) {
        savePicker.asked = { client: page.openId, id: id }
        savePicker.selectedFile = savePicker.currentFolder + "/" + encodeURIComponent(name)
        savePicker.open()
    }
    function openFile(id, client) {
        page.act("open", { client: client || page.openId, id: id }, answer => {
            if (answer.problem === "" && (answer.url || "") !== "")
                Qt.openUrlExternally(answer.url)
        })
    }
    // « Exporter pour… »: the whole file in clear in a folder of yours (a computer's; a phone gives no folder).
    FolderDialog {
        id: exportPicker

        property string client: ""

        title: page.sioul.text("clients-export-title")
        onAccepted: page.act("export", { client: exportPicker.client, folder: exportPicker.selectedFolder.toString() }, answer => {
            if (answer.problem === "")
                page.sioul.status = answer.said || ""
        })
    }

    ClientRowDialog {
        id: rowDialog

        page: page
        sioul: page.sioul
        theme: page.theme
    }
    ClientNoteDialog {
        id: noteDialog

        page: page
        sioul: page.sioul
        theme: page.theme
    }
    ClientPicker {
        id: joinDialog

        property string client: ""
        property string clientName: ""

        sioul: page.sioul
        theme: page.theme
        onChosen: other => page.askJoin(joinDialog.client, joinDialog.clientName, other)
    }
    ClientTemplates {
        id: templates

        page: page
        sioul: page.sioul
        theme: page.theme
    }
    // Every form closed as Esc does (main.qml's step list « clients »).
    function closeForms() {
        rowDialog.close()
        noteDialog.close()
        templates.close()
        joinDialog.close()
        joinAsk.close()
        eraseAsk.close()
    }
    function openTemplates() {
        templates.begin()
    }

    SioulMenu {
        id: clientMenu

        MenuItem {
            text: page.file && page.file.archived ? page.sioul.text("clients-unarchive") : page.sioul.text("ui-archive")
            onTriggered: page.archive(!page.file.archived)
        }
        MenuItem {
            visible: Qt.platform.os !== "android"
            height: visible ? implicitHeight : 0
            text: page.sioul.text("clients-export")
            onTriggered: {
                exportPicker.client = page.openId
                exportPicker.open()
            }
        }
        MenuItem {
            objectName: "clientSame"
            text: page.sioul.text("clients-join")
            onTriggered: page.pickSame()
        }
        MenuItem {
            text: page.sioul.text("clients-erase")
            onTriggered: page.askErase()
        }
    }

    ListPlace {
        id: listPlace

        view: scroll
    }
    ListPlace {
        id: detailPlace

        view: detail
    }

    // A client's line: its name, what is said under it, one press opens it.
    component ClientLine: ItemDelegate {
        id: line

        property string name: ""
        property string says: ""
        property bool faint: false
        property string clientId: ""

        Layout.fillWidth: true
        padding: 8
        highlighted: line.clientId !== "" && page.openId === line.clientId
        Accessible.name: [line.name, line.says].filter(t => t !== "").join(", ")
        background: Rectangle {
            color: line.highlighted || line.hovered ? page.theme.surface : "transparent"
            radius: page.theme.radius
            border.color: line.visualFocus ? page.theme.focus : line.highlighted ? page.theme.line : "transparent"
        }
        contentItem: ColumnLayout {
            spacing: 0

            Label {
                Layout.fillWidth: true
                text: line.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: line.faint ? page.theme.muted : page.theme.text
            }
            Label {
                visible: line.says !== ""
                Layout.fillWidth: true
                text: line.says
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 12
                color: page.theme.muted
            }
        }
    }

    // An appointment with a client: its hour and its title, and « Avec … ? » when the title alone names them.
    component VisitLine: ColumnLayout {
        id: visit

        required property var modelData

        Layout.fillWidth: true
        spacing: 0

        ClientLine {
            objectName: "clientsVisit"
            name: visit.modelData.name
            clientId: visit.modelData.offered ? "" : visit.modelData.client
            says: [visit.modelData.time, visit.modelData.title].filter(t => t !== "").join("  ·  ")
            onClicked: page.open(visit.modelData.client)
        }
        Button {
            objectName: "clientsVisitTie"
            visible: visit.modelData.offered === true
            flat: true
            text: page.theme.plain(page.sioul.textWith("clients-visit-with", "name", visit.modelData.name))
            onClicked: page.act("tie", { client: visit.modelData.client, uri: visit.modelData.uri, title: visit.modelData.title, start: visit.modelData.start })
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        ColumnLayout {
            visible: !(page.window.compact && page.openId !== "")
            Layout.fillHeight: true
            Layout.fillWidth: page.window.compact || page.openId === ""
            Layout.preferredWidth: 320
            // Alone, the head stands over its list, both in the page's column (PageColumn.qml).
            Layout.maximumWidth: page.window.compact || page.openId !== "" ? Number.POSITIVE_INFINITY : page.theme.readable
            Layout.alignment: Qt.AlignHCenter
            spacing: 8

            ViewHead {
                id: head

                objectName: "clientsHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "client-files#in-short"
                manualAbout: page.called
                tools: page.tab === "all"
                searchText: page.query
                onSearched: words => page.search(words)
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                tabs: Tabs {
                    objectName: "clientsTabs"
                    theme: page.theme
                    name: page.called
                    model: [{ id: "today", text: page.sioul.text("clients-tab-today") }, { id: "all", text: page.sioul.text("clients-tab-all") }].concat(page.shown.counts === true || page.tab === "count" ? [{ id: "count", text: page.sioul.text("clients-tab-count") }] : [])
                    current: page.tab
                    onChosen: id => page.tab = id
                }
                settings: SettingsButton {
                    id: clientsSettings

                    sioul: page.sioul
                    theme: page.theme
                    view: "clients"
                }
            }

            Label {
                objectName: "clientsProblem"
                visible: text !== ""
                Layout.fillWidth: true
                text: page.problemSaid
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }
            // Clients whose record does not open: said, never left out in silence.
            Label {
                objectName: "clientsUnread"
                visible: text !== ""
                Layout.fillWidth: true
                text: page.shown.unread || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }

            // Once a year, at the head: how many files are past the time set in ⚙. Nothing goes by itself.
            ColumnLayout {
                objectName: "clientsOverWord"
                visible: page.shown.over_word === true
                Layout.fillWidth: true
                spacing: 4

                Label {
                    objectName: "clientsOverSaid"
                    Layout.fillWidth: true
                    text: page.shown.over || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: page.theme.gap

                    Button {
                        objectName: "clientsOverShow"
                        text: page.sioul.text("clients-over-show")
                        onClicked: {
                            page.query = ""
                            page.tab = "all"
                            page.archivedShown = true
                            page.act("over-seen", {})
                        }
                    }
                    Button {
                        objectName: "clientsOverSeen"
                        flat: true
                        text: page.sioul.text("ui-ok")
                        onClicked: page.act("over-seen", {})
                    }
                }
            }

            ScrollView {
                id: scroll

                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                PageColumn {
                    theme: page.theme
                    room: scroll.availableWidth
                    spacing: 4

                    // « Aujourd'hui »
                    ColumnLayout {
                        visible: page.tab === "today"
                        Layout.fillWidth: true
                        spacing: 4

                        Label {
                            objectName: "clientsNoVisit"
                            visible: (page.shown.visits || []).length === 0 && (page.listsWhole || page.shown.state === "none")
                            Layout.fillWidth: true
                            text: page.shown.state === "none" ? page.sioul.text("clients-no-store") : page.sioul.text("clients-today-none")
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        DetailHead {
                            visible: page.visitsNow.length > 0
                            theme: page.theme
                            text: page.sioul.text("clients-tab-today")
                        }
                        Repeater {
                            model: page.visitsNow

                            delegate: VisitLine {}
                        }
                        DetailHead {
                            visible: page.visitsThen.length > 0
                            theme: page.theme
                            text: page.sioul.text("clients-tomorrow")
                        }
                        Repeater {
                            model: page.visitsThen

                            delegate: VisitLine {}
                        }
                    }

                    // « Compter »: once a kind of record is there.
                    ClientsCount {
                        id: countView

                        objectName: "clientsCount"
                        visible: page.tab === "count"
                        active: page.tab === "count" && page.visible
                        Layout.fillWidth: true
                        page: page
                        sioul: page.sioul
                        theme: page.theme
                    }

                    // « Tous », and what the words typed were found in.
                    ColumnLayout {
                        visible: page.tab === "all" && !page.searching
                        Layout.fillWidth: true
                        spacing: 0

                        Label {
                            objectName: "clientsNone"
                            visible: page.viewAsk.known && page.listsWhole && (page.shown.clients || []).length === 0
                            Layout.fillWidth: true
                            text: page.sioul.text("clients-none")
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        Repeater {
                            model: page.shown.clients || []

                            delegate: ClientLine {
                                required property var modelData

                                objectName: "clientsRow"
                                name: modelData.name
                                says: modelData.line || ""
                                clientId: modelData.id
                                onClicked: page.open(modelData.id)
                            }
                        }
                        // The keeping time set in ⚙, once over for some of them: said, never acted on.
                        Label {
                            objectName: "clientsOver"
                            visible: text !== "" && page.shown.over_word !== true
                            Layout.fillWidth: true
                            Layout.topMargin: 8
                            text: page.shown.over || ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        Fold {
                            objectName: "clientsArchived"
                            visible: (page.shown.archived || []).length > 0
                            Layout.fillWidth: true
                            theme: page.theme
                            title: page.sioul.text("clients-archived")
                            controlled: true
                            open: page.archivedShown
                            onToggled: open => page.archivedShown = open

                            ColumnLayout {
                                spacing: 0

                                Repeater {
                                    model: page.shown.archived || []

                                    delegate: ClientLine {
                                        required property var modelData

                                        name: modelData.name
                                        says: modelData.line || ""
                                        faint: true
                                        clientId: modelData.id
                                        onClicked: page.open(modelData.id)
                                    }
                                }
                            }
                        }
                    }
                    ColumnLayout {
                        visible: page.searching
                        Layout.fillWidth: true
                        spacing: 0

                        Label {
                            objectName: "clientsNoneFound"
                            visible: page.found !== null && page.found.found.length === 0
                            Layout.fillWidth: true
                            text: page.found !== null && page.found.problem !== "" ? page.found.problem : page.sioul.text("clients-none-found")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        // A file with a part that does not open: the search said what it could read.
                        Label {
                            visible: page.found !== null && page.found.damaged > 0
                            Layout.fillWidth: true
                            text: page.sioul.text("clients-found-damaged")
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        Repeater {
                            model: page.searching && page.found !== null ? page.found.found : []

                            delegate: ClientLine {
                                required property var modelData

                                objectName: "clientsFound"
                                name: [modelData.name, modelData.place].filter(t => (t || "") !== "").join("  ·  ")
                                says: modelData.line || ""
                                clientId: modelData.client
                                onClicked: page.openFound(modelData)
                            }
                        }
                    }
                }
            }
        }

        // The one open: its name and its own acts fixed at the top, its page scrolling.
        ColumnLayout {
            visible: page.openId !== ""
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            // On a phone the lists, and what they say, are not shown beside it.
            Label {
                objectName: "clientProblem"
                visible: page.window.compact && text !== ""
                Layout.fillWidth: true
                text: page.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }
            RowLayout {
                visible: page.file !== null
                Layout.fillWidth: true

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    spacing: 2

                    Label {
                        objectName: "clientName"
                        Layout.fillWidth: true
                        text: page.file ? page.file.name : ""
                        textFormat: Text.PlainText
                        font.pixelSize: 22
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                    Label {
                        objectName: "clientLine"
                        visible: text !== ""
                        Layout.fillWidth: true
                        text: page.file ? [page.file.archived ? page.sioul.text("clients-is-archived") : "", page.file.line].filter(t => t !== "").join("  ·  ") : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }
                }
                Button {
                    objectName: "clientEdit"
                    flat: true
                    text: page.sioul.text("ui-edit")
                    icon.name: "document-edit"
                    icon.color: page.theme.text
                    onClicked: page.window.openCard({ kind: "client", itemId: page.openId, title: page.file ? page.file.name : "" })
                }
                ToolButton {
                    id: clientMore

                    objectName: "clientMenu"
                    icon.name: "overflow-menu"
                    icon.color: page.theme.text
                    Accessible.name: page.sioul.text("ui-more")
                    onClicked: clientMenu.popup(clientMore, 0, clientMore.height)
                }
            }
            ScrollView {
                id: detail

                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ClientFile {
                    id: fileView

                    width: detail.availableWidth
                    visible: page.file !== null
                    page: page
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    file: page.file || ({})
                }
            }
        }
    }
}
