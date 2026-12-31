// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙'s block of the agendas, and Tasks ⚙'s of the task lists (`lists`,
// TaskListsSetup.qml), at a glance: one table, one row per agenda, yours
// first, then each person's, then those a program makes. Its columns are the
// four axes of 28 December 2026, whose it is, who sees it, what you may do
// with it, whether it counts as your busy time (a list: whether its tasks
// are in your plan), then what it is for, when it reaches you, when it was
// synced. A collection that takes events is an agenda; one its server says
// takes tasks alone is a list, shown in Tasks ⚙ alone. Each value whole, in a
// few words (the full words in its menu, a sentence as its tooltip), each
// column as wide as its widest value; wider than the page, the table scrolls
// sideways rather than cut one. The row's values are changed in place, each
// saved at once; the rest, which needs more room, in the agenda's card,
// Details… (AgendaCard.qml). On a phone, one block per agenda, each value
// under its label. Whose it is, is one choice (`setAgendaOwner`): you, one of
// your people, a contact, a program, or what its server says; a child's ways
// come from that person's page. Nothing is asked of a server before the page
// shows: who sees each agenda arrives into its row when its server answers, a
// quiet mark meanwhile (`readAgendaSharing`). Remove… opens its own card
// (RemovalCard.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: setup

    required property var sioul
    required property var theme
    // The row's sentence, said once above the agendas.
    property string about: ""
    // The task lists (Tasks ⚙) rather than the agendas.
    property bool lists: false
    // Those shown here: what takes events, or what takes tasks alone.
    readonly property var rows: (setup.view.agendas || []).filter(a => setup.lists ? setup.isList(a) && a.mirror !== true : !setup.isList(a))
    // `agenda::setup`: {agendas: [{id, name, colour, place, events, tasks, whose, person,
    // area, reaches, access, server_read_only, for_work, said}], pairs}.
    property var view: ({ agendas: [], pairs: [], children: { kinds: [], yours: [], follow_ups: true, any: false } })
    property string viewText: ""
    property string problem: ""
    // Each agenda's sharing as its server last answered (`agendaShared`, else the row's
    // `shared_with`, its last answer on this device), by place.
    property var sharing: ({})
    // The agendas whose sharing is being asked of their server now, by place: a quiet mark on their row.
    property var reading: ({})
    // "New agenda…" open.
    property bool making: false
    // "Subscribe to a calendar…" open (SubscribeForm.qml).
    property bool subscribing: false
    readonly property var colours: ["#4c6b5c", "#3f6f8f", "#7a5c99", "#b07d3f", "#a3504f", "#5f7f3a", "#5b6470", "#c06c8d"]
    // The table at a glance where there is room for it; else one block per agenda (a phone, a narrow window).
    // The table where a computer gives room for it; on a phone, one block per agenda.
    // A phone never lays the table, whatever width its page was given: a page widened by a part
    // too wide for it would read as room for the table, which keeps it widened (review 40 R40-4).
    readonly property bool wide: !setup.theme.compact && setup.width >= 760
    readonly property int gap: 10
    // A block's labels, on a phone.
    readonly property int labelWidth: 120
    // The table's columns, by their heading's words, each as wide as its widest value
    // (`measure`), the room left shared among them; wider than the page, the table scrolls
    // sideways rather than cut a word (the coordinator's notes of 26 November 2026).
    readonly property var columns: setup.lists ? ["name", "whose", "sharing", "access", "plan", "for", "synced", "details"] : ["name", "whose", "sharing", "access", "busy", "for", "reaches", "synced", "details"]
    // Their headings, by column, in words' keys.
    readonly property var headings: ({
            name: setup.lists ? "task-list-col-name" : "agenda-col-name",
            whose: setup.lists ? "task-list-whose" : "agenda-whose",
            sharing: setup.lists ? "task-list-sharing" : "agenda-sharing",
            access: "agenda-access",
            busy: "agenda-col-busy",
            plan: "agenda-col-plan",
            for: "agenda-for",
            reaches: "agenda-reaches",
            synced: "agenda-col-synced"
        })
    // Each column's widest value now (`measure`), in pixels, by column.
    property var need: ({})
    readonly property int needed: setup.columns.reduce((sum, c) => sum + (setup.need[c] || 0), 0) + setup.gap * (setup.columns.length - 1)
    // The table's own width: its columns', or the page's when it is wider.
    readonly property int tableWidth: Math.max(setup.width, setup.needed)

    // A calendar of busy blocks pressed: Agenda ⚙ ▸ Your availability, where it is kept, shown.
    signal availabilityAsked
    // A person's page or a contact's card asked for from an agenda's card: its address, where this device last saw it.
    signal goAsked(string address, string hint)

    readonly property var areas: ["work", "admin", "household", "leisure"]

    // A value of the table changed in place: its words and a ▾, its choices in a menu; one
    // chosen (`chosen`), or, for several (what it is for), each ticked or not (`toggledOne`).
    component MenuCell: Button {
        id: cell

        property var theme
        property var choices: []
        property var labels: []
        property string current: ""
        property bool several: false
        property var ticked: []
        // Choices that ask something more: pressed again, they ask again.
        property var asking: []
        // The words shown; the chosen one's by default.
        property string shown: cell.labels[Math.max(0, cell.choices.indexOf(cell.current))] || ""

        signal chosen(string value)
        signal toggledOne(string value, bool on)

        // The choice at `index` taken, as its menu item does.
        function choose(index) {
            if (cell.several)
                cell.toggledOne(cell.choices[index], cell.ticked.indexOf(cell.choices[index]) < 0)
            else if (cell.choices[index] !== cell.current || cell.asking.indexOf(cell.choices[index]) >= 0)
                cell.chosen(cell.choices[index])
        }

        flat: true
        leftPadding: 8
        rightPadding: 6
        text: cell.shown
        onClicked: cellMenu.popup(cell, 0, cell.height)

        contentItem: RowLayout {
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: cell.text
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: cell.theme ? cell.theme.text : "black"
            }
            Caret {
                text: "▾"
                color: cell.theme ? cell.theme.muted : "gray"
            }
        }

        SioulMenu {
            id: cellMenu

            Repeater {
                model: cell.choices.length

                delegate: MenuItem {
                    id: item

                    required property int index

                    checkable: true
                    checked: cell.several ? cell.ticked.indexOf(cell.choices[item.index]) >= 0 : cell.choices[item.index] === cell.current
                    text: cell.theme ? cell.theme.plain(cell.labels[item.index] || "") : ""
                    onTriggered: {
                        cell.choose(item.index)
                        // What the settings say once read again, never the tick's own toggle.
                        item.checked = Qt.binding(() => cell.several ? cell.ticked.indexOf(cell.choices[item.index]) >= 0 : cell.choices[item.index] === cell.current)
                    }
                }
            }
        }
    }

    // A heading's words.
    function heading(column) {
        const key = setup.headings[column] || ""
        return key === "" ? "" : setup.sioul.text(key)
    }

    // A list of tasks alone, as its server declares it.
    function isList(agenda) {
        return agenda.list !== undefined ? agenda.list === true : agenda.tasks === true && agenda.events !== true
    }

    // When it reaches you acts on your own agendas and those a program makes, never a person's.
    function reachesActs(agenda) {
        return agenda.mirror !== true && ["yours", "shared"].indexOf(agenda.whose) >= 0
    }

    // A column's width in the table: its widest value, and its share of the room left (but the Details… column's).
    function columnWidth(column) {
        const own = setup.need[column] || 0
        const spare = setup.width - setup.needed
        if (spare <= 0 || column === "details")
            return own
        const growing = setup.needed - (setup.need.details || 0) - setup.gap * (setup.columns.length - 1)
        return own + Math.floor(spare * own / Math.max(1, growing))
    }

    // A text's width in a cell's font: `kind` "bold" (a name, a heading), "small" (under a name), else plain.
    function measure(text, kind) {
        const metrics = kind === "bold" ? boldMetrics : kind === "small" ? smallMetrics : plainMetrics
        metrics.text = text
        return Math.ceil(metrics.advanceWidth)
    }

    // Each column's widest value, its heading's among them: read again with the agendas and their sharing.
    function measureColumns() {
        const rows = setup.rows
        const mine = rows.filter(a => a.mirror !== true)
        const cell = text => setup.measure(text, "") + setup.measure("▾", "") + 22
        const widest = (values, column) => values.reduce((most, v) => Math.max(most, v), setup.measure(setup.heading(column), "bold"))
        const named = rows.map(a => Math.max(setup.measure(a.name, "bold"), setup.measure(a.place || "", "small")))
        setup.need = {
            name: Math.max(setup.measure(setup.heading("name"), "bold"), Math.min(220, named.reduce((most, v) => Math.max(most, v), 80)) + 24),
            whose: widest(rows.map(a => a.mirror === true ? setup.measure(setup.whoseWords(a), "") : cell(setup.whoseWords(a))), "whose"),
            sharing: Math.min(260, widest(rows.map(a => setup.measure(setup.sharedWords(a, setup.sharing[a.id] || null), "") + 16), "sharing")),
            access: widest(mine.map(a => cell(setup.accessWords(a))), "access"),
            busy: Math.max(switchProbe.implicitWidth, widest(rows.map(a => setup.measure((a.busy_time || {}).short || "", "small")), "busy")),
            plan: Math.max(switchProbe.implicitWidth, widest([], "plan")),
            for: widest(mine.map(a => cell(setup.areaWords(String(a.area).split("+")))), "for"),
            reaches: widest(mine.filter(a => setup.reachesActs(a)).map(a => cell(setup.reachesWords(a))), "reaches"),
            synced: Math.min(200, widest(rows.map(a => setup.measure(a.synced || "", "")), "synced")),
            details: detailsProbe.implicitWidth
        }
    }

    // Read again, off the window's thread (Asked.qml, issue #4: it reads every calendar's
    // folder); the same answer changes nothing (its rows, their open menus, stay).
    function read() {
        // A write refused (`problem`): the rows as last read put back at once, so that a switch,
        // a choice or a number that was not saved never stays shown (an unchanged answer is not
        // said again; review of 0.2.6).
        if (setup.problem !== "" && viewAsked.text !== "") {
            setup.viewText = ""
            setup.take(viewAsked.text)
        }
        viewAsked.again()
    }
    readonly property Asked viewAsked: Asked {
        sioul: setup.sioul
        kind: "agendas-setup"
        direct: () => setup.sioul.agendasSetup()
        onArrived: text => setup.take(text)
    }
    // Who sees each agenda asked once, after the agendas first came.
    property bool sharingAsked: false
    function take(text) {
        if (text === setup.viewText)
            return
        setup.viewText = text
        try {
            setup.view = JSON.parse(text)
        } catch (e) {
            setup.view = { agendas: [], pairs: [], children: { kinds: [], yours: [], follow_ups: true, any: false } }
        }
        // Who sees each one, as its server last answered on this device, until it answers anew.
        const next = Object.assign({}, setup.sharing)
        let added = false
        for (const agenda of setup.view.agendas || []) {
            if (next[agenda.id] === undefined && agenda.shared_with) {
                next[agenda.id] = agenda.shared_with
                added = true
            }
        }
        if (added)
            setup.sharing = next
        setup.measureColumns()
        if (!setup.sharingAsked) {
            setup.sharingAsked = true
            asking.start()
        }
    }

    // Who sees each agenda on a server, asked once the page is drawn, each answer into its row.
    function askSharing() {
        const reading = Object.assign({}, setup.reading)
        const asked = []
        for (const agenda of setup.rows) {
            if (agenda.mirror === true || !agenda.server || agenda.server.server === "local" || agenda.subscription)
                continue
            reading[agenda.id] = true
            asked.push(agenda.id)
        }
        setup.reading = reading
        for (const id of asked)
            setup.sioul.readAgendaSharing(id)
    }

    // « Un contact… »'s dialog and its field (the tests' handles).
    readonly property alias contactAsked: contactDialog
    readonly property alias contactWords: contactField

    // « Un contact… »: the contacts' field for this agenda; its card's line written by the backend.
    function askContact(agenda) {
        contactDialog.place = agenda.id
        contactField.text = ""
        contactDialog.open()
    }

    // What « À qui il est » offers: you, your people by name, someone new, a contact, a program, its
    // server's word; and their words.
    readonly property var people: (setup.view.persons || {}).someone || []
    readonly property var ownerChoices: ["me"].concat(setup.people.map(p => "sioul:person/" + p.id)).concat(["new", "contact", "program", ""])
    readonly property var ownerLabels: setup.ownerChoices.map(o => setup.sioul.text(({ me: "agenda-whose-short-yours", new: "agenda-owner-new-person", contact: "together-contact", program: "agenda-whose-short-shared", "": "agenda-owner-server" })[o] || "")).map((words, i) => i > 0 && i <= setup.people.length ? setup.people[i - 1].name : words)

    // Whose it is, chosen: written off the window's thread with the contact's card, said with
    // Undo in the status line; the agendas are read again once it is written (`agendasChanged`).
    function own(agenda, owner) {
        if (owner === "contact")
            setup.askContact(agenda)
        else if (owner === "new")
            setup.newPerson(agenda, "person")
        else
            setup.sioul.setAgendaOwner(agenda.id, owner)
    }

    // One field written ("" back to what Sioul saw); the agendas read again.
    function save(id, field, value) {
        setup.problem = setup.sioul.setAgendaField(id, field, value)
        setup.read()
    }

    // "Counts as busy time" turned: kept where it is kept, and on its server where it keeps the mark.
    function setBusy(id, counts) {
        setup.problem = setup.sioul.setAgendaBusy(id, counts)
        setup.read()
    }

    // One of what it is for ticked or not, the others as they are.
    function toggleArea(agenda, area, on) {
        const now = String(agenda.area).split("+")
        setup.save(agenda.id, "area", setup.areas.filter(a => a === area ? on : now.indexOf(a) >= 0).join("+"))
    }

    // A row's values in a few words, whole in their cell; the full words stay in each menu's list.
    // What it is for: "Admin + Leisure".
    function areaWords(on) {
        return setup.areas.filter(a => on.indexOf(a) >= 0).map(a => setup.sioul.text("agenda-area-short-" + a)).join(" + ")
    }

    // Whose it is: "Yours", "Léa", "Made by a program"; a calendar of busy blocks, what it is kept for.
    function whoseWords(agenda) {
        if (agenda.mirror === true)
            return agenda.kept_for ? setup.sioul.textWith("agenda-mirror-kept-for", "name", agenda.kept_for) : setup.sioul.text("agenda-mirror-kept")
        const named = ["yours", "shared"].indexOf(agenda.whose) < 0 && (agenda.person || "") !== ""
        return named ? agenda.person : setup.sioul.text("agenda-whose-short-" + agenda.whose)
    }

    // When it reaches you: "All day", "Outside work"; one for work alone, "Work hours".
    function reachesWords(agenda) {
        return setup.sioul.text("agenda-reaches-short-" + (String(agenda.area).split("+").indexOf("work") >= 0 ? "work" : agenda.reaches))
    }

    // What you may do: "Read, write", "Read only", "Busy only".
    function accessWords(agenda) {
        return setup.sioul.text("agenda-access-short-" + agenda.access)
    }

    // Who sees it, in its row: the names its server gave, "Only you", a link; this device's own
    // sharing for one here; by its address for a calendar read by it; "" before any answer (its
    // quiet mark shows). The server's sentence is its tooltip, and its card's.
    function sharedWords(agenda, share) {
        if (agenda.subscription)
            return setup.sioul.text("agenda-shared-address")
        if (!agenda.server || agenda.server.server === "local")
            return setup.sioul.text("agenda-shared-here")
        if (share === null)
            return ""
        if ((share.problem || "") !== "" || share.sharer === undefined || share.sharer === "none")
            return setup.sioul.text("agenda-shared-unknown")
        const names = (share.people || []).map(p => p.name).join(", ")
        if (share.link)
            return names === "" ? setup.sioul.text("agenda-shared-link-alone") : setup.sioul.textWith("agenda-shared-link", "who", names)
        return names === "" ? setup.sioul.text("agenda-shared-only-you") : names
    }

    // A colour chosen on its row: a calendar read by its address keeps it in its settings; yours, on its server.
    function recolour(agenda, colour) {
        if (agenda.subscription)
            setup.saveSubscription(agenda.subscription.id, "colour", colour)
        else {
            setup.problem = setup.sioul.recolourAgenda(agenda.id, colour)
            setup.read()
        }
    }

    // Its card, over the page.
    function openCard(id) {
        const card = agendaCard.now()
        card.show(id)
    }

    // The card open now, or null (the window's pictures, the tests).
    function card() {
        return agendaCard.item
    }

    // Sioul's window, with its own properties (its locale), for the person's form.
    function sioulWindow(): var {
        return setup.Window.window
    }

    // A child's other parent chosen for an agenda ("parent_person"): the key and the name beside it,
    // written by the forms' thread (`personAct("agenda-person")`, review 63 R63-10); read again
    // on its answer, what went wrong said.
    property string personAsked: ""
    property int personAsks: 0
    function setPerson(id, field, person) {
        setup.personAsks += 1
        setup.personAsked = "agenda-person " + id + " " + setup.personAsks
        setup.sioul.personAct(setup.personAsked, "agenda-person", JSON.stringify({ place: id, field: field, person: person }))
    }
    function personHeard(token, text) {
        if (token === "" || token !== setup.personAsked)
            return
        setup.personAsked = ""
        setup.problem = JSON.parse(text || "{}").problem || ""
        setup.read()
    }

    // "New person…" from an agenda's chooser: their side card over the agenda's card
    // (NewPersonCard.qml: the window's card host lies under the dialog and the panel, review 62
    // R62-6), their relation the agenda's; chosen for that agenda once made (`thingMade`, by
    // the token its card begins with this ask).
    property var personFor: null
    function newPerson(agenda, field) {
        const relation = field === "parent_person" ? "other-parent" : ""
        const asker = "agenda-person-" + Date.now()
        const fill = { relation: relation, asker: asker }
        if (field === "parent_person" && agenda.person_id)
            fill.of = [agenda.person_id]
        setup.personFor = { asker: asker, place: agenda.id, field: field }
        newPersonCard.now().start(fill)
    }

    // The new person's card, made the first time « New person… » is pressed.
    Later {
        id: newPersonCard

        sourceComponent: Component {
            NewPersonCard {
                sioul: setup.sioul
                theme: setup.theme
                window: setup.sioulWindow()
            }
        }
    }

    // The new person's card, open or not; null before its first « New person… » (the tests).
    function personCard() {
        return newPersonCard.item
    }

    Connections {
        target: setup.sioul
        ignoreUnknownSignals: true

        function onThingMade(token, answer) {
            const asked = setup.personFor
            const read = JSON.parse(answer || "{}")
            if (asked === null || read.kind !== "person" || (read.id || "") === "" || !token.startsWith(asked.asker + "-"))
                return
            setup.personFor = null
            if (asked.field === "person")
                setup.sioul.setAgendaOwner(asked.place, "sioul:person/" + read.id)
            else
                setup.setPerson(asked.place, asked.field, read.id)
        }
        function onThingWritten(token, answer) {
            setup.personHeard(token, answer)
        }
    }

    // Remove… (or Stop showing…): its card (RemovalCard.qml), over the page; the agenda's card closed first.
    function askRemoval(id, name) {
        agendaCard.close()
        removalCard.now().show(id, name)
    }

    // The removal card open now, or null (the tests).
    function removalOpen() {
        return removalCard.item
    }

    Connections {
        target: setup.sioul

        // An agenda's role or person, or a person, changed here or on another device:
        // the agendas and their choosers read again.
        function onAgendasChanged() {
            setup.read()
        }

        function onPersonsChanged() {
            setup.read()
        }

        function onAgendaShared(id, answer) {
            if (id === "availability")
                return
            const next = Object.assign({}, setup.sharing)
            next[id] = JSON.parse(answer || "{}")
            setup.sharing = next
            const reading = Object.assign({}, setup.reading)
            delete reading[id]
            setup.reading = reading
            setup.measureColumns()
        }
    }

    // "New agenda…" opened afresh, its owner said (the window's pictures: a contact, as typed).
    function askNew(owner, contact) {
        setup.subscribing = false
        making.begin("", "")
        making.owner = owner
        making.contact = contact
        setup.making = true
    }

    // "Subscribe to a calendar…": its form, opened afresh (also from Settings ▸ Hours, through AgendaPage's `askSubscribe`).
    // From a contact card's « Lire »: `url` filled in, `name` the card's, `card` its address (SubscribeForm's `fill`).
    function askSubscribe(url, name, card) {
        setup.making = false
        setup.subscribing = true
        if (url)
            subscribeForm.fill(url, name || "", card || "")
        else
            subscribeForm.begin()
    }

    // One field of a subscribed calendar written; the agendas read again.
    function saveSubscription(id, field, value) {
        setup.problem = setup.sioul.setSubscriptionField(id, field, value)
        setup.read()
    }

    // What may be chosen of what you may do with it: never writing where its server keeps it read only.
    function accessChoices(agenda) {
        return agenda.server_read_only ? ["read", "availability"] : ["write", "read", "availability"]
    }

    objectName: "agendasSetup"
    spacing: 4
    Component.onCompleted: setup.read()

    // Who sees each one asked once the page is drawn, never before it shows.
    Timer {
        id: asking

        interval: 60
        onTriggered: setup.askSharing()
    }

    Label {
        visible: setup.about !== ""
        Layout.fillWidth: true
        text: setup.about
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    Label {
        visible: setup.problem !== ""
        Layout.fillWidth: true
        text: setup.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.warm
    }

    // What the columns are measured with (`measure`): a cell's fonts, a switch, Details….
    Label {
        id: probe

        visible: false
    }
    TextMetrics {
        id: plainMetrics

        font: probe.font
    }
    TextMetrics {
        id: boldMetrics

        font.family: probe.font.family
        font.pixelSize: probe.font.pixelSize
        font.weight: Font.DemiBold
    }
    TextMetrics {
        id: smallMetrics

        font.family: probe.font.family
        font.pixelSize: 13
    }
    Switch {
        id: switchProbe

        visible: false
    }
    Button {
        id: detailsProbe

        visible: false
        flat: true
        text: setup.sioul.text("agenda-details")
    }

    // The table, its own width: wider than the page, it scrolls sideways rather than cut a value.
    Flickable {
        id: table

        objectName: "agendaTable"
        Layout.fillWidth: true
        Layout.preferredHeight: rowsColumn.implicitHeight + (sideways.visible ? sideways.height : 0)
        contentWidth: setup.wide ? setup.tableWidth : width
        contentHeight: rowsColumn.implicitHeight
        flickableDirection: Flickable.HorizontalFlick
        interactive: contentWidth > width + 1
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        ScrollBar.horizontal: ScrollBar {
            id: sideways

            objectName: "agendaTableScroll"
            visible: table.contentWidth > table.width + 1
            policy: ScrollBar.AlwaysOn
        }

        ColumnLayout {
            id: rowsColumn

            width: table.contentWidth
            spacing: 4

            // The columns' headings, over the table alone.
            RowLayout {
                objectName: "agendaHeadings"
                visible: setup.wide && setup.rows.length > 0
                Layout.fillWidth: true
                Layout.topMargin: 6
                spacing: setup.gap

                Repeater {
                    model: setup.columns

                    delegate: Label {
                        id: heading

                        required property string modelData

                        Layout.preferredWidth: setup.columnWidth(heading.modelData)
                        Layout.maximumWidth: setup.columnWidth(heading.modelData)
                        text: setup.heading(heading.modelData)
                        textFormat: Text.PlainText
                        font.weight: Font.DemiBold
                        color: setup.theme.muted
                    }
                }
            }

            Repeater {
                model: setup.rows

                delegate: ColumnLayout {
                    id: one

                    required property var modelData
                    readonly property var on: String(one.modelData.area).split("+")
                    readonly property bool mirror: one.modelData.mirror === true
                    readonly property var busy: one.modelData.busy_time || ({ counts: false, changeable: false, short: "", line: "" })
                    readonly property var share: setup.sharing[one.modelData.id] || null
                    readonly property bool reachesActs: setup.reachesActs(one.modelData)
                    // Its colour may be changed here: yours on its server, or a calendar read by its address.
                    readonly property bool recolourable: !one.mirror && ((!!one.modelData.server && one.modelData.server.own === true) || (!!one.modelData.subscription && one.modelData.subscription.unread !== true))

                    objectName: "agendaSetup"
                    Layout.fillWidth: true
                    spacing: 2

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: setup.theme.line
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: setup.wide ? 2 : 6
                        columns: setup.wide ? setup.columns.length : 2
                        columnSpacing: setup.gap
                        rowSpacing: setup.wide ? 0 : 2

                        // Its colour (changed in place) and name, on two lines at most, its account under it;
                        // on a phone its Details… beside it.
                        RowLayout {
                            Layout.columnSpan: setup.wide ? 1 : 2
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("name") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("name") : -1
                            Layout.fillWidth: !setup.wide
                            spacing: 6

                            Rectangle {
                                id: dot

                                objectName: "agendaRowColour"
                                Layout.preferredWidth: 16
                                Layout.preferredHeight: 16
                                Layout.alignment: Qt.AlignTop
                                Layout.topMargin: 3
                                radius: 8
                                color: one.modelData.colour || setup.theme.accent
                                border.width: one.recolourable ? 1 : 0
                                border.color: setup.theme.line
                                Accessible.role: one.recolourable ? Accessible.Button : Accessible.Graphic
                                Accessible.name: setup.sioul.text("agenda-colour") + " · " + one.modelData.name

                                TapHandler {
                                    enabled: one.recolourable
                                    onTapped: colourMenu.open()
                                }

                                // Its colour chosen in place, among the agendas' eight.
                                Popup {
                                    id: colourMenu

                                    objectName: "agendaColourMenu"
                                    y: dot.height + 4
                                    padding: 8

                                    background: PopupGround {
                                        theme: setup.theme
                                    }

                                    contentItem: Row {
                                        spacing: 6

                                        Repeater {
                                            model: setup.colours

                                            delegate: Rectangle {
                                                id: choice

                                                required property string modelData

                                                objectName: "agendaColour"
                                                width: 26
                                                height: 26
                                                radius: 13
                                                color: choice.modelData
                                                border.width: (one.modelData.colour || "").toLowerCase().startsWith(choice.modelData) ? 3 : 0
                                                border.color: setup.theme.text
                                                Accessible.role: Accessible.Button
                                                Accessible.name: setup.sioul.text("agenda-colour") + " " + choice.modelData

                                                TapHandler {
                                                    onTapped: {
                                                        colourMenu.close()
                                                        setup.recolour(one.modelData, choice.modelData)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                spacing: 0

                                Label {
                                    objectName: "agendaLineLabel"
                                    Layout.fillWidth: true
                                    text: one.modelData.name + (one.modelData.kept_hidden === true ? " · " + setup.sioul.text("agendas-kept-hidden") : "")
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    maximumLineCount: 2
                                    elide: Text.ElideRight
                                    font.weight: Font.DemiBold
                                    color: setup.theme.text

                                    TapHandler {
                                        onTapped: setup.openCard(one.modelData.id)
                                    }
                                }
                                // Where it is kept: its icon (this device only, or a server), then its place.
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 4

                                    PlaceMark {
                                        objectName: "agendaPlaceMark"
                                        kept: one.modelData.kept || null
                                    }
                                    Label {
                                        objectName: "agendaAccount"
                                        Layout.fillWidth: true
                                        text: one.modelData.place
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        font.pixelSize: 13
                                        color: setup.theme.muted
                                    }
                                }
                            }
                            Button {
                                objectName: "agendaOpenNarrow"
                                visible: !setup.wide
                                text: setup.sioul.text("agenda-details")
                                Accessible.name: setup.sioul.textWith("agenda-details-of", "name", one.modelData.name)
                                onClicked: setup.openCard(one.modelData.id)
                            }
                        }

                        // Whose it is: one choice, the person by name. A mirror: what it is kept for.
                        Label {
                            visible: !setup.wide
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.heading("whose")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        Item {
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("whose") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("whose") : -1
                            Layout.fillWidth: !setup.wide
                            implicitHeight: one.mirror ? keptFor.implicitHeight : whoseChoice.implicitHeight

                            Label {
                                id: keptFor

                                objectName: "agendaKeptFor"
                                visible: one.mirror
                                width: parent.width
                                text: setup.whoseWords(one.modelData)
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: setup.theme.muted
                            }
                            MenuCell {
                                id: whoseChoice

                                objectName: "agendaRowWhose"
                                visible: !one.mirror
                                width: parent.width
                                theme: setup.theme
                                choices: setup.ownerChoices
                                labels: setup.ownerLabels
                                asking: ["contact", "new"]
                                current: one.modelData.owner || ""
                                shown: setup.whoseWords(one.modelData)
                                Accessible.name: setup.heading("whose") + " · " + one.modelData.name
                                onChosen: value => setup.own(one.modelData, value)
                            }
                        }

                        // Who sees it, as its server last said, in names; a quiet mark while it is being asked.
                        Label {
                            visible: !setup.wide && !one.mirror
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.heading("sharing")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        RowLayout {
                            visible: setup.wide || !one.mirror
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("sharing") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("sharing") : -1
                            Layout.fillWidth: !setup.wide
                            spacing: 4

                            Label {
                                objectName: "agendaRowShared"
                                visible: !one.mirror
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                text: setup.sharedWords(one.modelData, one.share)
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: one.share !== null && (one.share.problem || "") !== "" ? setup.theme.warm : setup.theme.text

                                ToolTip.visible: sharedHover.hovered && one.share !== null
                                ToolTip.text: one.share === null ? "" : setup.theme.plain(one.share.problem || one.share.line || "")

                                HoverHandler {
                                    id: sharedHover
                                }
                            }
                            // Being asked of its server: a quiet mark, gone when it answers.
                            Label {
                                objectName: "agendaRowReading"
                                visible: setup.reading[one.modelData.id] === true
                                text: "…"
                                color: setup.theme.muted
                                Accessible.name: setup.sioul.text("agenda-sharing-reading")
                            }
                        }

                        // What you may do with it: never writing where its server keeps it read only.
                        Label {
                            visible: !setup.wide && !one.mirror
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.sioul.text("agenda-access")
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        MenuCell {
                            objectName: "agendaRowAccess"
                            visible: setup.wide || !one.mirror
                            opacity: one.mirror ? 0 : 1
                            enabled: !one.mirror
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("access") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("access") : -1
                            Layout.fillWidth: !setup.wide
                            theme: setup.theme
                            choices: setup.accessChoices(one.modelData)
                            labels: choices.map(a => setup.sioul.text("agenda-access-" + a))
                            current: one.modelData.access
                            shown: setup.accessWords(one.modelData)
                            Accessible.name: setup.sioul.text("agenda-access") + " · " + one.modelData.name
                            onChosen: value => setup.save(one.modelData.id, "access", value)
                        }

                        // Counts as busy time: its one switch, and in a few words why it cannot be turned (holidays,
                        // Sioul's copy), that its server has not got it yet,
                        // or that its server counts what Sioul does not; the sentence on a phone and as its tooltip.
                        Label {
                            visible: !setup.lists && !setup.wide
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.sioul.text("agenda-col-busy")
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        ColumnLayout {
                            visible: !setup.lists
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("busy") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("busy") : -1
                            Layout.fillWidth: !setup.wide
                            spacing: 0

                            Switch {
                                id: busySwitch

                                objectName: "agendaBusy"
                                visible: one.busy.changeable === true
                                checked: one.busy.counts === true
                                Accessible.name: setup.sioul.textWith("agenda-busy-of", "name", one.modelData.name)
                                Accessible.description: one.busy.line || ""
                                onToggled: {
                                    setup.setBusy(one.modelData.id, checked)
                                    busySwitch.checked = Qt.binding(() => one.busy.counts === true)
                                }
                            }
                            Label {
                                objectName: "agendaBusyLine"
                                visible: text !== ""
                                Layout.fillWidth: true
                                text: setup.wide ? (one.busy.short || "") : (one.busy.line || "")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 13
                                color: setup.theme.muted
                                Accessible.description: one.busy.line || ""

                                ToolTip.visible: busyHover.hovered && setup.wide
                                ToolTip.text: setup.theme.plain(one.busy.line || "")

                                HoverHandler {
                                    id: busyHover
                                }
                            }
                        }

                        // A list's tasks in your plan, or kept out of it, staying on the Tasks page
                        // (review R7, decision 25): your word, whatever your hours.
                        Label {
                            visible: setup.lists && !setup.wide
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.heading("plan")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        Item {
                            visible: setup.lists
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("plan") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("plan") : -1
                            Layout.fillWidth: !setup.wide
                            implicitHeight: planSwitch.implicitHeight

                            Switch {
                                id: planSwitch

                                objectName: "listInPlan"
                                checked: one.modelData.in_plan !== false
                                Accessible.name: setup.sioul.text("agenda-in-plan") + " · " + one.modelData.name
                                onToggled: {
                                    setup.save(one.modelData.id, "plan", checked ? "" : "no")
                                    planSwitch.checked = Qt.binding(() => one.modelData.in_plan !== false)
                                }

                                ToolTip.visible: planHover.hovered
                                ToolTip.text: setup.theme.plain(setup.sioul.text("agenda-in-plan-help"))

                                HoverHandler {
                                    id: planHover
                                }
                            }
                        }

                        // What it is for: work, your admin, leisure, ticked in a menu.
                        Label {
                            visible: !setup.wide && !one.mirror
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.sioul.text("agenda-for")
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        MenuCell {
                            objectName: "agendaRowFor"
                            visible: setup.wide || !one.mirror
                            opacity: one.mirror ? 0 : 1
                            enabled: !one.mirror
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("for") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("for") : -1
                            Layout.fillWidth: !setup.wide
                            theme: setup.theme
                            several: true
                            choices: setup.areas
                            labels: setup.areas.map(a => setup.sioul.text("area-" + a))
                            ticked: one.on
                            shown: setup.areaWords(one.on)
                            Accessible.name: setup.sioul.text("agenda-for") + " · " + one.modelData.name
                            onToggledOne: (value, on) => setup.toggleArea(one.modelData, value, on)
                        }

                        // When it reaches you: a personal one all day or outside work hours; one for work in its hours.
                        // Nothing on a person's agenda, whose events never reach you.
                        Label {
                            visible: !setup.lists && !setup.wide && one.reachesActs
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.sioul.text("agenda-reaches")
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        Item {
                            visible: !setup.lists && (setup.wide || one.reachesActs)
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("reaches") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("reaches") : -1
                            Layout.fillWidth: !setup.wide
                            implicitHeight: reachesChoice.implicitHeight

                            MenuCell {
                                id: reachesChoice

                                objectName: "agendaRowReaches"
                                visible: one.reachesActs && one.on.indexOf("work") < 0
                                width: parent.width
                                theme: setup.theme
                                choices: ["all-day", "outside-work"]
                                labels: choices.map(r => setup.sioul.text("agenda-reaches-" + r))
                                current: one.modelData.reaches
                                shown: setup.reachesWords(one.modelData)
                                Accessible.name: setup.sioul.text("agenda-reaches") + " · " + one.modelData.name
                                onChosen: value => setup.save(one.modelData.id, "reaches", value)
                            }
                            Label {
                                visible: one.reachesActs && one.on.indexOf("work") >= 0
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                leftPadding: 8
                                text: setup.reachesWords(one.modelData)
                                textFormat: Text.PlainText
                                color: setup.theme.text
                            }
                        }

                        // When it was synced, in one form for every agenda; warm when its last sync went wrong.
                        Label {
                            visible: !setup.wide && !one.mirror
                            Layout.preferredWidth: setup.labelWidth
                            text: setup.sioul.text("agenda-col-synced")
                            wrapMode: Text.Wrap
                            color: setup.theme.muted
                        }
                        Label {
                            objectName: "agendaRowSynced"
                            visible: setup.wide || !one.mirror
                            Layout.preferredWidth: setup.wide ? setup.columnWidth("synced") : -1
                            Layout.maximumWidth: setup.wide ? setup.columnWidth("synced") : -1
                            Layout.fillWidth: !setup.wide
                            text: one.modelData.synced || ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: one.modelData.synced_warn === true ? setup.theme.warm : setup.theme.muted
                            // An item of it did not reach its server: the words lead to its line (RefusedLog.qml).
                            font.underline: one.modelData.refused === true
                            Accessible.role: one.modelData.refused === true ? Accessible.Button : Accessible.StaticText
                            Accessible.description: (one.modelData.synced_full || "") + (one.modelData.refused === true ? " " + setup.sioul.text("refused-agenda-line") : "")

                            ToolTip.visible: syncedHover.hovered && ((one.modelData.synced_full || "") !== text || one.modelData.refused === true)
                            ToolTip.text: setup.theme.plain((one.modelData.synced_full || "") + (one.modelData.refused === true ? "\n" + setup.sioul.text("refused-agenda-line") : ""))

                            HoverHandler {
                                id: syncedHover

                                cursorShape: one.modelData.refused === true ? Qt.PointingHandCursor : Qt.ArrowCursor
                            }
                            TapHandler {
                                objectName: "agendaRowRefused"
                                enabled: one.modelData.refused === true
                                onTapped: refusedLog.now().show(one.modelData.id)
                            }
                        }

                        // Its card: what needs more room.
                        Button {
                            objectName: "agendaOpen"
                            visible: setup.wide
                            Layout.preferredWidth: setup.columnWidth("details")
                            Layout.maximumWidth: setup.columnWidth("details")
                            flat: true
                            text: setup.sioul.text("agenda-details")
                            Accessible.name: setup.sioul.textWith("agenda-details-of", "name", one.modelData.name)
                            onClicked: setup.openCard(one.modelData.id)
                        }
                    }
                }
            }
        }
    }
    // A new agenda or list, with its owner: made here, and on its server by the next sync;
    // or a calendar subscribed by its address, read by each device (SubscribeForm.qml).
    Flow {
        visible: !setup.making && !setup.subscribing
        Layout.fillWidth: true
        Layout.topMargin: 6
        spacing: 8

        Button {
            objectName: "agendaNew"
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            visible: (setup.view.accounts || []).length > 0
            text: setup.sioul.text(setup.lists ? "task-list-new" : "agenda-new")
            onClicked: {
                making.begin("", "")
                setup.making = true
            }
        }
        Button {
            objectName: "agendaSubscribe"
            visible: !setup.lists
            text: setup.sioul.text("subscribe-open")
            onClicked: setup.askSubscribe("", "", "")
        }
    }
    SubscribeForm {
        id: subscribeForm

        persons: setup.view.persons || ({})
        visible: setup.subscribing
        Layout.fillWidth: true
        // A form keeps a readable width beside the table.
        Layout.maximumWidth: setup.theme.readable
        sioul: setup.sioul
        theme: setup.theme
        onDone: id => {
            setup.subscribing = false
            setup.read()
        }
        onCancelled: setup.subscribing = false
    }
    NewAgendaForm {
        id: making

        tasksOnly: setup.lists
        visible: setup.making
        Layout.fillWidth: true
        Layout.maximumWidth: setup.theme.readable
        sioul: setup.sioul
        theme: setup.theme
        accounts: setup.view.accounts || []
        persons: setup.view.persons || ({})
        onMade: place => {
            setup.making = false
            setup.read()
        }
        onKept: setup.making = false
    }

    // An agenda's card (AgendaCard.qml), made the first time one is opened.
    Later {
        id: agendaCard

        sourceComponent: Component {
            AgendaCard {
                setup: setup
            }
        }
    }

    // Remove…: what it holds, its items moved first or removed with it, the copy set aside (RemovalCard.qml).
    Later {
        id: removalCard

        sourceComponent: Component {
            RemovalCard {
                sioul: setup.sioul
                theme: setup.theme
                onRemoved: setup.read()
            }
        }
    }

    // What did not reach its server, a list's items (RefusedLog.qml): from its "Synced".
    Later {
        id: refusedLog

        sourceComponent: Component {
            RefusedLog {
                sioul: setup.sioul
                theme: setup.theme
                onClosed: setup.read()
            }
        }
    }

    // Whose an agenda is, as a card (shared availability §3.3): a contact typed or completed,
    // its line written in that card on a thread of its own, said with Undo.
    Dialog {
        id: contactDialog

        property string place: ""

        objectName: "agendaContactDialog"
        modal: true
        // A pop-up is no item of the layout it is written in.
        anchors.centerIn: parent // qmllint disable Quick.layout-positioning
        title: setup.sioul.text("together-contact")

        header: DialogHead {
            sioul: setup.sioul
            theme: setup.theme
            title: contactDialog.title
            closes: false
        }

        footer: DialogFoot {
            sioul: setup.sioul
            theme: setup.theme
            mainText: setup.sioul.text("ui-save")
            onAccepted: contactDialog.accept()
            onRejected: contactDialog.reject()
        }

        onAccepted: if (contactField.text.trim() !== "")
            setup.sioul.setAgendaOwner(contactDialog.place, contactField.text)

        AddressField {
            id: contactField

            objectName: "agendaContactField"
            sioul: setup.sioul
            theme: setup.theme
            width: Math.min(360, setup.width - 48)
            onAccepted: contactDialog.accept()
        }
    }
}
