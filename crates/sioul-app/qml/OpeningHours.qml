// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An office's opening hours on its card (Contacts; opening.rs, offices.rs):
// what is true now ("Open until 12:00", "Closed: opens Monday at 9:00"),
// the hours day by day, when it answers the phone if that differs, the
// free line for what Sioul cannot count, and where the hours come from and
// when they were checked. Its buttons: "Look them up…" (only on a card that
// says it is an organisation's or already holds hours: never a person's
// name; nothing sent before the person reads what goes), "Change"
// (OpeningHoursForm.qml) and "Call back…", a task that follows these hours.
// On any other card, one flat link, "This is an office, a shop or a
// practice", marks it as an organisation's (`hoursAct("mark")`), said with Undo
// as the contacts' other changes are; the lookup is offered from then on. Asked of the backend
// (`contact-hours`, made off the window's thread) when the card opens, when the
// contacts change, and each minute while it shows, since what is true now
// moves on. Words from the card or a source are drawn as plain text.
// Hours from the State's directory say both their dates and offer "See its
// page" and "Its site" beside their source; another source's hours that
// differ show under them with "Follow these instead"; several offices of
// the directory are offered quietly, one press each (15 December 2026).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Section {
    id: hours

    required sioul
    required property var window
    // The card's file.
    property string key: ""
    // The card's section, read off the window's thread (`contact-hours`, `offices::contact_hours`);
    // an answer for another card is never taken.
    readonly property Asked hoursAsk: Asked {
        sioul: hours.sioul
        kind: "contact-hours"
        args: hours.key !== "" ? JSON.stringify({ key: hours.key }) : ""
    }
    // What the backend said last for this card: null before it answers, or for a card gone.
    readonly property var shown: hours.key !== "" && hours.hoursAsk.text !== "" && hours.hoursAsk.textKey === hours.hoursAsk.kind + " " + hours.hoursAsk.args ? JSON.parse(hours.hoursAsk.text) : null
    readonly property bool has: hours.shown !== null && (hours.shown.open !== null || hours.shown.phone !== null || (hours.shown.note || "") !== "" || (hours.shown.closed || []).length > 0)
    readonly property bool writable: hours.shown !== null && !hours.shown.read_only
    readonly property bool stale: hours.shown !== null && ((hours.shown.open && hours.shown.open.stale) || (hours.shown.phone && hours.shown.phone.stale))

    // "Change" and "Look them up…" pressed: the page opens their dialog.
    signal changeAsked(var shown)
    signal lookUpAsked(var shown)
    // "Call back…" made its task: {uid} or {error}.
    signal calledBack(var answer)
    // "This is an office…" pressed: {ok} or {error}.
    signal marked(var answer)

    // Its acts (« Rappeler… », « C'est un bureau… », hours followed), made by the forms' thread,
    // never the window's (`hoursAct`, `offices::act`): each asked and not yet answered, by its
    // token, {act, key}. A second press of the same act on the same card while one is asked makes
    // nothing; the answer is said where it was (`calledBack`, `marked`, the card read again), or
    // its problem in the status line once the section shows another card.
    property var pending: ({})
    function asking(name) {
        return Object.keys(hours.pending).some(token => hours.pending[token].act === name && hours.pending[token].key === hours.key)
    }
    function act(name, args) {
        if (hours.key === "" || hours.asking(name))
            return false
        const token = "hours-" + name + " " + hours.key + " " + Date.now()
        const next = Object.assign({}, hours.pending)
        next[token] = { act: name, key: hours.key }
        hours.pending = next
        hours.sioul.hoursAct(token, name, JSON.stringify(Object.assign({ key: hours.key }, args)))
        return true
    }
    function heard(token, text) {
        if (token === "" || !Object.prototype.hasOwnProperty.call(hours.pending, token))
            return
        const asked = hours.pending[token]
        const next = Object.assign({}, hours.pending)
        delete next[token]
        hours.pending = next
        const answer = JSON.parse(text || "{}")
        if (asked.key !== hours.key) {
            if ((answer.error || "") !== "")
                hours.sioul.status = answer.error
            return
        }
        if (asked.act === "call-back")
            hours.calledBack(answer)
        else if (asked.act === "mark")
            hours.marked(answer)
        else {
            if ((answer.error || "") !== "")
                hours.sioul.status = answer.error
            hours.reload()
        }
    }

    // Put away while an act is asked (its card closed: a phone unloads it): each answer left to
    // the window's card host (`CardHost.leftActs`), which says its problem in the status line
    // (review 81 R81-N3).
    Component.onDestruction: {
        const left = Object.keys(hours.pending)
        const host = hours.window ? hours.window.cardHost : null
        if (left.length > 0 && host && typeof host.actsLeft === "function")
            host.actsLeft(left)
    }

    // A second press of "Call back…" within a second, or while one is asked, makes nothing (two
    // quick presses, one task).
    function callBack() {
        if (calledAgain.running || hours.asking("call-back"))
            return
        calledAgain.start()
        hours.act("call-back", {})
    }

    // "This is an office, a shop or a practice": the card marked as an organisation's.
    function mark() {
        hours.act("mark", {})
    }

    // Hours followed by one press (another source's, or one office of several): picked as a
    // lookup's pick writes them, with their source and their dates; read again on the answer.
    function take(found) {
        return hours.act("pick", { found: found })
    }

    function reload() {
        // Its key may come before the backend while the section is made: asked once both are there.
        if (hours.key !== "" && hours.sioul)
            hours.hoursAsk.again()
    }

    objectName: "openingHours"
    title: hours.sioul.text("hours-title")

    onKeyChanged: hours.reload()
    onVisibleChanged: {
        if (hours.visible)
            hours.reload()
    }
    Component.onCompleted: hours.reload()

    Connections {
        target: hours.sioul
        ignoreUnknownSignals: true

        function onContactsChanged() {
            hours.reload()
        }
        function onThingWritten(token, answer) {
            hours.heard(token, answer)
        }
    }
    Timer {
        id: calledAgain

        interval: 1000
    }
    // What is true now changes with the clock.
    Timer {
        interval: 60000
        repeat: true
        running: hours.visible && hours.key !== ""
        onTriggered: hours.reload()
    }

    // No hours yet: no sentence saying so (a card shows what a thing has, never the empty fields it
    // could have, 15 December 2026): « Ajouter des horaires » below says it.

    // When it is open, then when it answers the phone, each the same way.
    Repeater {
        model: hours.shown === null ? [] : [{ part: hours.shown.open, phone: false }, { part: hours.shown.phone, phone: true }].filter(p => p.part !== null && p.part !== undefined)

        delegate: ColumnLayout {
            id: part

            required property var modelData

            Layout.fillWidth: true
            spacing: 4

            Label {
                visible: part.modelData.phone
                Layout.fillWidth: true
                text: hours.sioul.text("hours-phone-title")
                textFormat: Text.PlainText
                font.weight: Font.DemiBold
                color: hours.theme.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Label {
                objectName: part.modelData.phone ? "openingHoursPhoneNow" : "openingHoursNow"
                visible: part.modelData.part.now !== ""
                Layout.fillWidth: true
                text: part.modelData.part.now
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 15
                font.weight: Font.DemiBold
                color: hours.theme.text
            }
            Repeater {
                model: part.modelData.part.lines

                delegate: Label {
                    required property string modelData

                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: hours.theme.text
                }
            }
            // Hours Sioul cannot count: as written, and said so.
            Label {
                visible: part.modelData.part.unread
                Layout.fillWidth: true
                text: part.modelData.part.value
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: hours.theme.text
            }
            // Why it counts none of it, when there is more to say ("Di" in doubt); else that it cannot;
            // public holidays as it reads them, and when Sioul knows none, where to add them.
            Label {
                visible: part.modelData.part.unread || part.modelData.part.lines.length > 0
                Layout.fillWidth: true
                text: part.modelData.part.unread ? (part.modelData.part.doubt || hours.sioul.text("hours-unread")) : hours.sioul.text(!part.modelData.part.holidays_off ? "hours-holidays-open" : hours.shown.holidays_known === false ? "hours-holidays-unknown" : "hours-holidays")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: hours.theme.muted
            }
            Label {
                visible: part.modelData.part.rest.length > 0 && !part.modelData.part.unread
                Layout.fillWidth: true
                text: part.modelData.part.rest.join("; ")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: hours.theme.muted
            }
            Label {
                objectName: part.modelData.phone ? "openingHoursPhoneSource" : "openingHoursSource"
                Layout.fillWidth: true
                text: part.modelData.part.source + (part.modelData.part.stale ? " " + hours.sioul.text("hours-stale") : "")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: hours.theme.muted
            }
            // Beside the source, never a row of their own: the record's page, the office's site.
            HoursLinks {
                sioul: hours.sioul
                theme: hours.theme
                page: part.modelData.part.page || ""
                site: part.modelData.part.site || ""
                prefix: part.modelData.phone ? "openingHoursPhone" : "openingHours"
                Layout.fillWidth: true
            }
        }
    }
    // The days it is closed besides, those still to come: the card's own, then those its hours say.
    Repeater {
        model: hours.shown === null ? [] : [...new Set((hours.shown.closed_lines || []).concat(hours.shown.open ? hours.shown.open.closed || [] : [], hours.shown.phone ? hours.shown.phone.closed || [] : []))]

        delegate: Label {
            required property string modelData
            required property int index

            objectName: "openingHoursClosed" + index
            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: hours.theme.text
        }
    }
    // Another source's hours beside those followed (the State's directory's beside yours): shown, never
    // counted, and followed instead with one press, as a lookup's pick.
    ColumnLayout {
        objectName: "openingHoursOther"
        visible: hours.shown !== null && !!hours.shown.other
        Layout.fillWidth: true
        spacing: 2

        Label {
            objectName: "openingHoursOtherLine"
            Layout.fillWidth: true
            text: hours.shown && hours.shown.other ? hours.sioul.textWith("hours-other-directory", "hours", hours.shown.other.view.lines.length > 0 ? hours.shown.other.view.lines.join("; ") : hours.shown.other.view.value) : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: hours.theme.text
        }
        Label {
            Layout.fillWidth: true
            text: hours.shown && hours.shown.other ? hours.shown.other.view.source : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: hours.theme.muted
        }
        HoursLinks {
            sioul: hours.sioul
            theme: hours.theme
            page: hours.shown && hours.shown.other ? hours.shown.other.view.page || "" : ""
            site: hours.shown && hours.shown.other ? hours.shown.other.view.site || "" : ""
            prefix: "openingHoursOther"
            Layout.fillWidth: true
        }
        Button {
            objectName: "openingHoursFollowOther"
            visible: hours.writable
            flat: true
            text: hours.sioul.text("hours-follow-other")
            onClicked: hours.take(hours.shown.other.follow)
        }
    }
    // Several offices in the State's directory: the choice offered quietly, never a notice.
    ColumnLayout {
        objectName: "openingHoursChoices"
        visible: hours.writable && (hours.shown.choices || []).length > 1
        Layout.fillWidth: true
        spacing: 2

        Label {
            Layout.fillWidth: true
            text: hours.sioul.text("hours-which-office")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: hours.theme.text
        }
        Repeater {
            model: hours.shown === null ? [] : hours.shown.choices || []

            delegate: Button {
                id: choice

                required property var modelData
                required property int index

                objectName: "openingHoursChoice" + index
                Layout.maximumWidth: hours.body.width
                flat: true
                text: choice.modelData.name + (choice.modelData.lines.length > 0 ? " · " + choice.modelData.lines.join("; ") : "")
                Accessible.name: text
                onClicked: hours.take(choice.modelData)

                contentItem: Label {
                    text: choice.text
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: hours.theme.text
                }
            }
        }
    }
    // A card of a book that can only be read: its hours shown, never written here.
    Label {
        objectName: "openingHoursReadOnly"
        visible: hours.shown !== null && hours.shown.read_only === true
        Layout.fillWidth: true
        text: hours.sioul.text("hours-read-only")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 12
        color: hours.theme.muted
    }
    // The free line: shown, never counted.
    Label {
        objectName: "openingHoursNote"
        visible: hours.shown !== null && (hours.shown.note || "") !== ""
        Layout.fillWidth: true
        text: hours.shown ? hours.shown.note || "" : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: hours.theme.text
    }
    // A card that says neither that it is an organisation's nor holds hours: the one link that says
    // it is one, why no lookup in its tooltip rather than a help sentence of its own on the card.
    Flow {
        visible: hours.shown !== null
        Layout.fillWidth: true
        spacing: 6

        Button {
            objectName: "openingHoursLookUp"
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            // Only on a card that says it is an organisation's or holds hours, and that can be written.
            visible: hours.writable && hours.shown.asked !== null
            // From the map with its reference, or old: asked again (places §4).
            text: hours.sioul.text(hours.stale || (hours.shown !== null && (hours.shown.reference || "") !== "") ? "hours-look-up-again" : "hours-look-up")
            icon.name: "edit-find"
            icon.color: hours.theme.text
            onClicked: hours.lookUpAsked(hours.shown)
        }
        Button {
            objectName: "openingHoursChange"
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            visible: hours.writable
            text: hours.sioul.text(hours.has ? "hours-change" : "hours-add")
            icon.name: "document-edit"
            icon.color: hours.theme.text
            onClicked: hours.changeAsked(hours.shown)
        }
        Button {
            objectName: "openingHoursCallBack"
            visible: hours.shown !== null && (hours.shown.numbers || []).length > 0
            text: hours.sioul.text("hours-call-back")
            icon.name: "call-start"
            icon.color: hours.theme.text
            ToolTip.visible: hovered
            ToolTip.text: hours.shown ? hours.theme.plain(hours.sioul.textWith("hours-call-back-help", "name", hours.shown.name)) : ""
            ToolTip.delay: 400
            Accessible.description: ToolTip.text
            onClicked: hours.callBack()
        }
    }
    // Its words are long in French: on their own line, wrapped within the section, never past its edge.
    Button {
        id: markLink

        objectName: "openingHoursMark"
        visible: hours.writable && hours.shown.mark === true
        Layout.maximumWidth: hours.body.width
        flat: true
        text: hours.sioul.text("hours-mark-office")
        Accessible.name: text
        Accessible.description: hours.sioul.text("hours-mark-why")
        ToolTip.visible: hovered
        ToolTip.text: hours.theme.plain(hours.sioul.text("hours-mark-why"))
        ToolTip.delay: 400
        onClicked: hours.mark()

        contentItem: RowLayout {
            spacing: 6

            Icon {
                iconName: "go-next"
                size: 16
            }
            Label {
                Layout.fillWidth: true
                text: markLink.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: hours.theme.text
            }
        }
    }
}
