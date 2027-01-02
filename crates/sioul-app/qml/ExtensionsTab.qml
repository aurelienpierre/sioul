// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Extensions (docs/extensions.md): what the list offers, each in
// one short sentence (its whole description folded under « More about it »),
// with what it brings, the sites it talks to and whether it keeps a
// sign-in, said before anything is enabled; then Enable, Sign in…, its state
// and its last problem in one sentence with that problem's own detail under
// it, Details… (the last lines of its log), the version that runs here and
// the one offered (Update to version …, or Take the update when it asks for
// more), each agenda it brought (a pupil's
// timetable) with the calendar of yours its lessons go into, chosen here
// (`extensionCalendar`), each set of contacts it brought (a business's
// clients) with the address book of yours they go into (`extensionBook`) and,
// where it says they are your clients, **They are not my clients**
// (`extensionClients`) and the way back,
// each account it brought with the bank account card its lines go into,
// each set of tasks it brought (issues assigned to you) with the task list of
// yours they go into or "Not brought" (`extensionList`), Disable, Remove (which asks whether to take its lessons out of your
// calendars, and says its contacts stay), and the yes an update asks when it
// wants more.
// At its head, when this device reads another list than Sioul's: which (a file
// by its name and its folder), why it could not be read, the question asked
// once before anything is read from an address set here, and Back to Sioul's
// list (the address taken out by the settings' writer, with Undo). At its
// foot, the list in use (its number, when it was read, its origin checked),
// where Sioul's own is read from, Read the list again, and Another list… (an
// address or a file's whole path, written by the settings' writer, then the
// question at the head before anything is read); Update all when
// several updates wait, one question first when some ask for more. Under it,
// the private lists trusted on this device, each with Forget this list, and
// Add a private list… (an address pasted, read for a look, then trusted).
// Opening it reads the list (`extensionsPage`); the view comes back as
// `sioul.extensions` (extensions.rs). A sign-in that needs a choice first (a
// platform) asks it here (`extensionChoices`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: tab

    required property var sioul
    required property var theme

    readonly property var view: {
        const text = tab.sioul.extensions
        return text ? JSON.parse(text) : { offers: [], calendars: [], where: "", problem: "", reading: true }
    }

    // The questions and the credentials form, over the window (their tests reach them so).
    readonly property alias removeDialog: removing
    readonly property alias chooseDialog: choosing
    readonly property alias signInFormDialog: signingIn
    readonly property alias logDialog: logCard
    readonly property alias updateAllDialog: updatingAll

    implicitHeight: column.implicitHeight
    Component.onCompleted: tab.sioul.extensionsPage()

    // The agenda whose new calendar is being made ("<extension>/<agenda>"), and what
    // Agenda ⚙ knows to make one (`agenda::setup`: its accounts, the persons each role may name).
    // An extension's every field, empty: what a section reads for the moment a shorter list
    // takes its place away, before it goes.
    readonly property var blank: ({ id: "", name: "", about: "", summary: "", more: false, version: "", brings: "", sites: "", signIn: "", line: "", detail: "", unusable: "", problem: "", waiting: "",
            usable: false, installed: false, enabled: false, signedIn: false, needsSignIn: false, running: false, warn: false, agendas: [], sets: [], taskSets: [] })

    // The private lists' part of the view (`extensions::private_json`): those trusted here, those set
    // and not yet trusted, and a pasted one being looked at; the address being pasted, the list being forgotten.
    readonly property var privateLists: tab.view.private || ({ trusted: [], asked: [], preview: null })
    property bool pasting: false
    property string forgetting: ""
    // « Another list… » open, and why the address typed was refused (the settings' writer's words).
    property bool choosingList: false
    property string listRefused: ""

    // The address typed under « Another list… », written by the settings' writer
    // (`extensions::set_list`); nothing is read from it before the question at the head.
    function useList() {
        if (anotherAddress.text.trim() === "")
            return
        tab.listRefused = tab.sioul.setSetting("extensions.manifest", JSON.stringify(anotherAddress.text.trim())) || ""
    }

    property string making: ""
    // The account it is made on.
    property string makingOn: ""
    property var setup: ({ accounts: [], persons: {} })
    // The agendas' setup the new calendar's form offers (its accounts, whose it may be), read off
    // the window's thread (`ask("agendas-setup")`), said each time (a person made meanwhile).
    readonly property Asked setupAsk: Asked {
        sioul: tab.sioul
        kind: "agendas-setup"
        direct: () => typeof tab.sioul.agendasSetup === "function" ? tab.sioul.agendasSetup() || "{}" : "{}"
        onArrived: text => tab.setup = JSON.parse(text || "{}")
    }
    // A new address book or task list asked for a set ("book:<extension>/<set>" or
    // "list:<extension>/<set>"), and the account it goes on: made only under the name
    // typed, never one Sioul chooses (the hard rule of 3 December 2026).
    property string naming: ""
    property string namingOn: ""

    // The name typed for a new address book or list, sent as "new:<account>/<name>".
    function named(kind, id, setId, name) {
        const choice = "new:" + tab.namingOn + "/" + name.trim()
        tab.naming = ""
        if (kind === "book")
            tab.sioul.extensionBook(id, setId, choice)
        else
            tab.sioul.extensionList(id, setId, choice)
    }

    // A calendar chosen for an agenda: kept, unless it is "Choose…" or the one already chosen.
    // A new one is made first with the form of Agenda ⚙'s New agenda… (NewAgendaForm.qml),
    // which asks whose it is; once made, it is the one chosen.
    function choose(id, agenda, choice) {
        if (choice.indexOf("new:") === 0) {
            tab.setupAsk.againSaid()
            tab.makingOn = choice.slice(4)
            tab.making = id + "/" + agenda.id
            return
        }
        tab.making = ""
        if (choice !== "" && choice !== "place:" + agenda.place)
            tab.sioul.extensionCalendar(id, agenda.id, choice)
    }

    // An address book chosen for a set of contacts: the same.
    function chooseBook(id, contactSet, choice) {
        if (choice.indexOf("new:") === 0) {
            tab.namingOn = choice.slice(4)
            tab.naming = "book:" + id + "/" + contactSet.id
            return
        }
        tab.naming = ""
        if (choice !== "" && choice !== "place:" + contactSet.place)
            tab.sioul.extensionBook(id, contactSet.id, choice)
    }

    // A bank account card chosen for an account it brings, or "" for not taken in: kept, unless it is
    // the one already chosen; a new card asks its name first.
    function chooseAccount(id, moneySet, choice) {
        if (choice === "new:") {
            tab.naming = "account:" + id + "/" + moneySet.id
            return
        }
        tab.naming = ""
        const now = moneySet.place === "" ? "" : "place:" + moneySet.place
        if (choice !== now)
            tab.sioul.extensionAccount(id, moneySet.id, choice)
    }

    // A task list chosen for a set of tasks, or "" for not brought: kept, unless it is the one already chosen.
    function chooseList(id, taskSet, choice) {
        if (choice.indexOf("new:") === 0) {
            tab.namingOn = choice.slice(4)
            tab.naming = "list:" + id + "/" + taskSet.id
            return
        }
        tab.naming = ""
        const now = taskSet.place === "" ? "" : "place:" + taskSet.place
        if (choice !== now)
            tab.sioul.extensionList(id, taskSet.id, choice)
    }

    ColumnLayout {
        id: column

        width: tab.width
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: tab.sioul.text("extensions-intro-short")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.muted
            }
            ManualButton {
                sioul: tab.sioul
                theme: tab.theme
                about: tab.sioul.text("settings-tab-extensions")
                notes: [{ text: tab.sioul.text("extensions-intro") }]
            }
        }
        Label {
            Layout.fillWidth: true
            visible: text !== ""
            text: tab.view.reading ? tab.sioul.text("extensions-reading") : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }
        Label {
            objectName: "extensionsProblem"
            Layout.fillWidth: true
            visible: text !== ""
            text: tab.view.problem || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.warm
        }
        // Another list than Sioul's, trusted here: which one (« List read: … »).
        Label {
            objectName: "extensionsListRead"
            Layout.fillWidth: true
            visible: text !== ""
            text: tab.view.listRead || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        // The list's address set on this device, other than the repository's: asked once, nothing read before.
        Label {
            objectName: "extensionsTrust"
            Layout.fillWidth: true
            visible: text !== ""
            text: tab.view.trust || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        Flow {
            Layout.fillWidth: true
            // From the view, never from its buttons' own visibility, which a hidden row hides too.
            visible: (tab.view.trust || "") !== "" || tab.view.own === false
            spacing: 8

            Button {
                objectName: "extensionsTrustSource"
                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                visible: (tab.view.trust || "") !== ""
                enabled: !tab.view.reading
                text: tab.sioul.text("extensions-trust")
                onClicked: tab.sioul.extensionsTrustSource(tab.view.trustAddress || "")
            }
            // Back to Sioul's list: the address taken out of this device's settings, with Undo.
            Button {
                objectName: "extensionsBack"
                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                visible: tab.view.own === false
                text: tab.sioul.text("extensions-back")
                onClicked: tab.sioul.setSetting("extensions.manifest", JSON.stringify(""))
            }
        }
        Label {
            Layout.fillWidth: true
            visible: !tab.view.reading && tab.view.offers.length === 0
            text: tab.sioul.text("extensions-none")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        // Several updates offered: all taken at once, those that ask for more after one question.
        Button {
            objectName: "extensionsUpdateAll"
            visible: (tab.view.updates || 0) >= 2
            text: tab.theme.plain(tab.view.updateAll || "")
            onClicked: {
                if ((tab.view.asks || []).length > 0)
                    updatingAll.open()
                else
                    tab.sioul.extensionsUpdateAll()
            }
        }

        // Counted, not the list itself: a list read again (each choice made below brings a
        // new one) would make every section again, the page's height falling to nothing
        // for a moment and its scroll sent back to the top (reported on 3 December 2026).
        // Each section reads its extension by its place, and stays.
        Repeater {
            model: (tab.view.offers || []).length

            delegate: Section {
                id: offer

                required property int index
                readonly property var modelData: (tab.view.offers || [])[offer.index] || tab.blank

                objectName: "extension:" + offer.modelData.id
                Layout.fillWidth: true
                Layout.topMargin: 14
                theme: tab.theme
                title: tab.theme.plain(offer.modelData.name)
                body.spacing: 8

                // One short sentence (the manifest's summary, else its description's first sentence);
                // the whole description folded under « More about it », folded each time the page is made.
                Label {
                    objectName: "extensionSummary:" + offer.modelData.id
                    Layout.fillWidth: true
                    text: offer.modelData.summary || offer.modelData.about
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
                Fold {
                    objectName: "extensionMore:" + offer.modelData.id
                    Layout.fillWidth: true
                    visible: offer.modelData.more === true
                    theme: tab.theme
                    title: tab.sioul.text("extension-more-about")

                    Label {
                        objectName: "extensionAbout:" + offer.modelData.id
                        Layout.fillWidth: true
                        text: offer.modelData.about
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.text
                    }
                }
                // What it brings, the sites it talks to, whether it keeps a sign-in: said before anything is enabled.
                Repeater {
                    model: 3

                    delegate: Label {
                        required property int index
                        readonly property string modelData: [offer.modelData.brings, offer.modelData.sites, offer.modelData.signIn][index] || ""

                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.muted
                    }
                }
                Label {
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: offer.modelData.running ? tab.sioul.text("extension-running") : offer.modelData.line
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
                // The version that runs here, and the one offered when it differs.
                Label {
                    objectName: "extensionVersion:" + offer.modelData.id
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: offer.modelData.versionLine || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
                Repeater {
                    model: 3

                    delegate: Label {
                        required property int index
                        readonly property string modelData: [offer.modelData.unusable, offer.modelData.problem, offer.modelData.waiting][index] || ""

                        Layout.fillWidth: true
                        visible: modelData !== ""
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.warm
                    }
                }
                // Its last problem's own detail, under its sentence: the extension's words, in
                // English as it writes them, short; the rest of its log behind Details….
                Label {
                    objectName: "extensionDetail:" + offer.modelData.id
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: offer.modelData.detail || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
                // Each agenda it brought: its name as the extension gave it (plain text, never
                // Sioul's voice), where its lessons go and how it went, and the calendar chosen.
                Repeater {
                    model: (offer.modelData.agendas || []).length

                    delegate: ColumnLayout {
                        id: agenda

                        required property int index
                        readonly property var modelData: (offer.modelData.agendas || [])[agenda.index] || ({})
                        // "Choose…", then a new calendar on each account, then the calendars of yours that may be written.
                        readonly property var choices: [{ choice: "", label: tab.sioul.text("extension-calendar-choose") }].concat(tab.view.calendars || [])

                        objectName: "extensionAgenda:" + agenda.modelData.id
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: agenda.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.bold: true
                            color: tab.theme.text
                        }
                        Label {
                            objectName: "extensionAgendaLine:" + agenda.modelData.id
                            Layout.fillWidth: true
                            text: agenda.modelData.line
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: agenda.modelData.warn ? tab.theme.warm : tab.theme.muted
                        }
                        // Whose the calendar chosen is, in words: said in Agenda ⚙ ▸ Your agendas
                        // (or in the form that made it), never chosen here.
                        Label {
                            objectName: "extensionAgendaWhose:" + agenda.modelData.id
                            Layout.fillWidth: true
                            visible: text !== ""
                            text: agenda.modelData.whose || ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: tab.theme.muted
                        }
                        // Every calendar of yours that holds events, each saying whose it is (as the
                        // agendas' table says it); one the extension cannot write (its server's word,
                        // a subscription, Sioul's busy times, not on this device) listed last, its
                        // reason under it, not to be chosen (26 November 2026).
                        PlainComboBox {
                            id: calendarChoice

                            readonly property int chosenAt: Math.max(0, agenda.choices.findIndex(c => c.choice === "place:" + agenda.modelData.place))

                            objectName: "extensionCalendar:" + agenda.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            textRole: "label"
                            model: agenda.choices.map(c => Object.assign({}, c, { label: tab.theme.plain(c.label) }))
                            // Where each is kept, its icon beside it: this device only, or a server.
                            whereKept: agenda.choices.map(c => c.kept || null)
                            currentIndex: calendarChoice.chosenAt
                            Accessible.name: tab.sioul.textWith("extension-calendar-for", "name", agenda.modelData.name)
                            onActivated: index => {
                                // One that cannot be chosen chooses nothing: the box goes back to the one chosen.
                                if (agenda.choices[index].closed) {
                                    calendarChoice.currentIndex = Qt.binding(() => calendarChoice.chosenAt)
                                    return
                                }
                                tab.choose(offer.modelData.id, agenda.modelData, agenda.choices[index].choice)
                            }

                            delegate: ItemDelegate {
                                id: calendarLine

                                required property var modelData
                                required property int index

                                objectName: "extensionCalendarLine:" + agenda.modelData.id + ":" + calendarLine.index
                                width: ListView.view.width
                                enabled: !calendarLine.modelData.closed
                                highlighted: calendarChoice.highlightedIndex === calendarLine.index
                                Accessible.name: [calendarLine.modelData.label, calendarLine.modelData.kept ? calendarLine.modelData.kept.words : "", calendarLine.modelData.whose, calendarLine.modelData.why].filter(t => t).join(", ")

                                contentItem: ColumnLayout {
                                    spacing: 0

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6

                                        // Where it is kept: this device only, or a server (28 November 2026).
                                        PlaceMark {
                                            objectName: "extensionCalendarPlace:" + calendarLine.index
                                            kept: calendarLine.modelData.kept || null
                                        }
                                        Label {
                                            Layout.fillWidth: true
                                            text: calendarLine.modelData.label
                                            textFormat: Text.PlainText
                                            elide: Text.ElideRight
                                            font.weight: calendarChoice.currentIndex === calendarLine.index ? Font.DemiBold : Font.Normal
                                            color: calendarLine.enabled ? tab.theme.text : tab.theme.muted
                                        }
                                    }
                                    Label {
                                        objectName: "extensionCalendarWhose:" + calendarLine.index
                                        Layout.fillWidth: true
                                        visible: text !== ""
                                        text: calendarLine.modelData.whose || ""
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        font.pixelSize: 12
                                        color: tab.theme.muted
                                    }
                                    Label {
                                        objectName: "extensionCalendarWhy:" + calendarLine.index
                                        Layout.fillWidth: true
                                        visible: text !== ""
                                        text: calendarLine.modelData.why || ""
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.pixelSize: 12
                                        color: tab.theme.muted
                                    }
                                }
                            }
                        }
                        // Your own word on that agenda (read only, its availability only) does not
                        // keep the extension out: said here, with where it is changed.
                        Label {
                            objectName: "extensionCalendarKept:" + agenda.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            visible: text !== ""
                            text: agenda.modelData.kept || ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: tab.theme.muted
                        }
                        // A new calendar for it: Agenda ⚙'s form, its account and its name proposed, events only.
                        // Kept loaded, hidden, while its make is asked after another agenda's form
                        // opened: its answer still chooses the calendar made (review 81 R81-N3).
                        Loader {
                            id: newCalendarLoader

                            readonly property string key: offer.modelData.id + "/" + agenda.modelData.id
                            // Its form's make asked, said by the form (`asking`): a plain flag, so that
                            // `active` reads no property of the item it makes (review 83 R83-N1).
                            property bool held: false

                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            active: tab.making === newCalendarLoader.key || newCalendarLoader.held
                            visible: tab.making === newCalendarLoader.key

                            Connections {
                                target: newCalendarLoader.item
                                ignoreUnknownSignals: true

                                function onAskingChanged() {
                                    newCalendarLoader.held = (newCalendarLoader.item as NewAgendaForm).asking
                                }
                            }

                            sourceComponent: NewAgendaForm {
                                id: newCalendar

                                objectName: "extensionNewCalendar:" + agenda.modelData.id
                                sioul: tab.sioul
                                theme: tab.theme
                                accounts: tab.setup.accounts || []
                                persons: tab.setup.persons || ({})
                                eventsOnly: true
                                // Its name typed by the person: none given (3 December 2026).
                                Component.onCompleted: newCalendar.begin(tab.makingOn, "")
                                onMade: place => {
                                    if (tab.making === newCalendarLoader.key)
                                        tab.making = ""
                                    tab.sioul.extensionCalendar(offer.modelData.id, agenda.modelData.id, "place:" + place)
                                }
                                onKept: {
                                    if (tab.making === newCalendarLoader.key)
                                        tab.making = ""
                                    calendarChoice.currentIndex = Qt.binding(() => Math.max(0, agenda.choices.findIndex(c => c.choice === "place:" + agenda.modelData.place)))
                                }
                            }
                        }
                    }
                }
                // Each set of contacts it brought: its name as the extension gave it (plain text,
                // never Sioul's voice), where its contacts go and how it went, and the address book chosen.
                Repeater {
                    model: (offer.modelData.sets || []).length

                    delegate: ColumnLayout {
                        id: contactSet

                        required property int index
                        readonly property var modelData: (offer.modelData.sets || [])[contactSet.index] || ({})
                        // "Choose…", then a new address book on each account, then the address books of yours that may be written.
                        readonly property var choices: [{ choice: "", label: tab.sioul.text("extension-book-choose") }].concat(tab.view.books || [])

                        objectName: "extensionSet:" + contactSet.modelData.id
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: contactSet.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.bold: true
                            color: tab.theme.text
                        }
                        Label {
                            objectName: "extensionSetLine:" + contactSet.modelData.id
                            Layout.fillWidth: true
                            text: contactSet.modelData.line
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: contactSet.modelData.warn ? tab.theme.warm : tab.theme.muted
                        }
                        PlainComboBox {
                            objectName: "extensionBook:" + contactSet.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            model: contactSet.choices.map(c => tab.theme.plain(c.label))
                            // Where each is kept, its icon beside it: this device only, or a server.
                            whereKept: contactSet.choices.map(c => c.kept || null)
                            currentIndex: Math.max(0, contactSet.choices.findIndex(c => c.choice === "place:" + contactSet.modelData.place))
                            Accessible.name: tab.sioul.textWith("extension-book-for", "name", contactSet.modelData.name)
                            onActivated: index => tab.chooseBook(offer.modelData.id, contactSet.modelData, contactSet.choices[index].choice)
                        }
                        RowLayout {
                            visible: tab.naming === "book:" + offer.modelData.id + "/" + contactSet.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            spacing: 6

                            TextField {
                                id: bookName

                                objectName: "extensionBookName:" + contactSet.modelData.id
                                Layout.fillWidth: true
                                placeholderText: tab.sioul.text("books-new-name")
                                Accessible.name: placeholderText
                            }
                            Button {
                                objectName: "extensionBookMake:" + contactSet.modelData.id
                                enabled: bookName.text.trim() !== ""
                                text: tab.sioul.text("books-make")
                                onClicked: tab.named("book", offer.modelData.id, contactSet.modelData.id, bookName.text)
                            }
                            Button {
                                flat: true
                                text: tab.sioul.text("ui-cancel")
                                onClicked: tab.naming = ""
                            }
                        }
                        // Whose clients they are, where the extension says they are the person's, and the way back.
                        Flow {
                            id: theirs

                            readonly property var said: contactSet.modelData.clients || null

                            visible: theirs.said !== null
                            Layout.fillWidth: true
                            spacing: 6

                            Label {
                                objectName: "extensionClientsLine:" + contactSet.modelData.id
                                width: Math.min(implicitWidth, theirs.width)
                                height: Math.max(implicitHeight, theirsButton.visible && y === theirsButton.y ? theirsButton.height : 0)
                                verticalAlignment: Text.AlignVCenter
                                text: theirs.said ? theirs.said.line : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: tab.theme.muted
                            }
                            Button {
                                id: theirsButton

                                objectName: "extensionClients:" + contactSet.modelData.id
                                flat: true
                                text: tab.theme.plain(theirs.said ? theirs.said.button : "")
                                Accessible.name: text + ": " + contactSet.modelData.name
                                onClicked: tab.sioul.extensionClients(offer.modelData.id, contactSet.modelData.id, theirs.said.mine)
                            }
                        }
                    }
                }
                // Its invoices: kept in Budgets ▸ Invoices, read only, with how many and when (no place to choose).
                Label {
                    objectName: "extensionInvoicesLine:" + offer.modelData.id
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    visible: text !== ""
                    text: offer.modelData.invoicesLine || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: offer.modelData.invoicesWarn ? tab.theme.warm : tab.theme.muted
                }
                // Each account it brought: its name as the extension gave it (plain text, never Sioul's
                // voice), where its lines go and how it went, and the bank account card chosen or "Not taken in".
                Repeater {
                    model: (offer.modelData.moneySets || []).length

                    delegate: ColumnLayout {
                        id: moneySet

                        required property int index
                        readonly property var modelData: (offer.modelData.moneySets || [])[moneySet.index] || ({})
                        // "Not taken in", your bank account cards, then a new card under a name you type.
                        readonly property var choices: tab.view.cards || []

                        objectName: "extensionMoney:" + moneySet.modelData.id
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: moneySet.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.bold: true
                            color: tab.theme.text
                        }
                        Label {
                            objectName: "extensionMoneyLine:" + moneySet.modelData.id
                            Layout.fillWidth: true
                            text: moneySet.modelData.line
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: moneySet.modelData.warn ? tab.theme.warm : tab.theme.muted
                        }
                        ComboBox {
                            objectName: "extensionAccount:" + moneySet.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            model: moneySet.choices.map(c => tab.theme.plain(c.label))
                            currentIndex: Math.max(0, moneySet.choices.findIndex(c => c.choice === (moneySet.modelData.place === "" ? "" : "place:" + moneySet.modelData.place)))
                            Accessible.name: tab.sioul.textWith("extension-account-for", "name", moneySet.modelData.name)
                            onActivated: index => tab.chooseAccount(offer.modelData.id, moneySet.modelData, moneySet.choices[index].choice)
                        }
                        RowLayout {
                            visible: tab.naming === "account:" + offer.modelData.id + "/" + moneySet.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            spacing: 6

                            TextField {
                                id: cardName

                                objectName: "extensionAccountName:" + moneySet.modelData.id
                                Layout.fillWidth: true
                                placeholderText: tab.sioul.text("extension-account-name")
                                Accessible.name: placeholderText
                            }
                            Button {
                                objectName: "extensionAccountMake:" + moneySet.modelData.id
                                enabled: cardName.text.trim() !== ""
                                text: tab.sioul.text("extension-account-make")
                                onClicked: {
                                    tab.naming = ""
                                    tab.sioul.extensionAccount(offer.modelData.id, moneySet.modelData.id, "new:" + cardName.text.trim())
                                }
                            }
                            Button {
                                flat: true
                                text: tab.sioul.text("ui-cancel")
                                onClicked: tab.naming = ""
                            }
                        }
                    }
                }
                // Each set of tasks it brought: its name as the extension gave it (plain text, never
                // Sioul's voice), where its tasks go and how it went, and the list chosen or "Not brought".
                Repeater {
                    model: (offer.modelData.taskSets || []).length

                    delegate: ColumnLayout {
                        id: taskSet

                        required property int index
                        readonly property var modelData: (offer.modelData.taskSets || [])[taskSet.index] || ({})
                        // "Not brought", the task lists of yours that may receive them, then a new list on each account.
                        readonly property var choices: tab.view.lists || []

                        objectName: "extensionTasks:" + taskSet.modelData.id
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: taskSet.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.bold: true
                            color: tab.theme.text
                        }
                        Label {
                            objectName: "extensionTasksLine:" + taskSet.modelData.id
                            Layout.fillWidth: true
                            text: taskSet.modelData.line
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: taskSet.modelData.warn ? tab.theme.warm : tab.theme.muted
                        }
                        ComboBox {
                            objectName: "extensionList:" + taskSet.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            model: taskSet.choices.map(c => tab.theme.plain(c.label))
                            currentIndex: Math.max(0, taskSet.choices.findIndex(c => c.choice === (taskSet.modelData.place === "" ? "" : "place:" + taskSet.modelData.place)))
                            Accessible.name: tab.sioul.textWith("extension-list-for", "name", taskSet.modelData.name)
                            onActivated: index => tab.chooseList(offer.modelData.id, taskSet.modelData, taskSet.choices[index].choice)
                        }
                        RowLayout {
                            visible: tab.naming === "list:" + offer.modelData.id + "/" + taskSet.modelData.id
                            Layout.fillWidth: true
                            Layout.maximumWidth: 460
                            spacing: 6

                            TextField {
                                id: listName

                                objectName: "extensionListName:" + taskSet.modelData.id
                                Layout.fillWidth: true
                                placeholderText: tab.sioul.text("books-new-name")
                                Accessible.name: placeholderText
                            }
                            Button {
                                objectName: "extensionListMake:" + taskSet.modelData.id
                                enabled: listName.text.trim() !== ""
                                text: tab.sioul.text("task-make-list")
                                onClicked: tab.named("list", offer.modelData.id, taskSet.modelData.id, listName.text)
                            }
                            Button {
                                flat: true
                                text: tab.sioul.text("ui-cancel")
                                onClicked: tab.naming = ""
                            }
                        }
                    }
                }

                Flow {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    spacing: 8

                    Button {
                        objectName: "extensionEnable:" + offer.modelData.id
                        visible: offer.modelData.usable && !offer.modelData.enabled
                        text: tab.sioul.text("extension-enable")
                        onClicked: tab.sioul.extensionEnable(offer.modelData.id)
                    }
                    Button {
                        objectName: "extensionSignIn:" + offer.modelData.id
                        visible: offer.modelData.enabled && offer.modelData.needsSignIn
                        enabled: !offer.modelData.running
                        highlighted: !offer.modelData.signedIn
                        text: tab.sioul.text(offer.modelData.signedIn ? "extension-sign-in-again" : "extension-sign-in")
                        onClicked: tab.sioul.extensionSignIn(offer.modelData.id, "")
                    }
                    Button {
                        objectName: "extensionAccept:" + offer.modelData.id
                        visible: offer.modelData.waiting !== ""
                        text: tab.sioul.text("extension-accept")
                        onClicked: tab.sioul.extensionAccept(offer.modelData.id)
                    }
                    // A newer version that asks for no more than the one in use.
                    Button {
                        objectName: "extensionUpdate:" + offer.modelData.id
                        visible: (offer.modelData.update || "") !== ""
                        highlighted: true
                        text: tab.theme.plain(offer.modelData.updateLabel || "")
                        onClicked: tab.sioul.extensionUpdate(offer.modelData.id)
                    }
                    Button {
                        objectName: "extensionDisable:" + offer.modelData.id
                        visible: offer.modelData.enabled
                        text: tab.sioul.text("extension-disable")
                        onClicked: tab.sioul.extensionDisable(offer.modelData.id)
                    }
                    Button {
                        objectName: "extensionRemove:" + offer.modelData.id
                        visible: offer.modelData.installed
                        text: tab.sioul.text("extension-remove")
                        onClicked: removing.ask(offer.modelData)
                    }
                    // The last lines of its log on this device, to read and to copy: on every device.
                    Button {
                        objectName: "extensionDetails:" + offer.modelData.id
                        visible: offer.modelData.installed
                        text: tab.sioul.text("extension-details")
                        onClicked: logCard.show(offer.modelData.id)
                    }
                }
            }
        }

        // The list in use: its number, when it was read, where it came from; where it is read
        // from; and a reading now, whatever the daily rhythm.
        Label {
            objectName: "extensionsList"
            Layout.fillWidth: true
            Layout.topMargin: 14
            visible: text !== ""
            text: tab.view.list || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: tab.theme.muted
        }
        // The list's entries this Sioul cannot use, by their names in the list.
        Label {
            objectName: "extensionsLeftOut"
            Layout.fillWidth: true
            visible: text !== ""
            text: tab.view.leftOut || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: tab.theme.warm
        }
        Label {
            Layout.fillWidth: true
            visible: text !== ""
            text: tab.view.where || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: tab.theme.muted
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8

            Button {
                objectName: "extensionsReadList"
                enabled: !tab.view.reading
                text: tab.sioul.text("extensions-read-list")
                onClicked: tab.sioul.extensionsReadList()
            }
            Button {
                objectName: "extensionsAnother"
                visible: !tab.choosingList
                text: tab.sioul.text("extensions-another")
                onClicked: tab.choosingList = true
            }
        }
        // Another list: an address or a file's whole path, written by the settings' writer (refused
        // there, said under the field, when no list can be read from it); then the question at the
        // page's head, and nothing read from it before the person trusts it.
        ColumnLayout {
            objectName: "extensionsAnotherForm"
            visible: tab.choosingList
            Layout.fillWidth: true
            Layout.maximumWidth: 560
            spacing: 6

            TextField {
                id: anotherAddress

                objectName: "extensionsAnotherAddress"
                Layout.fillWidth: true
                placeholderText: tab.sioul.text("extensions-another-address")
                Accessible.name: placeholderText
                inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                onAccepted: tab.useList()
                onTextChanged: tab.listRefused = ""
            }
            Label {
                objectName: "extensionsAnotherRefused"
                Layout.fillWidth: true
                visible: text !== ""
                text: tab.listRefused
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.warm
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    objectName: "extensionsAnotherUse"
                    enabled: anotherAddress.text.trim() !== ""
                    highlighted: true
                    text: tab.sioul.text("extensions-another-use")
                    onClicked: tab.useList()
                }
                Button {
                    objectName: "extensionsAnotherCancel"
                    flat: true
                    text: tab.sioul.text("ui-cancel")
                    onClicked: {
                        tab.choosingList = false
                        tab.listRefused = ""
                        anotherAddress.text = ""
                    }
                }
            }
        }

        // Private lists (docs/extensions.md, "Private lists"): lists of extensions that Sioul's
        // public list does not hold, each trusted on this device, read beside it.
        Label {
            Layout.fillWidth: true
            Layout.topMargin: 14
            text: tab.sioul.text("extensions-private-title")
            textFormat: Text.PlainText
            font.bold: true
            color: tab.theme.text
        }
        Repeater {
            model: (tab.privateLists.trusted || []).length

            delegate: ColumnLayout {
                id: privateList

                required property int index
                readonly property var modelData: (tab.privateLists.trusted || [])[privateList.index] || ({ address: "", line: "", warn: false })

                objectName: "extensionsPrivate:" + privateList.modelData.address
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: privateList.modelData.line
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: privateList.modelData.warn ? tab.theme.warm : tab.theme.muted
                }
                // Forget: asked once in place, its extensions removed from this device.
                Label {
                    Layout.fillWidth: true
                    visible: tab.forgetting === privateList.modelData.address
                    text: tab.sioul.text("extensions-private-forget-ask")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8

                    Button {
                        objectName: "extensionsPrivateForget:" + privateList.modelData.address
                        visible: tab.forgetting !== privateList.modelData.address
                        text: tab.sioul.text("extensions-private-forget")
                        onClicked: tab.forgetting = privateList.modelData.address
                    }
                    Button {
                        objectName: "extensionsPrivateForgetYes:" + privateList.modelData.address
                        visible: tab.forgetting === privateList.modelData.address
                        text: tab.sioul.text("extensions-private-forget")
                        onClicked: {
                            tab.forgetting = ""
                            tab.sioul.extensionsListForget(privateList.modelData.address)
                        }
                    }
                    Button {
                        visible: tab.forgetting === privateList.modelData.address
                        flat: true
                        text: tab.sioul.text("ui-cancel")
                        onClicked: tab.forgetting = ""
                    }
                }
            }
        }
        // A list set on this device (in its settings) and not trusted here yet: asked once, and read
        // for a look first, as a pasted one is (where it comes from, what it offers, what trusting it
        // means): never trusted with one press.
        Repeater {
            model: (tab.privateLists.asked || []).length

            delegate: ColumnLayout {
                id: askedList

                required property int index
                readonly property var modelData: (tab.privateLists.asked || [])[askedList.index] || ({ address: "", line: "" })

                Layout.fillWidth: true
                visible: !(tab.privateLists.preview && tab.privateLists.preview.address === askedList.modelData.address)
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: askedList.modelData.line
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
                Button {
                    objectName: "extensionsPrivateReadSet:" + askedList.modelData.address
                    enabled: !tab.view.reading
                    text: tab.sioul.text("extensions-private-read")
                    onClicked: tab.sioul.extensionsListPreview(askedList.modelData.address)
                }
            }
        }
        Button {
            objectName: "extensionsPrivateAdd"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: !tab.pasting && !tab.privateLists.preview
            text: tab.sioul.text("extensions-private-add")
            onClicked: tab.pasting = true
        }
        // The address pasted, then read for a look: where it comes from, what it offers, what trusting it means.
        ColumnLayout {
            objectName: "extensionsPrivatePaste"
            visible: tab.pasting || !!tab.privateLists.preview
            Layout.fillWidth: true
            Layout.maximumWidth: 560
            spacing: 6

            RowLayout {
                visible: !tab.privateLists.preview
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: tab.sioul.text("extensions-private-intro-short")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
                ManualButton {
                    sioul: tab.sioul
                    theme: tab.theme
                    notes: [{ text: tab.sioul.text("extensions-private-intro") }]
                }
            }
            TextField {
                id: listAddress

                objectName: "extensionsPrivateAddress"
                Layout.fillWidth: true
                // Kept under a list that did not read, to correct its address.
                visible: !tab.privateLists.preview || !tab.privateLists.preview.trustable
                placeholderText: tab.sioul.text("extensions-private-address")
                Accessible.name: placeholderText
                inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                onAccepted: if (text.trim() !== "") tab.sioul.extensionsListPreview(text.trim())
            }
            Label {
                objectName: "extensionsPrivatePreview"
                Layout.fillWidth: true
                visible: !!tab.privateLists.preview
                text: tab.privateLists.preview ? tab.privateLists.preview.line : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.privateLists.preview && tab.privateLists.preview.warn ? tab.theme.warm : tab.theme.text
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    objectName: "extensionsPrivateRead"
                    visible: !tab.privateLists.preview || !tab.privateLists.preview.trustable
                    enabled: listAddress.text.trim() !== "" && !(tab.privateLists.preview && tab.privateLists.preview.reading)
                    text: tab.sioul.text("extensions-private-read")
                    onClicked: tab.sioul.extensionsListPreview(listAddress.text.trim())
                }
                Button {
                    objectName: "extensionsPrivateTrust"
                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                    visible: !!tab.privateLists.preview && tab.privateLists.preview.trustable
                    highlighted: true
                    text: tab.sioul.text("extensions-private-trust")
                    onClicked: {
                        tab.pasting = false
                        listAddress.text = ""
                        tab.sioul.extensionsListTrust(tab.privateLists.preview.address)
                    }
                }
                Button {
                    objectName: "extensionsPrivateCancel"
                    flat: true
                    text: tab.sioul.text("ui-cancel")
                    onClicked: {
                        tab.pasting = false
                        listAddress.text = ""
                        tab.sioul.extensionsListCancel()
                    }
                }
            }
        }

    }

    Connections {
        target: tab.sioul

        function onExtensionChoices(id, choices) {
            choosing.ask(id, JSON.parse(choices))
        }

        // A person made from the form ("New person…"): the persons each role may name read again.
        function onPersonsChanged() {
            if (tab.making !== "")
                tab.setupAsk.againSaid()
        }

        // The list's address written by the settings' writer (`extensions::set_list`): « Another
        // list… » closes; refused, it stays open and says why under its field.
        function onSettingWritten(key, problem) {
            if (key !== "extensions.manifest" || !tab.choosingList)
                return
            if (problem !== "") {
                tab.listRefused = problem
                return
            }
            tab.choosingList = false
            anotherAddress.text = ""
        }
    }

    // Remove: its sign-in forgotten, its file taken out; its lessons left in your calendars, or taken out;
    // its contacts always left in your address books.
    SafeDialog {
        id: removing

        property string id: ""
        property bool contacts: false
        // Whether it brings agendas: only then is there a question of its lessons.
        property bool lessons: true

        function ask(offer) {
            removing.id = offer.id
            removing.title = tab.theme.plain(tab.sioul.textWith("extension-remove-title", "name", offer.name))
            removing.contacts = (offer.sets || []).length > 0
            removing.lessons = offer.bringsAgenda !== false
            keep.checked = true
            removing.open()
        }

        objectName: "extensionRemoving"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(460, removing.roomWidth - 2 * tab.theme.gap)

        contentItem: ScrollView {
            id: removingScroll

            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: removingScroll.availableWidth
                spacing: 10

                Label {
                    Layout.fillWidth: true
                    text: tab.sioul.text(removing.lessons ? "extension-remove-says" : "extension-remove-says-alone")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
                CheckBox {
                    id: keep

                    objectName: "extensionKeepAgendas"
                    Layout.fillWidth: true
                    visible: removing.lessons
                    checked: true
                    text: tab.sioul.text("extension-leave-lessons")
                }
                Label {
                    objectName: "extensionContactsStay"
                    Layout.fillWidth: true
                    visible: removing.contacts
                    text: tab.sioul.text("extension-remove-contacts-stay")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
            }
        }

        footer: DialogFoot {
            sioul: tab.sioul
            theme: tab.theme
            mainText: tab.sioul.text("extension-remove-now")
            cautious: true
            onAccepted: removing.accept()
            onRejected: removing.reject()
        }

        onAccepted: tab.sioul.extensionRemove(removing.id, keep.checked)
    }

    // A choice the extension asks before its sign-in (a platform), the names searchable.
    SafeDialog {
        id: choosing

        property string id: ""
        property var choices: []
        readonly property var shown: {
            const typed = filter.text.trim().toLowerCase()
            return typed === "" ? choosing.choices : choosing.choices.filter(c => c.name.toLowerCase().indexOf(typed) >= 0)
        }

        function ask(id, choices) {
            choosing.id = id
            choosing.choices = choices
            filter.text = ""
            choosing.open()
        }

        objectName: "extensionChoosing"
        title: tab.sioul.text("extension-choose-title")
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(460, choosing.roomWidth - 2 * tab.theme.gap)
        height: Math.min(560, choosing.roomHeight - 2 * tab.theme.gap)

        header: DialogHead {
            sioul: tab.sioul
            theme: tab.theme
            title: choosing.title
            closes: false
        }

        contentItem: ColumnLayout {
            spacing: 8

            TextField {
                id: filter

                objectName: "extensionChooseFilter"
                Layout.fillWidth: true
                placeholderText: tab.sioul.text("extension-choose-filter")
            }
            ListView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: choosing.shown

                delegate: BareButton {
                    id: choice

                    required property var modelData

                    objectName: "extensionChoice:" + choice.modelData.id
                    width: ListView.view.width
                    text: tab.theme.plain(choice.modelData.name)
                    onClicked: {
                        choosing.close()
                        tab.sioul.extensionSignIn(choosing.id, choice.modelData.id)
                    }
                }
            }
        }

        footer: DialogFoot {
            sioul: tab.sioul
            theme: tab.theme
            onRejected: choosing.reject()
        }
    }

    // A credentials sign-in form an extension asked for, framed by Sioul and
    // shown on every device (ExtensionSignIn.qml): opened when the backend
    // asks for one (`extensionSignInForm`), cleared when it is answered, given
    // up, or the extension removed.
    ExtensionSignIn {
        id: signingIn

        sioul: tab.sioul
        theme: tab.theme
    }
    // Update all, when some of the updates ask for more than the versions in use: what each
    // asks, said again, and one yes for all.
    SafeDialog {
        id: updatingAll

        objectName: "extensionsUpdatingAll"
        title: tab.sioul.text("extensions-update-all-title")
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(460, updatingAll.roomWidth - 2 * tab.theme.gap)

        header: DialogHead {
            sioul: tab.sioul
            theme: tab.theme
            title: updatingAll.title
            closes: false
        }

        contentItem: ScrollView {
            id: updatingAllScroll

            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: updatingAllScroll.availableWidth
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: tab.sioul.text("extensions-update-all-asks")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
                Repeater {
                    model: tab.view.asks || []

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.warm
                    }
                }
            }
        }

        footer: DialogFoot {
            sioul: tab.sioul
            theme: tab.theme
            mainName: "extensionsUpdateAllNow"
            mainText: tab.sioul.text("extensions-update-all-now")
            cautious: true
            onAccepted: updatingAll.accept()
            onRejected: updatingAll.reject()
        }

        onAccepted: tab.sioul.extensionsUpdateAll()
    }
    // An extension's Details…: the last lines of its log on this device (ExtensionLog.qml).
    ExtensionLog {
        id: logCard

        sioul: tab.sioul
        theme: tab.theme
    }
    Connections {
        target: tab.sioul

        function onExtensionSignInFormChanged() {
            if (tab.sioul.extensionSignInForm === "")
                signingIn.hide()
            else
                signingIn.show(JSON.parse(tab.sioul.extensionSignInForm))
        }
    }
}
