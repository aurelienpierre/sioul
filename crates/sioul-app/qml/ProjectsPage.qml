// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Projects, the umbrella over everything else. On the left, each
// with its open tasks and the time left to bill, under the views' one head
// (ViewHead.qml: Chercher, État, Domaine, the order): every area at any hour
// until you tick others (AreaDrop.qml, docs/areas.md); on the right, the one open:
// what is coming, then what happened, on one line of time; its tasks one
// click away as a board, a list or a calendar; its time and its invoices;
// its client's profile (changed on the client's side card). "Make the invoice" opens
// the draft of its unbilled time in Money ▸ Invoices' editor. The list shows
// the current projects (open and waiting); closed and archived ones one
// choice away, and every project by the search, whatever its state. A
// project is closed, archived or reopened from its page or its row's menu
// (⋮, a right click, a long press on a phone): ProjectCloseDialog.qml asks
// once, with Undo in the status line. An archived one shows read-only.
// At the top of a project's page, "Where things stand" (B48): what should be
// true when it is done, the one next step, one thing it waits for, the next
// date set from outside and its main note or file, made from what is there.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: page

    required property var sioul
    // The optional features' parts of this page switched off (Settings ▸ Features,
    // docs/features.md: `hidden.parts`): Clients' and Invoices'. It fails open: only a part
    // listed is hidden.
    readonly property var partsOff: {
        try {
            const hidden = JSON.parse(page.sioul.features || "{}").hidden
            return hidden && Array.isArray(hidden.parts) ? hidden.parts : []
        } catch (e) {
            return []
        }
    }
    readonly property bool clientsShown: page.partsOff.indexOf("clients") < 0
    readonly property bool invoicesShown: page.partsOff.indexOf("invoices") < 0
    required property var theme
    required property var window

    // Every project, in the list's order, each with whether the filter shows it (`shown`).
    property var rows: []
    // Which projects the list shows, ticked together in État: "current" (open and waiting),
    // "closed", "archived"; kept on this device (`viewdisplay`, "projects").
    property var views: ["current"]
    // The first of them, for what is said when none shows.
    readonly property string view: page.views.length > 0 ? page.views[0] : "current"
    // The order: "own" (your order, `projects.rs`), "name", "area", "created", "changed"; reversed or not.
    property string sortBy: "own"
    property bool reversed: false
    // « Selon vos heures » ticked in Domaine.
    property bool hours: false
    // Words typed in the search: the projects they name among those the filters show.
    property string query: ""
    readonly property var listed: page.sorted(page.rows.filter(r => page.views.indexOf(page.viewOf(r)) >= 0 && (page.viewOf(r) !== "current" || r.shown === true) && (page.query.trim() === "" || page.named(r))))
    // The project open: archived, it shows as it was, read-only.
    readonly property bool archived: page.shown !== null && page.shown.state === "archived"

    // The rows in the order chosen in the head's sort.
    function sorted(rows) {
        const out = rows.slice()
        if (page.sortBy === "name")
            out.sort((a, b) => a.title.localeCompare(b.title))
        else if (page.sortBy === "area")
            out.sort((a, b) => (a.area || "~").localeCompare(b.area || "~") || a.title.localeCompare(b.title))
        else if (page.sortBy === "created" || page.sortBy === "changed") {
            // The newest first; a project whose record says no date last, whichever the direction.
            const dated = out.filter(r => (r[page.sortBy] || "") !== "")
            const undated = out.filter(r => (r[page.sortBy] || "") === "")
            dated.sort((a, b) => b[page.sortBy].localeCompare(a[page.sortBy]))
            if (page.reversed)
                dated.reverse()
            return dated.concat(undated)
        }
        if (page.reversed)
            out.reverse()
        return out
    }

    // What the head shows, as this device kept it (`viewdisplay`): read again when told.
    function readDisplay() {
        const kept = JSON.parse(page.sioul.viewDisplay("projects") || "{}")
        page.views = kept.states && kept.states.length > 0 ? kept.states : ["current"]
        page.sortBy = kept.sort || "own"
        page.reversed = kept.reverse === true
        page.hours = kept.hours === true
    }

    // What the head shows, kept on this device (one shape for every view).
    function keepDisplay() {
        page.sioul.setViewDisplay("projects", JSON.stringify({ states: page.views.length === 1 && page.views[0] === "current" ? null : page.views, sort: page.sortBy === "own" ? "" : page.sortBy, reverse: page.reversed, hours: page.hours }))
    }

    Connections {
        target: page.sioul

        function onViewDisplaysChanged() {
            const before = page.hours
            page.readDisplay()
            if (before !== page.hours)
                page.reload()
        }
    }


    // The view a row belongs to: "current" for open and waiting (and a row that says nothing), else its state.
    function viewOf(row) {
        const state = row.state || "open"
        return state === "open" || state === "waiting" ? "current" : state
    }

    // Whether the search's words are all in its name or its client, case and accents aside.
    function named(row) {
        const fold = text => (text || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase()
        const words = fold(page.query).split(/\s+/).filter(w => w !== "")
        const text = fold(row.title + " " + (row.client || ""))
        return words.every(w => text.indexOf(w) >= 0)
    }

    // A project closed or archived (`target` "closed", "archived"): asked once (ProjectCloseDialog.qml);
    // reopened at once ("open"). Undo in the status line either way.
    function setState(row, target) {
        if (target === "open") {
            const answer = JSON.parse(page.sioul.setProjectState(row.id, "open", "") || "{}")
            page.problem = answer.error || ""
            page.reload()
            return
        }
        closeDialog.now().ask(row, target)
    }

    // A row's menu, at the ⋮, a right click or a long press.
    function menuOf(row) {
        rowMenu.row = row
        rowMenu.popup()
    }
    // The filter by area as Rust says it (`areafilter::Shown`); kept on this device
    // with Time's, in projects-view.toml.
    property var filter: null
    // The mail that belongs to the one open: its routes, folded until asked.
    property bool routesShown: false
    property var routes: []
    property string openId: ""
    // On a phone, the project open takes the page; Back closes it (main.qml).
    readonly property bool canGoBack: page.openId !== ""
    // The guide's section about what is open, for the window's bar's « ? » on a phone; the page's own while empty.
    readonly property string barManual: page.openId !== "" ? "projects#a-projects-page" : ""
    function back() {
        page.openId = ""
    }
    // Let go after a while unseen (PageKeeper.qml): made again with the project that was open and
    // the places in the list and on the project's page, held in the keeper's memory (never written).
    function keptState() {
        return { open: page.openId, list: listScroll.place(), detail: page.openId !== "" ? detailScroll.place() : 0 }
    }
    function restoreState(state) {
        if (!state)
            return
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
        view: list
    }
    KeptScroll {
        id: detailScroll

        sioul: page.sioul
        writes: false
        view: detail
    }
    property var shown: null
    // Where things stand, on its page (`projectview::Standing`); null until Rust says it.
    readonly property var standing: page.shown !== null && page.shown.standing ? page.shown.standing : null
    // Its other notes and files, folded until asked.
    property bool othersShown: false
    property string problem: ""
    // The client's profile of the project open, for work for a client: {exists, summary, …}; null for none.
    property var profile: null

    // Asked of Rust, made off the window's thread (it may read every store:
    // minutes on a slow computer, 8 December 2026): `projectsView` brings it,
    // and the page shows what it had until then.
    function reload() {
        page.sioul.showProjectsPage(page.openId)
    }

    // The page as Rust made it last: {open, rows, filter, shown, routes, profile}.
    // An answer made for another project than the one open now changes only the list.
    function showView(text) {
        const got = JSON.parse(text || "{}")
        if (got.rows === undefined)
            return
        page.rows = got.rows || []
        page.filter = got.filter || null
        if ((got.open || "") !== page.openId)
            return
        page.shown = page.openId !== "" ? (got.shown || null) : null
        page.routes = page.openId !== "" ? (got.routes || []) : []
        page.profile = page.shown !== null && page.shown.for_client && page.shown.client !== "" ? (got.profile || null) : null
    }

    // A setting of the project's own (its routes, whether AI agents may read it), saved at once.
    // `shown`: the routes the row showed: the change is set over the file as it is now.
    // Written by the settings' writer: read again once written, or its problem said.
    function saveRoutes(key, value, shown) {
        page.problem = page.sioul.changeSetting(key, JSON.stringify(shown), JSON.stringify(value))
    }

    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            if (!key.startsWith("project."))
                return
            if (problem !== "")
                page.problem = problem
            page.reload()
        }
    }

    function open(id) {
        // Another project's page is never shown under this one's name while its own is made.
        if (id !== page.openId) {
            page.shown = null
            page.routes = []
            page.profile = null
        }
        page.openId = id
        page.problem = ""
        // The page Rust made last, when it is this project's: shown at once. Asked again, Rust
        // may make the very same text, and its setter then says nothing (review of 0.2.6:
        // the same project opened again after Back stayed empty).
        page.showView(page.sioul.projectsView)
        page.reload()
    }

    // A new project: its side card where you are (side cards, step 4), the page as it is;
    // from Add… (`fill`), its title and its tie.
    function startNew(fill) {
        page.window.openCard({ kind: "project", making: true, fill: fill || ({}) })
    }

    // A thing "Where things stand" names: a task, an event or a note opened where Sioul shows
    // it; another file or a folder by the system; one not found here, nothing.
    function openNamed(named) {
        if (!named || named.kind === "" || named.kind === "missing")
            return
        if (named.kind === "file" || named.kind === "folder") {
            const url = page.theme.fileUrl(named.key)
            page.window.openFile(named.kind === "folder" && !url.endsWith("/") ? url + "/" : url)
            return
        }
        page.window.openThing({ uri: named.uri, kind: named.kind, key: named.key, title: named.title })
    }

    // The open project's side card (its Edit button), beside the page: each field changed
    // there, with « Annuler »; none open, a new one's.
    function editOpen() {
        if (page.openId === "")
            page.startNew(null)
        else
            page.window.openCard({ kind: "project", itemId: page.openId, title: page.shown ? page.shown.title || "" : "" })
    }

    // Every area ticked, whatever the hour (the window's pictures): what the
    // projects' filter keeps until the hours change, as a tick of yours.
    function showAll() {
        page.sioul.tickProjectAreas("work+admin+household+leisure")
        page.reload()
    }

    // The first the list shows, else the first of all (the window's pictures).
    function openFirst() {
        const first = page.listed.length > 0 ? page.listed[0] : page.rows[0]
        if (first)
            page.open(first.id)
    }

    // The draft of the hours not billed yet (the project's draft, the time
    // since added, never time a draft holds or you took out), in the editor;
    // what was added said in the status line.
    function makeInvoice() {
        const made = JSON.parse(page.sioul.makeInvoice(page.openId) || "{}")
        if (made.error) {
            page.problem = made.error
            return
        }
        page.window.openInvoiceDraft(made.draft)
        if (made.said)
            page.sioul.status = made.said
    }

    // An issued invoice's file comes as it was kept, copied by the core: never
    // printed again. Only an invoice from before November 2026, which kept
    // none, is printed from its page, as it always was.
    // One marked for health while where such invoices go is not said yet: nothing
    // copied, asked once (CareFolderAsk.qml), then printed again; said to go nowhere,
    // shown from Sioul alone, no « written into » said.
    function printInvoice(made) {
        if (made.ask === "care-folder") {
            careAsk.begin(made.number)
            return
        }
        const failed = made.html ? pdf.write(made.html, made.pdf) : ""
        if (failed !== "") {
            page.problem = page.sioul.textWith("invoice-not-written", "path", failed)
            return
        }
        // Where it is, and what the issue found to say (the checks' notes, a
        // copy that could not be written): the status line.
        const said = []
        if (made.pdf && !made.shown)
            said.push(page.sioul.textWith("invoice-written", "path", made.pdf))
        if (made.said)
            said.push(made.said)
        page.sioul.status = said.join(" ")
        // Shown in your PDF reader, except while the window takes its own pictures.
        if (made.pdf && page.sioul.grabFolder() === "")
            Qt.openUrlExternally(page.theme.fileUrl(made.pdf))
    }

    onVisibleChanged: {
        if (page.visible)
            page.reload()
    }
    Component.onCompleted: {
        // What the head shows, as this device kept it (read off the window's thread, then told).
        page.sioul.reloadViewDisplays()
        page.showView(page.sioul.projectsView)
        page.reload()
    }

    // The time changed (work's hours over, a meal, the night): the filter's ticks follow.
    Connections {
        target: page.window

        function onMomentChanged() {
            if (page.visible)
                page.reload()
        }
    }

    Connections {
        target: page.sioul

        // Only while shown, as the others: a hidden page reads again when it shows.
        function onLinksChanged() {
            if (page.visible)
                page.reload()
        }

        function onProjectsViewChanged() {
            page.showView(page.sioul.projectsView)
        }

        function onTasksChanged() {
            if (page.visible)
                page.reload()
        }

        // A project made, changed or gone, here or elsewhere.
        function onProjectsChanged() {
            if (page.visible)
                page.reload()
        }

        // Its papers, its letters and its supplies, here or elsewhere.
        function onPapersChanged() {
            if (page.visible)
                page.reload()
        }

        function onLettersChanged() {
            if (page.visible)
                page.reload()
        }

        function onSuppliesChanged() {
            if (page.visible)
                page.reload()
        }

        // Its drafts and invoices, here or elsewhere.
        function onInvoicesChanged() {
            if (page.visible)
                page.reload()
        }
    }

    PdfWriter {
        id: pdf
    }

    // An invoice's kept file read and copied off the window's thread (`actOff` "invoice-again").
    readonly property ActsOff actsOff: ActsOff {
        sioul: page.sioul
    }
    function printAgain(number) {
        page.actsOff.act("invoice-again", { number: number }, () => page.sioul.invoiceAgain(number), again => {
            const problem = again.error || again.problem || ""
            if (problem !== "")
                page.problem = problem
            else
                page.printInvoice(again)
        })
    }

    CareFolderAsk {
        id: careAsk

        sioul: page.sioul
        theme: page.theme
        onAnswered: number => page.printAgain(number)
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // Every project; the whole page until one is open (its names whole, rather than cut
        // beside an empty pane), then its left part, and on a phone the open one alone.
        ColumnLayout {
            visible: !(page.window.compact && page.openId !== "")
            Layout.fillHeight: true
            Layout.fillWidth: page.window.compact || page.openId === ""
            Layout.preferredWidth: 300
            spacing: 8

            // The one head (ViewHead.qml): Chercher, État, Domaine, the order. No title (the
            // rail names the page) and no "new" button (« Nouveau » makes a project).
            ViewHead {
                id: head

                objectName: "projectsHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "projects#in-short"
                manualAbout: page.sioul.text("ui-projects")
                searchText: page.query
                filtersSet: (stateDrop.isSet ? 1 : 0) + (areaDrop.isSet ? 1 : 0)
                onSearched: words => page.query = words
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: {
                    page.views = ["current"]
                    page.hours = false
                    page.keepDisplay()
                    page.sioul.tickProjectAreas("work+admin+household+leisure")
                    page.reload()
                }

                sort: SortDrop {
                    sioul: page.sioul
                    theme: page.theme
                    options: [{ id: "own", text: page.sioul.text("view-sort-own") }, { id: "name", text: page.sioul.text("view-sort-name") }, { id: "area", text: page.sioul.text("view-sort-area") }, { id: "created", text: page.sioul.text("view-sort-created") }, { id: "changed", text: page.sioul.text("view-sort-changed") }]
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
                    id: stateDrop

                    sioul: page.sioul
                    theme: page.theme
                    kind: "state"
                    name: page.sioul.text("view-filter-state")
                    alwaysValue: true
                    options: ["current", "closed", "archived"].map(v => ({ id: v, text: page.sioul.text("projects-show-" + v) }))
                    chosen: page.views
                    usual: ["current"]
                    onPicked: ids => {
                        page.views = ids
                        page.keepDisplay()
                    }
                }
                // What shows: every area until you tick others, at any hour (docs/areas.md).
                AreaDrop {
                    id: areaDrop

                    objectName: "projectAreas"
                    sioul: page.sioul
                    theme: page.theme
                    shown: page.filter
                    hours: page.hours
                    onTicked: areas => {
                        page.sioul.tickProjectAreas(areas)
                        page.reload()
                    }
                    onHoursTicked: on => {
                        page.hours = on
                        page.keepDisplay()
                    }
                }
            }
            Label {
                visible: page.rows.length === 0
                Layout.fillWidth: true
                text: page.sioul.text("project-none")
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
            // Projects there are, none for what is ticked, in this view or for these words: said.
            Label {
                objectName: "projectsNoneTicked"
                visible: page.rows.length > 0 && page.listed.length === 0
                Layout.fillWidth: true
                text: page.query.trim() !== "" ? page.sioul.text("projects-none-found") : page.view === "closed" ? page.sioul.text("projects-none-closed") : page.view === "archived" ? page.sioul.text("projects-none-archived") : page.sioul.text("projects-none-ticked")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
            // Words that find nothing in the states shown: one flat line to look in every state.
            Button {
                objectName: "projectsSearchAll"
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: page.rows.length > 0 && page.listed.length === 0 && page.query.trim() !== "" && page.views.length < 3
                flat: true
                text: page.sioul.text("projects-search-all")
                onClicked: {
                    page.views = ["current", "closed", "archived"]
                    page.keepDisplay()
                }
            }
            // A project added, changed or closed: the list keeps its place (ListPlace.qml).
            ListPlace {
                id: listPlace

                view: list
                source: page.listed
                key: "id"
            }
            ListView {
                id: list

                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: listPlace.rows
                ScrollBar.vertical: ScrollBar {}

                delegate: ItemDelegate {
                    id: row

                    required property var modelData

                    readonly property bool current: page.viewOf(row.modelData) === "current"

                    width: list.width - 12
                    padding: 8
                    highlighted: page.openId === row.modelData.id
                    onClicked: page.open(row.modelData.id)
                    // The Menu key: its menu, by the row.
                    Keys.onPressed: event => {
                        if (page.theme.menuKey(event, row))
                            page.menuOf(row.modelData)
                    }
                    // On a touch screen, its menu at a long press, where the finger is.
                    onPressAndHold: {
                        // Sioul's window keeps where the finger is (main.qml's menuAt); a bare window has no such place.
                        const window = row.Window.window
                        if (window && "menuAt" in window)
                            window["menuAt"] = row.mapToItem(null, row.pressX, row.pressY)
                        page.menuOf(row.modelData)
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // A touch has no buttons: on a touch screen, the row's long press.
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: page.menuOf(row.modelData)
                    }

                    background: Rectangle {
                        color: row.highlighted || row.hovered ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                        border.color: row.visualFocus ? page.theme.focus : row.highlighted ? page.theme.line : "transparent"
                    }

                    contentItem: RowLayout {
                        spacing: 8

                        Icon {
                            iconName: row.modelData.for_client ? "view-financial-account" : "folder-documents"
                            size: 16
                            opacity: row.current ? 1 : 0.5
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                Layout.fillWidth: true
                                text: row.modelData.title
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: row.current ? page.theme.text : page.theme.muted
                            }
                            Label {
                                Layout.fillWidth: true
                                text: [row.current ? (row.modelData.look_now ? page.sioul.text("project-row-look-now") : row.modelData.waiting ? page.sioul.text("project-status-waiting") : "") : page.sioul.text("project-status-" + row.modelData.state), row.modelData.client, row.modelData.open_tasks > 0 ? page.sioul.textArgs("project-open-tasks", JSON.stringify({ n: row.modelData.open_tasks })) : "", row.modelData.unbilled !== "" ? page.sioul.textWith("project-to-bill", "time", row.modelData.unbilled) : ""].filter(t => t !== "").join("  ·  ")
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                        }
                        // Its menu, on a phone too (a long press opens it as well).
                        ToolButton {
                            objectName: "projectRowMenu"
                            icon.name: "overflow-menu"
                            icon.color: page.theme.text
                            Accessible.name: page.sioul.text("project-menu")
                            onClicked: page.menuOf(row.modelData)
                        }
                    }
                }
            }
        }

        // The one open: its title and its own actions fixed at the top, the rest scrolling, the
        // links toolbar fixed at the bottom.
        ColumnLayout {
            visible: page.openId !== ""
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            RowLayout {
                visible: page.shown !== null
                Layout.fillWidth: true

                // Its name and its kind, wrapped in the room left beside Edit: never
                // asking their one-line width (a phone's 412 points).
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        text: page.shown ? page.shown.title : ""
                        textFormat: Text.PlainText
                        font.pixelSize: 22
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                    Label {
                        objectName: "projectHeadLine"
                        Layout.fillWidth: true
                        // Its rate as its side card says it, in its client's currency (Rust's `rate_words`).
                        text: page.shown ? [page.shown.for_client ? page.sioul.text("project-kind-project") : page.sioul.text("project-kind-own"), page.shown.client, page.shown.for_client && (page.shown.rate_words || "") !== "" ? page.sioul.textWith("project-rate", "rate", page.shown.rate_words) : "", (page.shown.state || "open") !== "open" ? page.sioul.text("project-status-" + page.shown.state) : page.standing !== null && page.standing.waiting ? page.sioul.text("project-status-waiting") : ""].filter(t => t !== "").join("  ·  ") : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }
                }
                Button {
                    objectName: "projectEdit"
                    visible: !page.archived
                    flat: true
                    text: page.sioul.text("ui-edit")
                    icon.name: "document-edit"
                    icon.color: page.theme.text
                    onClicked: page.editOpen()
                }
                // Close, archive, reopen: the same menu as its row's.
                ToolButton {
                    objectName: "projectPageMenu"
                    icon.name: "overflow-menu"
                    icon.color: page.theme.text
                    Accessible.name: page.sioul.text("project-menu")
                    onClicked: page.menuOf({ id: page.openId, title: page.shown.title, state: page.shown.state, open_tasks: page.shown.open_tasks })
                }
            }
            ScrollView {
                id: detail

                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    width: detail.availableWidth
                    spacing: 10

                    Label {
                        visible: page.shown === null
                        Layout.fillWidth: true
                        Layout.topMargin: 40
                        text: page.sioul.text("project-choose")
                        horizontalAlignment: Text.AlignHCenter
                        color: page.theme.muted
                    }

                    // Closed: no new mail comes in; archived: shown as it was, read-only, and how to change it.
                    Label {
                        objectName: "projectStateNote"
                        visible: page.shown !== null && (page.shown.state === "closed" || page.archived)
                        Layout.fillWidth: true
                        text: page.archived ? page.sioul.text("project-archived-note") : page.sioul.text("project-closed-note")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }
                    Button {
                        objectName: "projectReopen"
                        visible: page.shown !== null && page.viewOf(page.shown) !== "current"
                        text: page.sioul.text("project-reopen")
                        icon.name: "edit-undo"
                        icon.color: page.theme.text
                        onClicked: page.setState({ id: page.openId, title: page.shown.title, state: page.shown.state, open_tasks: page.shown.open_tasks }, "open")
                    }

                    // Where things stand (B48): what should be true when it is done, the one next step,
                    // one thing it waits for, the next date set from outside, its main note or file.
                    // Made from its tasks, events and the plan; only the outcome and the record are said
                    // by hand. A closed or archived project keeps its outcome and its record alone.
                    ColumnLayout {
                        objectName: "projectStanding"
                        visible: page.standing !== null
                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            Layout.topMargin: 4
                            text: page.sioul.text("project-standing")
                            font.weight: Font.DemiBold
                            color: page.theme.text
                        }
                        // What should be true when it is done: nothing when unsaid (its title says it).
                        ColumnLayout {
                            objectName: "projectOutcome"
                            visible: page.standing !== null && page.standing.outcome !== ""
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                text: page.sioul.text("project-outcome")
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            Label {
                                Layout.fillWidth: true
                                text: page.standing ? page.standing.outcome : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: page.theme.text
                            }
                        }
                        // The one next step: the first of its tasks the plan offers now; none said while it
                        // has no step at all (a page shows what a thing has, never an empty field: Add…
                        // makes one).
                        ColumnLayout {
                            objectName: "projectNext"
                            visible: page.standing !== null && page.viewOf(page.shown) === "current" && (page.standing.next !== null || (page.shown !== null && page.shown.open_tasks > 0))
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                text: page.sioul.text("project-next")
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            ItemDelegate {
                                objectName: "projectNextStep"
                                visible: page.standing !== null && page.standing.next !== null
                                Layout.fillWidth: true
                                padding: 2
                                onClicked: page.openNamed(page.standing.next)

                                contentItem: Label {
                                    text: page.standing && page.standing.next ? page.standing.next.title : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.accent
                                }
                            }
                            Label {
                                objectName: "projectNextNone"
                                visible: page.standing !== null && page.standing.next === null
                                Layout.fillWidth: true
                                text: page.sioul.text("project-next-none")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: page.theme.muted
                            }
                        }
                        // One thing it waits for: a task that waits, else what was said by hand.
                        ColumnLayout {
                            objectName: "projectBlocker"
                            visible: page.standing !== null && page.standing.blocker !== null && page.viewOf(page.shown) === "current"
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                text: page.sioul.text("project-blocker")
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            ItemDelegate {
                                Layout.fillWidth: true
                                padding: 2
                                enabled: page.standing !== null && page.standing.blocker !== null && page.standing.blocker.kind !== ""
                                onClicked: page.openNamed(page.standing.blocker)

                                contentItem: Label {
                                    objectName: "projectBlockerText"
                                    text: page.standing && page.standing.blocker ? [page.standing.blocker.title, page.standing.blocker.detail].filter(t => t !== "").join("  ·  ") : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.text
                                }
                            }
                        }
                        // The next date set from outside: a date asked of one of its tasks, one of its events.
                        ColumnLayout {
                            objectName: "projectNextDate"
                            visible: page.standing !== null && page.standing.next_date !== null && page.viewOf(page.shown) === "current"
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                text: page.sioul.text("project-next-date")
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            ItemDelegate {
                                Layout.fillWidth: true
                                padding: 2
                                onClicked: page.openNamed(page.standing.next_date)

                                contentItem: Label {
                                    text: page.standing && page.standing.next_date ? [page.standing.next_date.date, page.standing.next_date.title, page.standing.next_date.detail].filter(t => t !== "").join("  ·  ") : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.text
                                }
                            }
                        }
                        // Its main note or file, first: opened where Sioul shows it, or by the system; nothing
                        // while it has none (its form names one).
                        ColumnLayout {
                            objectName: "projectRecordBlock"
                            visible: page.standing !== null && page.standing.record !== null
                            Layout.fillWidth: true
                            spacing: 2

                            Label {
                                text: page.sioul.text("project-record")
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            Button {
                                objectName: "projectRecord"
                                visible: page.standing !== null && page.standing.record !== null
                                Layout.fillWidth: true
                                Layout.maximumWidth: 420
                                enabled: page.standing !== null && page.standing.record !== null && page.standing.record.kind !== "missing"
                                text: page.standing && page.standing.record ? page.theme.plain(page.standing.record.title) : ""
                                icon.name: page.standing && page.standing.record && page.standing.record.kind === "folder" ? "folder" : "document-open"
                                icon.color: page.theme.text
                                onClicked: page.openNamed(page.standing.record)
                            }
                            Label {
                                objectName: "projectRecordSaid"
                                visible: page.standing !== null && page.standing.record !== null && page.standing.record.detail !== ""
                                Layout.fillWidth: true
                                text: page.standing === null || page.standing.record === null ? "" : page.standing.record.detail
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                        }
                        // Its other notes and files: the files its record names, the notes tied to it.
                        BareButton {
                            objectName: "projectOthersFold"
                            Layout.fillWidth: true
                            Layout.maximumWidth: implicitWidth
                            visible: page.standing !== null && page.standing.others.length > 0
                            flat: true
                            text: (page.othersShown ? "▾  " : "▸  ") + page.sioul.text("project-others") + " (" + (page.standing ? page.standing.others.length : 0) + ")"
                            onClicked: page.othersShown = !page.othersShown
                        }
                        Repeater {
                            model: page.othersShown && page.standing ? page.standing.others : []

                            delegate: ItemDelegate {
                                id: other

                                required property var modelData

                                objectName: "projectOther"
                                Layout.fillWidth: true
                                padding: 2
                                enabled: other.modelData.kind !== "missing"
                                onClicked: page.openNamed(other.modelData)

                                contentItem: Label {
                                    text: [other.modelData.title, other.modelData.detail].filter(t => t !== "").join("  ·  ")
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: other.enabled ? page.theme.text : page.theme.muted
                                }
                            }
                        }
                    }

                    // Its tasks, its time, its invoice: one click each.
                    Flow {
                        visible: page.shown !== null
                        Layout.fillWidth: true
                        spacing: 6

                        Button {
                            text: page.sioul.text("project-board")
                            icon.name: "view-list-details"
                            icon.color: page.theme.text
                            onClicked: page.window.showTasksOf(page.openId, "board")
                        }
                        Button {
                            text: page.sioul.text("project-list")
                            icon.name: "view-list-text"
                            icon.color: page.theme.text
                            onClicked: page.window.showTasksOf(page.openId, "list")
                        }
                        Button {
                            text: page.sioul.text("project-calendar")
                            icon.name: "view-calendar-timeline"
                            icon.color: page.theme.text
                            onClicked: page.window.showTasksOf(page.openId, "timeline")
                        }
                        Button {
                            visible: !page.archived
                            text: page.sioul.text("time-note")
                            icon.name: "chronometer-start"
                            icon.color: page.theme.text
                            // Its side card where you are, this project's (side cards, step 5).
                            onClicked: page.window.openCard({ kind: "time", making: true, fill: { project: page.openId } })
                        }
                        Button {
                            objectName: "projectMakeInvoice"
                            visible: page.invoicesShown && page.shown !== null && !page.archived && page.shown.for_client && page.shown.unbilled !== ""
                            text: page.sioul.text("invoice-make")
                            icon.name: "document-new"
                            icon.color: page.theme.accentText
                            highlighted: true
                            onClicked: page.makeInvoice()
                        }
                    }

                    Label {
                        visible: page.shown !== null
                        Layout.fillWidth: true
                        text: page.shown ? [page.sioul.textArgs("project-tasks-count", JSON.stringify({ open: page.shown.open_tasks })) + (page.shown.done_tasks > 0 ? ", " + page.sioul.textArgs("project-tasks-done", JSON.stringify({ done: page.shown.done_tasks })) : ""), page.shown.time !== "" ? page.sioul.textWith("project-time-all", "time", page.shown.time) : "", page.shown.unbilled !== "" ? page.sioul.textWith("project-to-bill-amount", "time", page.shown.unbilled) + (page.shown.unbilled_amount !== "" ? " (" + page.shown.unbilled_amount + ")" : "") : ""].filter(t => t !== "").join("  ·  ") : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                    // Open to AI agents or kept from them (docs/ai.md): its state, in words; its switch has
                    // one place, Settings ▸ AI agents (the owner's plan of 14 December 2026), where the
                    // words lead, to the projects' rows (the tab itself for one put away, not among them).
                    Link {
                        objectName: "projectAgents"
                        visible: page.shown !== null
                        Layout.fillWidth: true
                        theme: page.theme
                        text: page.shown !== null && page.shown.ai === true ? page.sioul.text("project-ai-state-open") : page.sioul.text("project-ai-state-kept")
                        onActivated: page.sioul.reminderOpened("settings:" + (page.archived ? "ai" : "project"), "", "")
                    }
                    Label {
                        visible: page.problem !== ""
                        Layout.fillWidth: true
                        text: page.problem
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.warm
                    }
                    // Its client's profile: what its invoices print, made or changed here.
                    RowLayout {
                        visible: page.clientsShown && page.profile !== null
                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            objectName: "projectClientProfile"
                            Layout.preferredWidth: 80
                            Layout.fillWidth: true
                            text: page.profile ? (page.profile.exists ? page.sioul.textWith("clients-profile-line", "profile", page.profile.summary) : page.sioul.text("clients-profile-none")) : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: page.theme.muted
                        }
                        Button {
                            flat: true
                            text: page.sioul.text(page.profile && page.profile.exists ? "clients-profile-change" : "clients-profile-make")
                            // Its client's side card, or a new client's filled from the project's (card-unity step 13c).
                            onClicked: page.window.openClient(page.profile)
                        }
                    }


                    // The mail that comes here by itself: one block per rule that ties a message to this
                    // project, edited here or on the Rules page alike (ProjectMail.qml); replies follow.
                    BareButton {
                        objectName: "projectMailFold"
                        Layout.fillWidth: true
                        Layout.maximumWidth: implicitWidth
                        visible: page.shown !== null && !page.archived
                        flat: true
                        text: (page.routesShown ? "▾  " : "▸  ") + page.sioul.text("project-routes")
                        onClicked: page.routesShown = !page.routesShown
                    }
                    Loader {
                        active: page.routesShown && page.shown !== null && !page.archived
                        visible: active
                        Layout.fillWidth: true

                        sourceComponent: ProjectMail {
                            sioul: page.sioul
                            theme: page.theme
                            window: page.window
                            project: page.openId
                        }
                    }

                    // Its letters, papers, drafts and contracts: a flat list, each opened where it lives.
                    Label {
                        objectName: "projectPapersHead"
                        visible: page.shown !== null && (page.shown.papers || []).length > 0
                        Layout.topMargin: 6
                        text: page.sioul.text("project-papers")
                        font.weight: Font.DemiBold
                        color: page.theme.text
                    }
                    Repeater {
                        model: page.shown ? page.shown.papers || [] : []

                        delegate: ItemDelegate {
                            id: kept

                            required property var modelData

                            objectName: "projectPaper"
                            Layout.fillWidth: true
                            padding: 2
                            onClicked: page.openNamed(kept.modelData)

                            contentItem: RowLayout {
                                spacing: 8

                                Icon {
                                    iconName: page.theme.kindIcons[kept.modelData.kind] || "insert-link"
                                    size: 16
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: [kept.modelData.title, kept.modelData.detail, kept.modelData.date].filter(t => t !== "").join("  ·  ")
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: page.theme.text
                                }
                            }
                        }
                    }

                    // The supplies its models, its tasks and its ties use, with how many are left.
                    Label {
                        objectName: "projectSuppliesHead"
                        visible: page.shown !== null && (page.shown.supplies || []).length > 0
                        Layout.topMargin: 6
                        text: page.sioul.text("supplies-section")
                        font.weight: Font.DemiBold
                        color: page.theme.text
                    }
                    Repeater {
                        model: page.shown ? page.shown.supplies || [] : []

                        delegate: ItemDelegate {
                            id: supply

                            required property var modelData

                            objectName: "projectSupply"
                            Layout.fillWidth: true
                            padding: 2
                            onClicked: page.window.openSupply(supply.modelData.key)

                            contentItem: RowLayout {
                                spacing: 8

                                Icon {
                                    iconName: "sioul-supplies"
                                    size: 16
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: [supply.modelData.title, supply.modelData.detail, supply.modelData.date].filter(t => t !== "").join("  ·  ")
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: page.theme.text
                                }
                            }
                        }
                    }

                    // Its invoices: printed again, paid.
                    Label {
                        objectName: "projectInvoicesHead"
                        visible: page.invoicesShown && page.shown !== null && page.shown.invoices.length > 0
                        Layout.topMargin: 6
                        text: page.sioul.text("project-invoices")
                        font.weight: Font.DemiBold
                        color: page.theme.text
                    }
                    Repeater {
                        model: page.shown && page.invoicesShown ? page.shown.invoices : []

                        delegate: RowLayout {
                            id: bill

                            required property var modelData

                            Layout.fillWidth: true
                            spacing: 8

                            // Opened in Money ▸ Invoices: its payments, Paid…, Credit note…, Write the mail.
                            ItemDelegate {
                                Layout.preferredWidth: 80
                                Layout.fillWidth: true
                                padding: 2
                                onClicked: page.window.openInvoice(bill.modelData.number)

                                contentItem: Label {
                                    // A credit note says what it credits, and what it has to pay back.
                                    text: [bill.modelData.number, bill.modelData.date, bill.modelData.total, bill.modelData.note || ""].filter(t => t !== "").join("  ·  ")
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.text
                                }
                            }
                            CheckBox {
                                objectName: "projectInvoicePaid"
                                // A credit note's box says "Paid back", while it has money to pay back.
                                visible: bill.modelData.kind !== "credit-note" || bill.modelData.pay_back
                                text: page.sioul.text(bill.modelData.kind === "credit-note" ? "invoice-paid-back" : "invoice-paid")
                                checked: bill.modelData.paid
                                // Waits while its invoice is asked: a tick then an untick before the
                                // answer would lose the untick (review 83 R83-3).
                                enabled: !page.paying(bill.modelData.number)
                                onToggled: page.setPaid(bill.modelData.number, checked)
                            }
                            Button {
                                flat: true
                                text: page.sioul.text("invoice-print")
                                onClicked: page.printAgain(bill.modelData.number)
                            }
                        }
                    }

                    // One line of time: what is coming, then what happened.
                    Label {
                        visible: page.shown !== null && page.shown.moments.length > 0
                        Layout.topMargin: 6
                        text: page.sioul.text("project-timeline")
                        font.weight: Font.DemiBold
                        color: page.theme.text
                    }
                    Repeater {
                        model: page.shown ? page.shown.moments : []

                        delegate: ItemDelegate {
                            id: moment

                            required property var modelData
                            required property int index
                            // "Coming" over the first of what is to come, "Before" over the first of what was.
                            // A project closed (`shown` null) or changed leaves the rows a moment before they go: none read then.
                            readonly property bool turns: moment.index === 0 || page.shown === null || (page.shown.moments[moment.index - 1] || moment.modelData).coming !== moment.modelData.coming

                            Layout.fillWidth: true
                            padding: 4
                            enabled: moment.modelData.uri !== ""
                            onClicked: page.window.openThing({ uri: moment.modelData.uri, kind: moment.modelData.kind, key: moment.modelData.key })

                            background: Rectangle {
                                color: moment.hovered && moment.enabled ? page.theme.surface : "transparent"
                                radius: page.theme.radius
                            }

                            contentItem: ColumnLayout {
                                spacing: 2

                                Label {
                                    visible: moment.turns
                                    Layout.topMargin: moment.index === 0 ? 0 : 8
                                    text: page.sioul.text(moment.modelData.coming ? "project-coming" : "project-before")
                                    textFormat: Text.PlainText
                                    font.pixelSize: 12
                                    font.weight: Font.DemiBold
                                    color: page.theme.accent
                                }
                                RowLayout {
                                    spacing: 8

                                    Icon {
                                        iconName: moment.modelData.kind === "time" ? "chronometer-start" : moment.modelData.kind === "invoice" ? "document-new" : page.theme.kindIcons[moment.modelData.kind] || "insert-link"
                                        size: 16
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 0

                                        Label {
                                            Layout.fillWidth: true
                                            text: moment.modelData.title
                                            textFormat: Text.PlainText
                                            elide: Text.ElideRight
                                            color: page.theme.text
                                        }
                                        Label {
                                            Layout.fillWidth: true
                                            text: [moment.modelData.date, moment.modelData.detail].filter(t => t !== "").join("  ·  ")
                                            textFormat: Text.PlainText
                                            elide: Text.ElideRight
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
            // The links toolbar, fixed at the card's bottom (the light cards, 15 December 2026):
            // Add, Link to…, Links; a project is closed or archived from its menu, never deleted
            // (Delete greyed, with why). An archived project takes nothing new.
            ThingActions {
                visible: page.shown !== null && !page.archived
                Layout.fillWidth: true
                deleteWhy: page.sioul.text("project-cannot-delete")
                sioul: page.sioul
                theme: page.theme
                window: page.window
                source: page.shown ? { uri: "sioul:project/" + encodeURIComponent(page.openId), kind: "project", key: page.openId, title: page.shown.title } : null
            }
        }
    }

    // A project's menu: close it, archive it, reopen it, as it stands.
    SioulMenu {
        id: rowMenu

        objectName: "projectMenu"
        // The row it acts on: {id, title, state, open_tasks}.
        property var row: null
        readonly property string view: rowMenu.row ? page.viewOf(rowMenu.row) : "current"

        // One page for someone who helps (HandOver.qml).
        MenuItem {
            objectName: "projectMenuHand"
            visible: rowMenu.view !== "archived"
            height: visible ? implicitHeight : 0
            text: page.sioul.text("hand-over")
            onTriggered: page.window.handOver(rowMenu.row.id)
        }
        MenuItem {
            objectName: "projectMenuClose"
            visible: rowMenu.view === "current"
            height: visible ? implicitHeight : 0
            text: page.sioul.text("project-close")
            onTriggered: page.setState(rowMenu.row, "closed")
        }
        MenuItem {
            objectName: "projectMenuArchive"
            visible: rowMenu.view !== "archived"
            height: visible ? implicitHeight : 0
            text: page.sioul.text("project-archive")
            onTriggered: page.setState(rowMenu.row, "archived")
        }
        MenuItem {
            objectName: "projectMenuReopen"
            visible: rowMenu.view !== "current"
            height: visible ? implicitHeight : 0
            text: page.sioul.text("project-reopen")
            onTriggered: page.setState(rowMenu.row, "open")
        }
    }

    Later {
        id: closeDialog

        sourceComponent: Component {
            ProjectCloseDialog {
                sioul: page.sioul
                theme: page.theme
                onDone: page.reload()
            }
        }
    }

    // An invoice's « Payée » (or « Remboursée »), made by the forms' thread, never the window's
    // (`datedAct("invoice-paid")`, `dated::act`): each asked and not yet answered, by its token,
    // its number. A box waits while its invoice is asked (`paying`), so that no toggle is lost; the
    // answer's problem is said, and the page is read again.
    property var paidPending: ({})
    // Let go after a while unseen (PageKeeper.qml): never while an invoice's « Payée » waits for its answer.
    readonly property bool keepMade: Object.keys(page.paidPending).length > 0
    function paying(number) {
        return Object.keys(page.paidPending).some(token => page.paidPending[token] === number)
    }
    function setPaid(number, paid) {
        if (page.paying(number))
            return
        const token = "invoice-paid " + number + " " + Date.now()
        const pending = Object.assign({}, page.paidPending)
        pending[token] = number
        page.paidPending = pending
        page.sioul.datedAct(token, "invoice-paid", JSON.stringify({ number: number, paid: paid }))
    }
    function paidHeard(token, answer) {
        if (!Object.prototype.hasOwnProperty.call(page.paidPending, token))
            return
        const pending = Object.assign({}, page.paidPending)
        delete pending[token]
        page.paidPending = pending
        page.problem = JSON.parse(answer || "{}").problem || ""
        page.reload()
    }

    // A client written or made on its side card: the project read again, its profile line with it.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            page.paidHeard(token, answer)
            if (JSON.parse(answer || "{}").kind === "client")
                page.reload()
        }
        function onThingMade(token, answer) {
            if (JSON.parse(answer || "{}").kind === "client")
                page.reload()
        }
    }

}
