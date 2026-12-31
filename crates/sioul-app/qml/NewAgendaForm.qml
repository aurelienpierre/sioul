// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The form that makes a calendar, with its owner (several agendas, part 5):
// its account, its name, whether it holds events, tasks or both, its colour,
// whose it is (WhoseFields.qml, the choice of each agenda's row), what it
// is for and when a personal one reaches you. Used by Agenda ⚙ ▸ Your agendas
// ("New agenda…"), by Settings ▸ Extensions, when an extension's agenda
// gets a new calendar (its account and its name proposed, events only), and
// by the Tasks page ("New task list…", tasks only: `tasksOnly`; a Google
// account makes it in Google Tasks). Never on this device by itself: the
// place is chosen in the form (decided 27 November 2026). Made
// here and on its server by the next sync (`servers::make`, which writes its
// owner too, as a row does). `made` gives its place.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: form

    required property var sioul
    required property var theme
    // [{id, name, google}]: the accounts a calendar can be made on (`agenda::setup`'s `accounts`).
    property var accounts: []
    // The people it may be given to (`agenda::setup`'s `persons`).
    property var persons: ({})
    // For an extension's agenda: events alone, its tasks not offered.
    property bool eventsOnly: false
    // A list of tasks alone (the Tasks page): events not offered.
    property bool tasksOnly: false
    // Cancel offered (a form shown in place of nothing, the Tasks page's first list: none).
    property bool offersCancel: true
    property string problem: ""
    property string colour: form.colours[0]
    // Whose it is, until Make (WhoseFields.qml): "me", "program", one of your people
    // (`sioul:person/<id>`) or "contact", then the words typed, or the card they came from.
    property string owner: "me"
    property string contact: ""
    property string card: ""
    readonly property string ownerSaid: form.owner !== "contact" ? form.owner : form.card !== "" ? form.card : form.contact.trim()
    readonly property var colours: ["#4c6b5c", "#3f6f8f", "#7a5c99", "#b07d3f", "#a3504f", "#5f7f3a", "#5b6470", "#c06c8d"]
    readonly property var account: form.accounts[accountChoice.currentIndex] || null

    // Made: its place. Kept: nothing made.
    signal made(string place)
    signal kept

    // Opened afresh: on `account` (by id, "" the first) and named `name`. An agenda still asked
    // by the form as it was is no longer this form's: its answer only says its problem (`leftToken`).
    function begin(account, name) {
        if (form.making !== "") {
            form.leftToken = form.making
            form.making = ""
        }
        accountChoice.currentIndex = Math.max(0, form.accounts.findIndex(a => a.id === account))
        newName.text = name || ""
        newEvents.checked = !form.tasksOnly
        newTasks.checked = form.tasksOnly
        form.colour = form.colours[0]
        form.owner = "me"
        form.contact = ""
        form.card = ""
        newWork.checked = false
        newAdmin.checked = true
        newHousehold.checked = true
        newLeisure.checked = true
        newReaches.currentIndex = 0
        form.problem = ""
    }

    // Sioul's window, with its own properties (its locale), for the person's form.
    function sioulWindow(): var {
        return form.Window.window
    }

    // The agenda asked of the forms' thread (`agendaAct("new")`, `servers::make`), never made on
    // the window's: its token until its answer ("" none).
    // A second Make while it is asked makes nothing. `leftToken`: one asked before the form
    // was opened afresh.
    property string making: ""
    // An answer it still waits for (its make, one asked before it was
    // opened again): its host keeps it loaded until then, hidden if need be (review 81 R81-N3).
    readonly property bool asking: form.making !== "" || form.leftToken !== ""
    property string leftToken: ""
    function make() {
        if (form.making !== "" || form.account === null)
            return
        const areas = [[newWork, "work"], [newAdmin, "admin"], [newHousehold, "household"], [newLeisure, "leisure"]].filter(p => p[0].checked).map(p => p[1]).join("+")
        form.problem = ""
        form.making = "agenda-new " + Date.now()
        form.sioul.agendaAct(form.making, "new", JSON.stringify({ account: form.account.id, name: newName.text.trim(), colour: form.colour, events: !form.tasksOnly && (form.eventsOnly || newEvents.checked), tasks: !form.eventsOnly && (form.tasksOnly || (newTasks.enabled && newTasks.checked)), owner: form.ownerSaid, area: areas, reaches: newWork.checked || newReaches.currentIndex === 0 ? "" : newReaches.choices[newReaches.currentIndex] }))
    }
    function madeHeard(text) {
        const answer = JSON.parse(text || "{}")
        form.problem = answer.problem || ""
        // A form kept hidden while asked (its host opened another): its problem said in the
        // status line, where it is seen (review 83 R83-5).
        if (form.problem !== "" && !form.visible)
            form.sioul.status = form.problem
        if (form.problem === "") {
            newName.text = ""
            form.made(answer.place)
        }
        // Cleared last: a host that keeps the form while it is `asking` lets it go only once
        // all of its answer is said (review 81 R81-N3).
        form.making = ""
    }

    spacing: form.theme.labelGap

    Label {
        text: form.sioul.text("agenda-new-account")
        color: form.theme.text
    }
    PlainComboBox {
        id: accountChoice

        objectName: "agendaNewAccount"
        Layout.fillWidth: true
        model: form.accounts.map(a => form.theme.plain(a.name))
        // Where it will be kept, its icon beside each: this device only, or a server.
        whereKept: form.accounts.map(a => a.kept || null)
        Accessible.name: form.sioul.text("agenda-new-account")
    }
    TextField {
        id: newName

        objectName: "agendaNewName"
        Layout.fillWidth: true
        placeholderText: form.sioul.text("agenda-new-name")
        Accessible.name: placeholderText
    }
    Flow {
        visible: !form.eventsOnly && !form.tasksOnly
        Layout.fillWidth: true
        spacing: form.theme.gap

        CheckBox {
            id: newEvents

            text: form.sioul.text("agenda-new-events")
            checked: true
        }
        CheckBox {
            id: newTasks

            // Google's task lists are Google Tasks': a Google agenda holds events.
            enabled: !(form.account && form.account.google)
            text: form.sioul.text("agenda-new-tasks")
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: form.theme.labelGap

        Repeater {
            model: form.colours

            delegate: Rectangle {
                id: swatch

                required property string modelData

                width: 26
                height: 26
                radius: 13
                color: swatch.modelData
                border.width: form.colour === swatch.modelData ? 3 : 0
                border.color: form.theme.text
                Accessible.role: Accessible.Button
                Accessible.name: form.sioul.text("agenda-colour") + " " + swatch.modelData

                TapHandler {
                    onTapped: form.colour = swatch.modelData
                }
            }
        }
    }
    // Whose it is: the one choice of each agenda's row, kept until Make.
    WhoseFields {
        objectName: "agendaNewWhose"
        Layout.fillWidth: true
        sioul: form.sioul
        theme: form.theme
        people: (form.persons || {}).someone || []
        owner: form.owner
        contact: form.contact
        onOwnerChosen: owner => form.owner = owner
        onContactGiven: words => {
            form.contact = words
            form.card = ""
        }
        // Their side card over the form, wherever it shows (NewPersonCard.qml, review 62
        // R62-6), chosen once made (`thingMade`).
        onNewPersonAsked: {
            form.personAsker = "agenda-person-" + Date.now()
            newPersonCard.now().start({ relation: "", asker: form.personAsker })
        }
    }
    Flow {
        id: newAreas

        Layout.fillWidth: true
        spacing: form.theme.gap

        CheckBox {
            id: newWork

            text: form.sioul.text("area-work")
        }
        CheckBox {
            id: newAdmin

            text: form.sioul.text("area-admin")
            checked: true
        }
        CheckBox {
            id: newHousehold

            text: form.sioul.text("area-household")
            checked: true
        }
        CheckBox {
            id: newLeisure

            text: form.sioul.text("area-leisure")
            checked: true
        }
    }
    // A personal one: all day, or outside work hours; one for work follows the work hours.
    PlainComboBox {
        id: newReaches

        readonly property var choices: ["all-day", "outside-work"]

        objectName: "agendaNewReaches"
        visible: !newWork.checked
        Layout.fillWidth: true
        model: choices.map(r => form.sioul.text("agenda-reaches-" + r))
        Accessible.name: form.sioul.text("agenda-reaches")
    }
    Label {
        visible: form.problem !== ""
        Layout.fillWidth: true
        text: form.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.warm
    }
    // Cancel, then the main action, as every dialog's foot has them (docs/qt-quick.md, rule 15).
    RowLayout {
        Layout.alignment: Qt.AlignRight
        spacing: form.theme.rowGap

        Button {
            objectName: "agendaNewKeep"
            visible: form.offersCancel
            // While its make is asked, Cancel would cancel nothing (review 81 R81-N3).
            enabled: form.making === ""
            text: form.sioul.text("ui-cancel")
            onClicked: form.kept()
        }
        Button {
            objectName: "agendaNewMake"
            highlighted: true
            enabled: newName.text.trim() !== "" && form.ownerSaid !== "" && form.account !== null && form.making === ""
            text: form.sioul.text(form.tasksOnly ? "task-make-list" : "agenda-new-make")
            onClicked: form.make()
        }
    }

    // The new person's card, made the first time « New person… » is pressed.
    Later {
        id: newPersonCard

        sourceComponent: Component {
            NewPersonCard {
                sioul: form.sioul
                theme: form.theme
                window: form.sioulWindow()
            }
        }
    }

    // The new person's card, open or not; null before its first « New person… » (the tests).
    function personCard() {
        return newPersonCard.item
    }

    // A person made from « New person… » on their side card: chosen for the new agenda (the
    // token its card begins with this ask).
    property string personAsker: ""
    Connections {
        target: form.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            if (token !== "" && token === form.making) {
                form.madeHeard(answer)
                return
            }
            // Asked by the form as it was before it was opened again: its problem said in the
            // status line.
            if (token !== "" && token === form.leftToken) {
                form.leftToken = ""
                const problem = JSON.parse(answer || "{}").problem || ""
                if (problem !== "")
                    form.sioul.status = problem
            }
        }

        function onThingMade(token, answer) {
            const read = JSON.parse(answer || "{}")
            if (form.personAsker === "" || read.kind !== "person" || (read.id || "") === "" || !token.startsWith(form.personAsker + "-"))
                return
            form.personAsker = ""
            form.owner = "sioul:person/" + read.id
        }
    }
}
