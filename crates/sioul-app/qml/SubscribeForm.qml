// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Your agendas ▸ "Subscribe to a calendar…" (calendars by their
// address, 18 November 2026): a field for the address (https:// or
// webcal://), two lines saying where Moodle and PRONOTE show theirs, in the
// words of their own screens; or one of the official calendars of holidays
// (23 November 2026, `subscribed::offer`): the person's country's first, its
// public holidays then its school holidays; "Another country…" for the
// others, chosen by their names; where the person's country has none here,
// one sentence says so and the others are offered at once. Then its name,
// whose it is (a child's timetable goes to that child), what it is for, and
// whether it holds holidays: public ones count as your days off unless you
// say not, school ones do not unless you say so; the Ministry's school
// holidays begin after class. A calendar of events may be said your own busy
// time as it is added, off unless ticked, as its line says it afterwards
// (`engagements`, F41); a calendar of holidays never shows it. The address is a setting like any other,
// typed once and carried to your other devices; each device reads it by
// itself (`subscriptions::subscribe`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: form

    required property var sioul
    required property var theme
    // `subscriptions::officials`: {home, home_name, countries: [{code, name}],
    // officials: [{id, country, holidays, name, hint, url, after_class, taken}]}, the person's country first.
    property var offer: ({})
    property var officials: []
    property string problem: ""
    // The official calendar chosen, its id; "" an address typed.
    property string official: ""
    // The country whose official calendars show; "" none chosen yet.
    property string country: ""
    // The countries offered to choose from: "Another country…" pressed, or the person's own has none here.
    property bool elsewhere: false
    // The persons each role may name (`agenda::setup`'s `persons`), and whose it is until Subscribe
    // (WhoseFields.qml, the control of each agenda's line): the role, the person chosen, a name typed.
    property var persons: ({})
    property string whose: "yours"
    property string personId: ""
    property string personName: ""
    // Another person's (a partner's, another parent's, a co-worker's): never your busy time.
    readonly property bool anothers: ["partner", "parent", "someone"].indexOf(form.whose) >= 0
    readonly property var kinds: ["", "public", "school"]
    readonly property var countries: form.offer.countries || []
    readonly property string home: form.offer.home || ""
    // The person's country has official calendars here: offered first.
    readonly property bool homeHas: form.home !== "" && form.countries.length > 0 && form.countries[0].code === form.home
    readonly property var shown: form.officials.filter(o => o.country === form.country)
    readonly property var publics: form.shown.filter(o => o.holidays === "public")
    readonly property var schools: form.shown.filter(o => o.holidays === "school")

    // Subscribed: its id; or put away.
    signal done(string id)
    signal cancelled

    // Opened again: the official calendars read, the person's country's shown, every field emptied.
    // A subscription still asked by the form as it was is no longer this form's: its answer only
    // says its problem (`leftToken`).
    property string leftToken: ""
    // The person chosen for `leftToken`, and the token of their writing on the subscription it made.
    property string leftFor: ""
    property string leftPersonAsked: ""
    function begin() {
        if (form.making !== "") {
            form.leftToken = form.making
            form.leftFor = form.makingFor
            form.making = ""
            form.makingFor = ""
        }
        form.countryChosen = false
        form.offerAsk.again()
        form.offerTook()
        form.problem = ""
        form.official = ""
        address.text = ""
        name.text = ""
        publicChoice.currentIndex = 0
        schoolChoice.currentIndex = 0
        kind.currentIndex = 0
        form.whose = "yours"
        form.personId = ""
        form.personName = ""
        daysOff.checked = true
        afterClass.checked = false
        busy.checked = false
        address.forceActiveFocus()
    }

    // Opened from a contact card's « Lire » (shared availability, design §3.2): its address
    // filled in, and someone else's, by the card's name; a copy on this device, nothing on a server.
    function fill(url, owner) {
        form.begin()
        address.text = url
        name.text = owner
        form.whose = "someone"
        form.personName = owner
        name.forceActiveFocus()
    }

    // The official calendars offered, read off the window's thread (`subscribe-officials`,
    // `subscriptions::officials`), taken when they come: the list always; the country shown only
    // while the person has chosen none since the form opened (`countryChosen`), so that an answer
    // coming late never takes the person's choice away.
    readonly property Asked offerAsk: Asked {
        sioul: form.sioul
        kind: "subscribe-officials"
        args: "{}"
        onArrived: form.offerTook()
    }
    property bool countryChosen: false
    function offerTook() {
        let offer = {}
        try {
            offer = JSON.parse(form.offerAsk.text || "{}")
        } catch (e) {
            offer = {}
        }
        form.offer = offer
        form.officials = offer.officials || []
        if (form.countryChosen)
            return
        form.elsewhere = !form.homeHas
        form.country = form.homeHas ? form.home : ""
        countryChoice.currentIndex = 0
    }

    // Another country's calendars: none chosen until one is, the person's own among the countries.
    function showCountry(code) {
        form.countryChosen = true
        form.country = code
        publicChoice.currentIndex = 0
        schoolChoice.currentIndex = 0
    }

    // An official calendar chosen: its address, its name and its kind filled in.
    function choose(item) {
        if (!item)
            return
        form.official = item.id
        address.text = item.url
        name.text = item.name
        kind.currentIndex = form.kinds.indexOf(item.holidays)
        daysOff.checked = item.holidays === "public"
        // As its publisher shapes them: the Ministry's school holidays begin after class.
        afterClass.checked = item.holidays === "school" && item.after_class === true
    }

    // Sioul's window, with its own properties (its locale), for the person's form.
    function sioulWindow(): var {
        return form.Window.window
    }

    // The subscription asked of the forms' thread (`agendaAct("subscribe")`,
    // `subscriptions::subscribe`), never made on the window's: its token until its answer ("" none),
    // and the person chosen when it was pressed. A second press while it is asked makes nothing.
    property string making: ""
    property string makingFor: ""
    function make() {
        if (form.making !== "")
            return
        const holidays = form.kinds[kind.currentIndex]
        const areas = [[work, "work"], [admin, "admin"], [leisure, "leisure"]].filter(p => p[0].checked).map(p => p[1]).join("+")
        const asked = {
            url: address.text.trim(),
            name: name.text.trim(),
            holidays: holidays,
            days_off: holidays === "" ? null : daysOff.checked,
            after_class: holidays === "school" ? afterClass.checked : null,
            engagements: holidays === "" ? busy.checked && !form.anothers : null,
            id: form.official,
            whose: form.whose,
            person: form.whose !== "yours" && form.personId === "" ? form.personName : "",
            area: areas
        }
        form.problem = ""
        form.making = "agenda-subscribe " + Date.now()
        form.makingFor = form.whose !== "yours" ? form.personId : ""
        form.sioul.agendaAct(form.making, "subscribe", JSON.stringify(asked))
    }
    function subscribedHeard(text) {
        const answer = JSON.parse(text || "{}")
        const person = form.makingFor
        form.making = ""
        form.makingFor = ""
        form.problem = answer.id ? "" : (answer.problem || "")
        // One of your people chosen: written as the agenda's line writes it.
        if (answer.id && person !== "")
            form.choosePerson("subscribed/" + answer.id, person)
        if (answer.id)
            form.done(answer.id)
    }

    objectName: "subscribeForm"
    spacing: 6

    Label {
        Layout.fillWidth: true
        text: form.sioul.text("subscribe-title")
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: form.theme.text
        Accessible.role: Accessible.Heading
    }
    Label {
        text: form.sioul.text("subscribe-address")
        color: form.theme.text
    }
    TextField {
        id: address

        objectName: "subscribeAddress"
        Layout.fillWidth: true
        placeholderText: form.sioul.text("subscribe-address-hint")
        inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
        Accessible.name: form.sioul.text("subscribe-address")
        // Typed by hand: no longer the official one chosen.
        onTextEdited: form.official = ""
    }
    // Where Moodle and PRONOTE show their address, in their own screens' words.
    Label {
        objectName: "subscribeWhereMoodle"
        Layout.fillWidth: true
        text: form.sioul.text("subscribe-where-moodle")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.muted
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 4

        Label {
            objectName: "subscribeWherePronote"
            Layout.fillWidth: true
            text: form.sioul.text("subscribe-where-pronote-short")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.muted
        }
        ManualButton {
            sioul: form.sioul
            theme: form.theme
            notes: [{ text: form.sioul.text("subscribe-where-pronote") }]
        }
    }
    // The official calendars: for the person's country ("France"), by country, or none for theirs.
    Label {
        objectName: "subscribeOfficial"
        visible: form.countries.length > 0
        Layout.fillWidth: true
        Layout.topMargin: 4
        text: !form.elsewhere ? form.sioul.textWith("subscribe-official", "country", form.offer.home_name || "") : form.home !== "" && !form.homeHas ? form.sioul.textWith("subscribe-official-none", "country", form.offer.home_name || "") : form.sioul.text("subscribe-official-by-country")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.text
    }
    PlainComboBox {
        id: countryChoice

        objectName: "subscribeCountry"
        visible: form.elsewhere && form.countries.length > 0
        Layout.fillWidth: true
        model: [form.sioul.text("subscribe-choose-country")].concat(form.countries.map(c => form.theme.plain(c.name)))
        Accessible.name: form.sioul.text("subscribe-choose-country")
        onActivated: index => form.showCountry(index > 0 ? form.countries[index - 1].code : "")
    }
    PlainComboBox {
        id: publicChoice

        objectName: "subscribePublic"
        visible: form.publics.length > 0
        Layout.fillWidth: true
        model: [form.sioul.text("subscribe-choose-public")].concat(form.publics.map(o => form.theme.plain(o.name)))
        Accessible.name: form.sioul.text("subscribe-choose-public")
        onActivated: index => {
            if (index > 0) {
                schoolChoice.currentIndex = 0
                form.choose(form.publics[index - 1])
            }
        }
    }
    PlainComboBox {
        id: schoolChoice

        objectName: "subscribeSchool"
        visible: form.schools.length > 0
        Layout.fillWidth: true
        model: [form.sioul.text("subscribe-choose-school")].concat(form.schools.map(o => form.theme.plain(o.name)))
        Accessible.name: form.sioul.text("subscribe-choose-school")
        onActivated: index => {
            if (index > 0) {
                publicChoice.currentIndex = 0
                form.choose(form.schools[index - 1])
            }
        }
    }
    // A zone's académies, under its name.
    Label {
        readonly property var chosen: schoolChoice.currentIndex > 0 ? form.schools[schoolChoice.currentIndex - 1] : null

        visible: chosen !== null && chosen.hint !== ""
        Layout.fillWidth: true
        text: chosen ? chosen.hint : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.muted
    }
    Button {
        objectName: "subscribeAnotherCountry"
        visible: !form.elsewhere && form.countries.length > 1
        flat: true
        text: form.sioul.text("subscribe-another-country")
        onClicked: {
            form.elsewhere = true
            countryChoice.currentIndex = 0
            form.showCountry("")
        }
    }
    TextField {
        id: name

        objectName: "subscribeName"
        Layout.fillWidth: true
        placeholderText: form.sioul.text("subscribe-name")
        Accessible.name: placeholderText
    }
    // Whose it is: a child's timetable goes to that child, a co-worker's agenda to them.
    WhoseFields {
        objectName: "subscribeWhose"
        Layout.fillWidth: true
        sioul: form.sioul
        theme: form.theme
        persons: form.persons
        whose: form.whose
        personId: form.personId
        name: form.personName
        onWhoseChosen: whose => {
            form.whose = whose
            form.personId = ""
        }
        onPersonChosen: id => form.personId = id
        onNameGiven: name => form.personName = name
        // Their side card over the form, wherever it shows (NewPersonCard.qml, review 62
        // R62-6), chosen once made (`thingMade`).
        onNewPersonAsked: relation => {
            form.personAsker = "agenda-person-" + Date.now()
            newPersonCard.now().start({ relation: relation, asker: form.personAsker })
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 12

        CheckBox {
            id: work

            text: form.sioul.text("area-work")
        }
        CheckBox {
            id: admin

            text: form.sioul.text("area-admin")
            checked: true
        }
        CheckBox {
            id: leisure

            text: form.sioul.text("area-leisure")
            checked: true
        }
    }
    PlainComboBox {
        id: kind

        objectName: "subscribeKind"
        Layout.fillWidth: true
        model: form.kinds.map(k => form.sioul.text("subscribe-holidays-" + (k === "" ? "none" : k)))
        Accessible.name: form.sioul.text("subscribe-holidays")
        onActivated: index => {
            daysOff.checked = form.kinds[index] === "public"
            const chosen = form.officials.find(o => o.id === form.official)
            afterClass.checked = form.kinds[index] === "school" && chosen !== undefined && chosen.after_class === true
        }
    }
    WrapCheckBox {
        id: daysOff

        objectName: "subscribeDaysOff"
        visible: kind.currentIndex > 0
        Layout.fillWidth: true
        text: form.sioul.text("subscribe-days-off")
    }
    // Its events your own busy time: a calendar of events alone, off unless ticked (F41).
    RowLayout {
        visible: kind.currentIndex === 0 && !form.anothers
        Layout.fillWidth: true
        spacing: 4

        WrapCheckBox {
            id: busy

            objectName: "subscribeBusy"
            // Not for another person's: never your time.
            Layout.fillWidth: true
            text: form.sioul.text("agenda-busy-time")
        }
        ManualButton {
            sioul: form.sioul
            theme: form.theme
            about: form.sioul.text("agenda-busy-time")
            notes: [busy.visible ? { text: form.sioul.text("agenda-busy-time-help") } : null]
        }
    }
    // What it does, under it: the same line as on its line in Your agendas and an extension's switch.
    WrapCheckBox {
        id: afterClass

        objectName: "subscribeAfterClass"
        visible: form.kinds[kind.currentIndex] === "school"
        Layout.fillWidth: true
        text: form.sioul.text("subscribe-after-class")
    }
    Label {
        objectName: "subscribeProblem"
        visible: form.problem !== ""
        Layout.fillWidth: true
        text: form.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.warm
    }
    Flow {
        Layout.fillWidth: true
        spacing: 8

        Button {
            objectName: "subscribeMake"
            enabled: address.text.trim() !== "" && form.making === ""
            text: form.sioul.text("subscribe-make")
            onClicked: form.make()
        }
        Button {
            objectName: "subscribeCancel"
            flat: true
            // While its subscription is asked, Cancel would cancel nothing (review 81 R81-N3).
            enabled: form.making === ""
            text: form.sioul.text("agenda-keep")
            onClicked: form.cancelled()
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

    // A person made from « New person… » on their side card: chosen for the new calendar (the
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
                form.subscribedHeard(answer)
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
                if ((read.problem || "") !== "" && !((read.id || "") !== ""))
                    form.sioul.status = read.problem
                else if (person !== "" && (read.id || "") !== "") {
                    form.leftPersonAsked = "agenda-person " + "subscribed/" + read.id + " " + Date.now()
                    form.sioul.personAct(form.leftPersonAsked, "agenda-person", JSON.stringify({ place: "subscribed/" + read.id, field: "person", person: person }))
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
