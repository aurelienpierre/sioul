// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The form that makes a calendar, with its role (several agendas, part 5):
// its account, its name, whether it holds events, tasks or both, its colour,
// whose it is (WhoseFields.qml, the control of each agenda's line), what it
// is for and when a personal one reaches you. Used by Agenda ⚙ ▸ Your agendas
// ("New agenda…"), by Settings ▸ Extensions, when an extension's agenda
// gets a new calendar (its account and its name proposed, events only), and
// by the Tasks page ("New task list…", tasks only: `tasksOnly`; a Google
// account makes it in Google Tasks). Never on this device by itself: the
// place is chosen in the form (decided 27 November 2026). Made
// here and on its server by the next sync (`servers::make`, which writes the
// role's fields, `agendas::set_field`); a person chosen in the list is
// written as the line writes it (`personAct("agenda-person")`). `made` gives its place.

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
    // The persons each role may name (`agenda::setup`'s `persons`).
    property var persons: ({})
    // For an extension's agenda: events alone, its tasks not offered.
    property bool eventsOnly: false
    // A list of tasks alone (the Tasks page): events not offered.
    property bool tasksOnly: false
    // Cancel offered (a form shown in place of nothing, the Tasks page's first list: none).
    property bool offersCancel: true
    property string problem: ""
    property string colour: form.colours[0]
    // Whose it is, until Make: the role, the person chosen, a shared one's name.
    property string whose: "yours"
    property string personId: ""
    property string name: ""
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
            form.leftFor = form.makingFor
            form.making = ""
            form.makingFor = ""
        }
        accountChoice.currentIndex = Math.max(0, form.accounts.findIndex(a => a.id === account))
        newName.text = name || ""
        newEvents.checked = !form.tasksOnly
        newTasks.checked = form.tasksOnly
        form.colour = form.colours[0]
        form.whose = "yours"
        form.personId = ""
        form.name = ""
        newWork.checked = false
        newAdmin.checked = true
        newLeisure.checked = true
        newReaches.currentIndex = 0
        form.problem = ""
    }

    // Sioul's window, with its own properties (its locale), for the person's form.
    function sioulWindow(): var {
        return form.Window.window
    }

    // The agenda asked of the forms' thread (`agendaAct("new")`, `servers::make`), never made on
    // the window's: its token until its answer ("" none), and the person chosen when Make was
    // pressed. A second Make while it is asked makes nothing. `leftToken`: one asked before the form
    // was opened afresh.
    property string making: ""
    property string makingFor: ""
    // An answer it still waits for (its make, the person written on it, one asked before it was
    // opened again): its host keeps it loaded until then, hidden if need be (review 81 R81-N3).
    readonly property bool asking: form.making !== "" || form.leftToken !== "" || form.leftPersonAsked !== "" || form.personAsked !== ""
    property string leftToken: ""
    // The person chosen for `leftToken`, and the token of their writing on the agenda it made.
    property string leftFor: ""
    property string leftPersonAsked: ""
    function make() {
        if (form.making !== "" || form.account === null)
            return
        const areas = [[newWork, "work"], [newAdmin, "admin"], [newLeisure, "leisure"]].filter(p => p[0].checked).map(p => p[1]).join("+")
        const named = form.whose !== "yours" && form.personId === ""
        form.problem = ""
        form.making = "agenda-new " + Date.now()
        form.makingFor = form.whose !== "yours" ? form.personId : ""
        form.sioul.agendaAct(form.making, "new", JSON.stringify({ account: form.account.id, name: newName.text.trim(), colour: form.colour, events: !form.tasksOnly && (form.eventsOnly || newEvents.checked), tasks: !form.eventsOnly && (form.tasksOnly || (newTasks.enabled && newTasks.checked)), whose: form.whose, person: named ? form.name : "", area: areas, reaches: newWork.checked || newReaches.currentIndex === 0 ? "" : newReaches.choices[newReaches.currentIndex] }))
    }
    function madeHeard(text) {
        const answer = JSON.parse(text || "{}")
        const person = form.makingFor
        form.problem = answer.problem || ""
        // A form kept hidden while asked (its host opened another): its problem said in the
        // status line, where it is seen (review 83 R83-5).
        if (form.problem !== "" && !form.visible)
            form.sioul.status = form.problem
        if (form.problem === "") {
            // One of your people chosen: written as the agenda's line writes it.
            if (person !== "")
                form.choosePerson(answer.place, person)
            newName.text = ""
            form.made(answer.place)
        }
        // Cleared last: a host that keeps the form while it is `asking` lets it go only once
        // all of its answer is said (review 81 R81-N3).
        form.making = ""
        form.makingFor = ""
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
    // Whose it is: the control of each agenda's line, its answers kept until Make.
    WhoseFields {
        objectName: "agendaNewWhose"
        Layout.fillWidth: true
        sioul: form.sioul
        theme: form.theme
        persons: form.persons
        whose: form.whose
        personId: form.personId
        name: form.name
        onWhoseChosen: whose => {
            form.whose = whose
            form.personId = ""
        }
        onPersonChosen: id => form.personId = id
        onNameGiven: name => form.name = name
        // Their side card over the form, wherever it shows (NewPersonCard.qml, review 62
        // R62-6), chosen once made (`thingMade`).
        onNewPersonAsked: relation => {
            form.personAsker = "agenda-person-" + Date.now()
            newPersonCard.now().start({ relation: relation, asker: form.personAsker })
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
            enabled: newName.text.trim() !== "" && form.account !== null && form.making === ""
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
    // The person chosen written for the agenda made, by the forms' thread
    // (`personAct("agenda-person")`, review 63 R63-10): what went wrong said on its answer.
    property string personAsked: ""
    function choosePerson(place, person) {
        form.personAsked = "agenda-person " + place + " " + Date.now()
        form.sioul.personAct(form.personAsked, "agenda-person", JSON.stringify({ place: place, field: "person", person: person }))
    }
    Connections {
        target: form.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            if (token !== "" && token === form.making) {
                form.madeHeard(answer)
                return
            }
            // Asked by the form as it was before it was opened again: its problem said in the
            // status line; made, the person chosen when it was asked written on it all the same
            // (review 81 R81-1), its own problem said there too.
            if (token !== "" && token === form.leftToken) {
                const read = JSON.parse(answer || "{}")
                const person = form.leftFor
                form.leftToken = ""
                form.leftFor = ""
                if ((read.problem || "") !== "" && !((read.problem || "") === "" && (read.place || "") !== ""))
                    form.sioul.status = read.problem
                else if (person !== "" && (read.problem || "") === "" && (read.place || "") !== "") {
                    form.leftPersonAsked = "agenda-person " + read.place + " " + Date.now()
                    form.sioul.personAct(form.leftPersonAsked, "agenda-person", JSON.stringify({ place: read.place, field: "person", person: person }))
                }
                return
            }
            if (token !== "" && token === form.leftPersonAsked) {
                form.leftPersonAsked = ""
                const problem = JSON.parse(answer || "{}").problem || ""
                if (problem !== "")
                    form.sioul.status = problem
                return
            }
            if (token === "" || token !== form.personAsked)
                return
            form.personAsked = ""
            form.problem = JSON.parse(answer || "{}").problem || ""
            if (form.problem !== "" && !form.visible)
                form.sioul.status = form.problem
        }

        function onThingMade(token, answer) {
            const read = JSON.parse(answer || "{}")
            if (form.personAsker === "" || read.kind !== "person" || (read.id || "") === "" || !token.startsWith(form.personAsker + "-"))
                return
            form.personAsker = ""
            form.personId = read.id
        }
    }
}
