// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A date asked's card, where you are (the unified agenda, part 4): a
// letter's (its date asked, its appointment), a contract's last day to give
// notice, a paper's last valid day, a planned payment, an invoice you
// issued, a prescription's dates. Read by its kind and key
// (`ask("dated-card")` → `dated::card`), in the words its own page says; its mark filled
// within seven days. Edit opens that thing's own form: a letter's dates while
// it has neither its task nor its event (then theirs), the paper's, the
// contract's, the budget line's; an invoice is its own record, said so; a
// prescription's form is Health's. Its own actions beside: See the scan, its
// task, Into the agenda, Done; Plan the renewal; Paid; Fetched today. Read
// (`dated-card`) and its actions made (`datedAct`) off the window's thread.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

CardFrame {
    id: card

    required property var window
    // Its kind as `dated::Kind` writes it ("letter", "notice"…) and its key.
    property string kind: ""
    property string key: ""
    // What `dated::card` read: {there, kind, key, title, mark, when, filled, lines, edit, item, …};
    // null until its answer comes.
    property var shown: null
    readonly property bool there: card.shown !== null && card.shown.there === true
    property string problem: ""
    // Its record, read off the window's thread (`dated-card`, `dated::card`): an answer for
    // another thing is never taken.
    readonly property Asked datedAsk: Asked {
        sioul: card.sioul
        kind: "dated-card"
        args: card.kind !== "" && card.key !== "" ? JSON.stringify({ kind: card.kind, key: card.key }) : ""
        onArrived: card.took()
    }

    function read() {
        card.problem = ""
        if (card.kind === "" || card.key === "") {
            card.shown = null
            return
        }
        // Another thing than the one shown: nothing of the old one meanwhile.
        if (card.datedAsk.textKey !== card.datedAsk.kind + " " + card.datedAsk.args)
            card.shown = null
        card.datedAsk.again()
    }

    function took() {
        const ask = card.datedAsk
        if (ask.text === "" || ask.args === "" || ask.textKey !== ask.kind + " " + ask.args)
            return
        card.shown = JSON.parse(ask.text)
        if (card.there)
            card.host.named("", card.shown.title)
    }

    // Written: read again, and the agenda's marks follow.
    function written(problem) {
        card.problem = problem || ""
        if (card.problem === "") {
            card.read()
            card.window.agendaAgain()
        }
    }

    onKindChanged: Qt.callLater(card.read)
    onKeyChanged: Qt.callLater(card.read)
    Component.onCompleted: card.read()

    Connections {
        target: card.sioul

        function onAgendaChanged() {
            if (card.visible)
                card.read()
        }
    }

    // « Make a person of “…” », made by the forms' thread (`personAct("make-person-of")`, review
    // 63 R63-10). Each asked and not yet answered, by its token: the thing it was asked from
    // (kind and key). Said on its own answer as the card's other acts are (`written`) while the
    // card still shows that thing; once the card moved to another, its problem goes to the
    // status line and the new thing's button is free (review 69 R69-4).
    property var personPending: ({})
    readonly property bool personAsking: Object.keys(card.personPending).some(token => card.personPending[token] === card.kind + " " + card.key)
    function makePerson(name) {
        if (card.personAsking)
            return
        const token = "make-person-of " + card.key + " " + Date.now()
        const pending = Object.assign({}, card.personPending)
        pending[token] = card.kind + " " + card.key
        card.personPending = pending
        card.sioul.personAct(token, "make-person-of", JSON.stringify({ name: name }))
    }
    function personHeard(token, text) {
        if (token === "" || !Object.prototype.hasOwnProperty.call(card.personPending, token))
            return
        const from = card.personPending[token]
        const pending = Object.assign({}, card.personPending)
        delete pending[token]
        card.personPending = pending
        const problem = JSON.parse(text || "{}").problem || ""
        if (from === card.kind + " " + card.key)
            card.written(problem)
        else if (problem !== "")
            card.sioul.status = problem
        else
            card.window.agendaAgain()
    }
    // Its own actions (a letter's task, its appointment, Done; a paper's renewal; an invoice
    // paid; a prescription fetched), made by the forms' thread, never the window's (`datedAct`,
    // `dated::act`). Each asked and not yet answered, by its token: {act, from}, the thing it was
    // asked from. A second press of the same action on the same thing while one is asked makes
    // nothing. Its answer is said by `written` while the card still shows that thing (Done closes
    // the card); else its problem goes to the status line and the agenda's marks follow. A card
    // put away while one is asked (a phone unloads it) leaves its answers to its host
    // (`CardHost.leftActs`), which says them the same way.
    property var actPending: ({})
    function acting(act) {
        return Object.keys(card.actPending).some(token => card.actPending[token].act === act && card.actPending[token].from === card.kind + " " + card.key)
    }
    function act(act, args) {
        if (card.acting(act))
            return
        const token = "dated " + act + " " + card.key + " " + Date.now()
        const pending = Object.assign({}, card.actPending)
        pending[token] = { act: act, from: card.kind + " " + card.key }
        card.actPending = pending
        card.sioul.datedAct(token, act, JSON.stringify(args))
    }
    function actHeard(token, text) {
        if (token === "" || !Object.prototype.hasOwnProperty.call(card.actPending, token))
            return
        const asked = card.actPending[token]
        const pending = Object.assign({}, card.actPending)
        delete pending[token]
        card.actPending = pending
        const problem = JSON.parse(text || "{}").problem || ""
        if (asked.from !== card.kind + " " + card.key) {
            if (problem !== "")
                card.sioul.status = problem
            else
                card.window.agendaAgain()
        } else if (asked.act === "letter-done") {
            card.problem = problem
            if (problem === "") {
                card.window.agendaAgain()
                card.host.close()
            }
        } else {
            card.written(problem)
        }
    }
    Component.onDestruction: {
        const left = Object.keys(card.actPending).concat(Object.keys(card.personPending))
        if (left.length > 0 && card.host && typeof card.host.actsLeft === "function")
            card.host.actsLeft(left)
    }

    Connections {
        target: card.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            card.personHeard(token, answer)
            card.actHeard(token, answer)
        }
    }

    function edit() {
        if (!card.there)
            return
        const s = card.shown
        if (s.edit === "letter-dates")
            letterForm.now().edit(s.key, s.item)
        else if (s.edit === "task" && s.task)
            card.host.follow({ kind: "task", owner: s.task })
        else if (s.edit === "event" && s.event)
            card.host.follow({ kind: "event", srcKey: s.event.key, srcStart: s.event.start })
        else if (s.edit === "paper")
            card.host.follow({ kind: "paper", itemId: s.item.id })
        else if (s.edit === "contract")
            card.host.follow({ kind: "contract", itemId: s.item.id })
        else if (s.edit === "line")
            lineForm.now().begin(s.item)
        else if (s.edit === "health")
            card.window.openThing({ kind: "health", uri: "", key: "" })
    }

    iconName: "milestone"
    // The thing the date is of, by its type's mark and word, as on its own card; a prescription by its own word.
    typeKind: ({ "letter": "letter", "letter-appointment": "letter", "notice": "contract", "paper": "paper", "payment": "movement", "invoice": "invoice", "prescription-ends": "prescription", "runs-out": "prescription" })[card.kind] || ""
    typeWord: card.typeKind === "prescription" ? card.sioul.text("health-field-prescription") : ""
    manual: "agenda#dates"
    dot: card.theme.accent
    title: card.there ? card.shown.title : card.shown !== null ? card.sioul.text("card-gone") : ""
    when: card.there ? card.shown.when : ""
    editable: card.there && card.shown.edit !== "none"
    why: card.there ? card.shown.why || "" : ""
    // The light cards (15 December 2026): its title fixed, its own actions at the top, the
    // links toolbar at the bottom for a date that is a thing of its own (a paper, a contract,
    // a letter, an invoice, a budget's line). Not deleted from here: greyed, with why.
    light: true
    toolSource: card.there && card.thing !== "" ? { uri: card.thing, kind: card.kind, key: card.key, title: card.shown.title } : null
    onEditAsked: card.edit()

    // Its mark and its words: filled within seven days, outlined beyond.
    RowLayout {
        visible: card.there && card.shown.mark !== ""
        Layout.fillWidth: true
        spacing: 8

        Rectangle {
            objectName: "datedMark"
            Layout.alignment: Qt.AlignVCenter
            implicitWidth: 9
            implicitHeight: 9
            rotation: 45
            color: card.there && card.shown.filled ? card.theme.text : "transparent"
            border.color: card.theme.text
            border.width: 1
        }
        CopyText {
            Layout.fillWidth: true
            sioul: card.sioul
            theme: card.theme
            kind: "date"
            text: card.there ? card.shown.mark : ""
            wrapMode: TextEdit.Wrap
        }
    }
    // Its lines (a paper's holder, a letter's amount and dates, an invoice's total), each
    // selected and copied (CopyText.qml).
    Repeater {
        model: card.there ? card.shown.lines || [] : []

        delegate: CopyText {
            required property string modelData

            objectName: "datedLine"
            Layout.fillWidth: true
            sioul: card.sioul
            theme: card.theme
            text: modelData
            wrapMode: TextEdit.Wrap
        }
    }
    // A letter's dates are read from its scan: they count until you correct them.
    CopyText {
        sioul: card.sioul
        theme: card.theme
        activeFocusOnTab: false
        copyButton: false
        visible: card.there && card.shown.read === true && card.shown.edit === "letter-dates"
        Layout.fillWidth: true
        text: card.sioul.text("dated-letter-dates-why")
        wrapMode: TextEdit.Wrap
        color: card.theme.muted
    }
    CopyText {
        sioul: card.sioul
        theme: card.theme
        activeFocusOnTab: false
        copyButton: false
        visible: card.problem !== ""
        Layout.fillWidth: true
        text: card.problem
        wrapMode: TextEdit.Wrap
        color: card.theme.text
    }

    actions: [
        // A letter: its page (the Letters page, main.qml's `openLetter`), its scan, its task, its appointment, done.
        Button {
            visible: card.there && (card.kind === "letter" || card.kind === "letter-appointment")
            flat: true
            text: card.sioul.text("letters-its-page")
            onClicked: card.window.openLetter(card.key)
        },
        Button {
            visible: card.there && (card.kind === "letter" || card.kind === "letter-appointment") && (card.shown.file || "") !== ""
            flat: true
            text: card.sioul.text("letters-scan")
            // A program never, its folder instead (main.qml, `openFile`).
            onClicked: card.window.openFile(card.theme.fileUrl(card.shown.file))
        },
        Button {
            objectName: "datedLetterTask"
            visible: card.there && (card.kind === "letter" || card.kind === "letter-appointment") && (card.shown.can_task || (card.shown.task || "") !== "")
            flat: true
            text: card.sioul.text(card.there && (card.shown.task || "") !== "" ? "letters-task-made" : "letters-task")
            onClicked: {
                if ((card.shown.task || "") !== "")
                    card.host.follow({ kind: "task", owner: card.shown.task })
                else
                    card.act("letter-task", { id: card.key })
            }
        },
        Button {
            objectName: "datedLetterEvent"
            visible: card.there && (card.kind === "letter" || card.kind === "letter-appointment") && card.shown.into_agenda === true
            flat: true
            text: card.sioul.text("letters-event")
            onClicked: card.act("letter-event", { id: card.key })
        },
        Button {
            objectName: "datedLetterDone"
            visible: card.there && (card.kind === "letter" || card.kind === "letter-appointment")
            flat: true
            text: card.sioul.text("letters-done")
            onClicked: card.act("letter-done", { id: card.key, project: card.shown.project || "" })
        },
        // A paper: its renewal, its file.
        Button {
            objectName: "datedRenewal"
            visible: card.there && card.kind === "paper" && (card.shown.can_renew === true || (card.shown.renewal || "") !== "")
            enabled: card.there && card.shown.can_renew === true
            flat: true
            text: card.sioul.text(card.there && (card.shown.renewal || "") !== "" ? "papers-renewal-planned" : "papers-plan-renewal")
            onClicked: card.act("plan-renewal", { id: card.key })
        },
        Button {
            visible: card.there && card.kind === "paper" && card.shown.file_there === true
            flat: true
            text: card.sioul.text("ui-open")
            // A program never, its folder instead (main.qml, `openFile`).
            onClicked: card.window.openFile(card.theme.fileUrl(card.shown.file))
        },
        // A holder text that names nobody of your household: made a person, once, in place (docs/persons.md).
        WrapButton {
            objectName: "datedMakePerson"
            width: Math.min(implicitWidth, parent.width)
            visible: card.there && card.kind === "paper" && (card.shown.texts || []).length > 0
            flat: true
            text: card.there && (card.shown.texts || []).length > 0 ? card.theme.plain(card.sioul.textWith("person-make", "name", card.shown.texts[0])) : ""
            enabled: !card.personAsking
            onClicked: card.makePerson(card.shown.texts[0])
        },
        // An invoice: paid, with Undo in the status line.
        Button {
            objectName: "datedPaid"
            visible: card.there && card.kind === "invoice" && card.shown.paid !== true
            flat: true
            text: card.sioul.text("dated-paid")
            onClicked: card.act("invoice-paid", { number: card.shown.number, paid: true })
        },
        // A prescription: fetched today; its form is Health's.
        Button {
            objectName: "datedRefilled"
            visible: card.there && (card.kind === "prescription-ends" || card.kind === "runs-out") && card.shown.fetched_today !== true
            flat: true
            text: card.sioul.text("health-refilled")
            onClicked: card.act("refilled", { id: card.key })
        },
        // A contract's or a payment's page: Stop it…, its budget.
        Button {
            visible: card.there && (card.kind === "notice" || card.kind === "payment")
            flat: true
            text: card.sioul.text("dated-open-page")
            onClicked: card.window.openPage(card.kind === "notice" ? "contract" : "budget", card.key)
        }
    ]

    // What it is, by its address, for its ties: "" for a date that is no thing of its own.
    readonly property string thing: {
        const of = { "paper": "sioul:paper/", "notice": "sioul:contract/", "letter": "sioul:letter/", "letter-appointment": "sioul:letter/", "invoice": "sioul:invoice/" }
        if (card.kind === "payment")
            return card.key
        return of[card.kind] !== undefined && card.key !== "" ? of[card.kind] + encodeURIComponent(card.key) : ""
    }

    Later {
        id: letterForm

        sourceComponent: Component {
            LetterDatesForm {
                sioul: card.sioul
                theme: card.theme
                onSaved: card.written("")
            }
        }
    }
    Later {
        id: lineForm

        sourceComponent: Component {
            LineDialog {
                sioul: card.sioul
                theme: card.theme
                window: card.window
                onChanged: card.written("")
            }
        }
    }
}
