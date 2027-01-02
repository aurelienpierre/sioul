// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a person's side card gathers under their fields, on their page in Contacts
// (docs/persons.md; card-unity step 13d): made by ThingCard.qml for a person shown in a
// page's place. Each section only when it holds something: the hand-over line said once at 16
// and 18; their papers with where each stands, and a paper to add for them; their agendas,
// with who does what; the letters for them; the budgets and the sites for them; the contact
// cards that are them, each with its sheet, and one to link; what reaches you from them. At
// the foot, quiet: what Sioul keeps about them, the relation's end, « Same as… », « This is
// not a person », and whether AI agents reach them, in words that lead to Settings ▸ AI agents.
// Their fields (names, relation, days, phones, places, signature) are the card's own.
//
// Read off the window's thread (`ask("person-page")`), again whenever what it shows changes; its
// acts (a card linked or taken off, « Same as… », « This is not a person », the hand-over line
// said) made by the forms' thread (`personAct`), each answer taken by its token; the cards
// offered to link asked too (`ask("person-card-choices")`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    required property var window
    property string personId: ""
    // persons::page: {id, me, name, papers, agendas, letters, budgets, sites, cards, reaches,
    // handover, handover_age, can_end, same_as, agents, agents_health…}; null before it is read.
    property var shown: null
    property string problem: ""
    readonly property bool there: block.shown !== null && block.shown.id === block.personId

    // What Sioul keeps about them, the relation's end, a card of theirs opened, a change made
    // here (the household reads it again): the page holding the card answers.
    signal keepsAsked(var person)
    signal endAsked(var person)
    signal openContact(string key)
    signal changed

    spacing: block.theme.rowGap

    readonly property Asked pageAsk: Asked {
        sioul: block.sioul
        kind: "person-page"
        onArrived: text => block.took(text)
    }

    // An act of the block asked of the forms' thread (`personAct`): its answer comes by
    // `thingWritten` with this token, the last asked; the hand-over line's is not waited for.
    property int acts: 0
    property string actAsked: ""
    function act(what, args) {
        block.acts += 1
        block.actAsked = "person-block " + block.personId + " " + block.acts
        block.sioul.personAct(block.actAsked, what, JSON.stringify(args))
    }
    // Its answer: what went wrong said; read again, and the page told, as the synchronous calls
    // did (« This is not a person » only when done).
    function acted(token, answer) {
        if (token === "" || token !== block.actAsked)
            return
        block.actAsked = ""
        const read = JSON.parse(answer || "{}")
        block.problem = read.problem || ""
        if (read.act === "not-a-person") {
            if (block.problem === "")
                block.changed()
            return
        }
        block.reload(false)
        block.changed()
    }

    // Read again; `kept`, for a change heard from elsewhere: the hand-over line stays said while
    // the block shows that person.
    property bool keepHandover: false
    function reload(kept) {
        if (block.personId === "")
            return
        block.keepHandover = kept === true
        block.pageAsk.args = JSON.stringify({ id: block.personId })
        block.pageAsk.againSaid()
    }

    function took(text) {
        const read = JSON.parse(text || "null")
        if (read === null || read.id !== block.personId)
            return
        const before = block.shown
        if (block.keepHandover && before && before.id === read.id && (before.handover || "") !== "") {
            block.shown = Object.assign({}, read, { handover: before.handover, handover_age: before.handover_age })
            return
        }
        // What an act said went wrong stays while the block shows that person, read again or
        // not (review 63 R63-3); another person's page starts without it.
        block.shown = read
        // A hand-over line shown is said for good: never again, on any device.
        if ((read.handover || "") !== "")
            block.sioul.personAct("", "handover", JSON.stringify({ id: block.personId, age: read.handover_age }))
    }

    onPersonIdChanged: {
        block.shown = null
        block.problem = ""
        block.reload(false)
    }
    Component.onCompleted: block.reload(false)

    // The person, their agendas, papers, letters, budgets, sites or ties changed, here or on
    // another device: read again.
    Connections {
        target: block.sioul
        ignoreUnknownSignals: true

        function onPersonsChanged() {
            block.reload(true)
        }
        function onAgendasChanged() {
            block.reload(true)
        }
        function onPapersChanged() {
            block.reload(true)
        }
        function onLettersChanged() {
            block.reload(true)
        }
        function onMoneyChanged() {
            block.reload(true)
        }
        function onSitesChanged() {
            block.reload(true)
        }
        function onLinksChanged() {
            block.reload(true)
        }
        function onThingWritten(token, answer) {
            block.acted(token, answer)
        }
    }

    // A heading of the block, as a card's blocks are headed.
    component Head: Label {
        Layout.fillWidth: true
        Layout.topMargin: block.theme.rowGap
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: block.theme.text
    }

    // Once, at 16 and at 18, in an admin window: what passes to them; at 18, what Sioul keeps can be handed over.
    Label {
        objectName: "personHandover"
        visible: block.there && (block.shown.handover || "") !== ""
        Layout.fillWidth: true
        text: block.there ? (block.shown.handover || "") : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.text
    }
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: block.there && block.shown.handover_age === 18
        flat: true
        text: block.there ? block.theme.plain(block.sioul.textWith("person-keeps", "name", block.shown.name)) : ""
        onClicked: block.keepsAsked(block.shown)
    }

    // Their papers, each with where it stands, as on the Papers page.
    Head {
        visible: block.there && block.shown.holds_papers && block.shown.papers.length > 0
        text: block.sioul.text("person-papers")
    }
    Repeater {
        model: block.there && block.shown.holds_papers ? block.shown.papers : []

        delegate: ItemDelegate {
            id: paperRow

            required property var modelData
            readonly property bool attention: ["renew", "ended", "old"].includes(paperRow.modelData.standing)

            Layout.fillWidth: true
            padding: 6
            onClicked: block.window.openCard({ kind: "dated", datedKind: "paper", srcKey: paperRow.modelData.id, title: paperRow.modelData.title })
            contentItem: ColumnLayout {
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: paperRow.modelData.title
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: block.theme.text
                }
                Label {
                    Layout.fillWidth: true
                    text: [paperRow.modelData.kind_label, paperRow.modelData.line].filter(t => t !== "").join(" · ")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: paperRow.attention ? block.theme.warm : block.theme.muted
                }
            }
        }
    }
    Button {
        objectName: "personAddPaper"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: block.there && block.shown.holds_papers
        flat: true
        icon.name: "list-add"
        icon.color: block.theme.text
        text: block.there ? (block.shown.me ? block.sioul.text("papers-add") : block.theme.plain(block.sioul.textWith("person-add-paper", "name", block.shown.name))) : ""
        // A new paper on its side card, « Pour » set to them.
        onClicked: block.window.openCard({ kind: "paper", making: true, fill: { holder: [block.personId] } })
    }

    // Their agendas, each with who does what; a child's other parent's, the children's they share.
    Head {
        visible: block.there && (block.shown.agendas || []).length > 0
        text: block.sioul.text("person-agendas")
    }
    Repeater {
        model: block.there ? (block.shown.agendas || []) : []

        delegate: RowLayout {
            id: agendaRow

            required property var modelData

            Layout.fillWidth: true
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: agendaRow.modelData.whose ? agendaRow.modelData.name + " · " + agendaRow.modelData.whose : agendaRow.modelData.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: block.theme.text
            }
            Button {
                objectName: "personWhoDoesWhat"
                visible: agendaRow.modelData.child
                flat: true
                text: block.sioul.text("holder-who-does-what")
                onClicked: whoDoesWhat.now().openOn(agendaRow.modelData.id)
            }
        }
    }

    // Letters addressed to them (their address block's name, or a card's "For").
    Head {
        visible: block.there && (block.shown.letters || []).length > 0
        text: block.sioul.text("person-letters")
    }
    Repeater {
        model: block.there ? (block.shown.letters || []) : []

        delegate: ItemDelegate {
            id: letterRow

            required property var modelData

            Layout.fillWidth: true
            padding: 6
            onClicked: block.window.openLetter(letterRow.modelData.id)
            contentItem: Label {
                text: [letterRow.modelData.sender, letterRow.modelData.kind_label, letterRow.modelData.received].filter(t => t !== "").join(" · ")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: block.theme.text
            }
        }
    }

    // Money: the budgets for them; the sites you open for them.
    Head {
        visible: block.there && ((block.shown.budgets || []).length > 0 || (block.shown.sites || []).length > 0)
        text: block.sioul.text("person-money")
    }
    Repeater {
        model: block.there ? (block.shown.budgets || []) : []

        delegate: ItemDelegate {
            id: budgetRow

            required property var modelData

            objectName: "personBudget"
            Layout.fillWidth: true
            padding: 6
            onClicked: block.window.openPage("budget", budgetRow.modelData.id)
            contentItem: Label {
                text: budgetRow.modelData.title
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: block.theme.text
            }
        }
    }
    Repeater {
        model: block.there ? (block.shown.sites || []) : []

        delegate: ItemDelegate {
            id: siteRow

            required property var modelData

            objectName: "personSite"
            Layout.fillWidth: true
            padding: 6
            onClicked: block.window.openThing({ kind: "site", uri: "sioul:site/" + encodeURIComponent(siteRow.modelData.id), key: siteRow.modelData.id, title: siteRow.modelData.name })
            contentItem: Label {
                text: block.theme.plain(block.sioul.textWith("person-site", "name", siteRow.modelData.name))
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: block.theme.text
            }
        }
    }

    // One's own page: what a device recognises each of their places by.
    Head {
        visible: signsLoader.active
        text: block.sioul.text("place-signs")
    }
    Loader {
        id: signsLoader

        objectName: "personPlaceSigns"
        active: block.there && block.shown.me === true && !!block.shown.signs
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            PlaceSigns {
                sioul: block.sioul
                theme: block.theme
                shown: block.shown.signs
                onAsked: (act, place, network) => block.act(act, { id: block.personId, place: place, network: network })
            }
        }
    }

    // One's own page: the sheet « How to communicate with me » and the ready sentences.
    Loader {
        objectName: "personWritten"
        active: block.there && block.shown.me === true
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            WrittenKit {
                sioul: block.sioul
                theme: block.theme
                window: block.window
            }
        }
    }

    // The cards that are them, each with how it reaches you, and one to link.
    Head {
        visible: block.there && !block.shown.me && block.shown.cards.length > 0
        text: block.sioul.text("person-contacts")
    }
    Repeater {
        model: block.there ? block.shown.cards : []

        delegate: ColumnLayout {
            id: cardRow

            required property var modelData

            Layout.fillWidth: true
            spacing: 0

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                ItemDelegate {
                    Layout.fillWidth: true
                    padding: 6
                    onClicked: block.openContact(cardRow.modelData.key)
                    contentItem: ColumnLayout {
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: cardRow.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: block.theme.text
                        }
                        Label {
                            visible: cardRow.modelData.detail !== ""
                            Layout.fillWidth: true
                            text: cardRow.modelData.detail
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 13
                            color: block.theme.muted
                        }
                    }
                }
                Button {
                    objectName: "personUnlinkCard"
                    flat: true
                    text: block.sioul.text("person-unlink-card")
                    onClicked: block.act("link-card", { id: block.personId, uid: cardRow.modelData.uid, linked: false })
                }
            }
            // How this card reaches you: its sheet, on a line of its own under the card, so that
            // the card's name keeps its width at 412 points (review L10).
            Button {
                objectName: "personCardSheet"
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: block.there && block.shown.reaches !== null && block.shown.reaches !== undefined
                flat: true
                text: block.sioul.text("person-card-sheet")
                Accessible.name: block.theme.plain(block.sioul.textWith("attention-sheet-title", "name", cardRow.modelData.name))
                onClicked: block.window.openPersonSheet(cardRow.modelData.key, "")
            }
        }
    }
    Button {
        objectName: "personLinkCard"
        visible: block.there && !block.shown.me
        flat: true
        icon.name: "contact-new"
        icon.color: block.theme.text
        text: block.sioul.text("person-link-card")
        onClicked: picker.now().ask()
    }
    // One of your people, said; with no card linked, that Sioul cannot recognise them yet.
    Label {
        objectName: "personReaches"
        visible: block.there && !!block.shown.reaches
        Layout.fillWidth: true
        text: block.there && block.shown.reaches ? block.shown.reaches.line : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.text
    }
    Label {
        visible: block.there && !!block.shown.reaches && block.shown.reaches.untied !== ""
        Layout.fillWidth: true
        text: block.there && block.shown.reaches ? block.shown.reaches.untied : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: block.theme.muted
    }

    Label {
        objectName: "personProblem"
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }

    // At the foot, quiet: what Sioul keeps about them, the relation's end, and what agents may read.
    Flow {
        visible: block.there && !block.shown.me
        Layout.topMargin: block.theme.rowGap
        Layout.fillWidth: true
        spacing: block.theme.pillGap

        Button {
            objectName: "personKeeps"
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            flat: true
            text: block.there ? block.theme.plain(block.sioul.textWith("person-keeps", "name", block.shown.name)) : ""
            onClicked: block.keepsAsked(block.shown)
        }
        Button {
            objectName: "personEnds"
            visible: block.there && block.shown.can_end === true
            flat: true
            text: block.sioul.text("person-ends")
            onClicked: block.endAsked(block.shown)
        }
        Button {
            objectName: "personSameAs"
            visible: block.there && (block.shown.same_as || []).length > 0
            flat: true
            text: block.sioul.text("person-same-as")
            onClicked: sameMenu.popup()
        }
        Button {
            objectName: "personNotAPerson"
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            flat: true
            text: block.sioul.text("person-not-a-person")
            onClicked: block.act("not-a-person", { id: block.personId })
        }
    }
    // Whether agents reach them, in words: kept, open, or open with their health
    // (docs/persons.md). Their switches have one place, Settings ▸ AI agents, where the words
    // lead. You are always open.
    Link {
        objectName: "personAgents"
        visible: block.there && !block.shown.me
        Layout.fillWidth: true
        theme: block.theme
        text: !block.there || block.shown.agents !== true ? block.sioul.text("person-agents-state-kept") : block.shown.agents_health === true ? block.sioul.text("person-agents-state-health") : block.sioul.text("person-agents-state-open")
        onActivated: block.sioul.reminderOpened("settings:person", "", "")
    }

    // "Same as…": the person chosen joined into this one (Léa and "Léa M.").
    readonly property alias sameAsMenu: sameMenu
    SioulMenu {
        id: sameMenu

        Instantiator {
            model: block.there ? (block.shown.same_as || []) : []

            delegate: MenuItem {
                required property var modelData

                text: block.theme.plain(modelData.name)
                onTriggered: block.act("same-as", { keep: block.personId, other: modelData.id })
            }
            onObjectAdded: (index, object) => sameMenu.insertItem(index, object)
            onObjectRemoved: (index, object) => sameMenu.removeItem(object)
        }
    }

    // Who does what, a week of one child's agenda (`children::who_does_what`).
    Later {
        id: whoDoesWhat

        sourceComponent: Component {
            WhoDoesWhat {
                sioul: block.sioul
                theme: block.theme
                window: block.window
                narrow: block.width < 560
            }
        }
    }

    // A contact card to link: by the words typed, asked off the window's thread (every address
    // book is read). Made at its first press.
    readonly property alias cardPicker: picker
    Later {
        id: picker

        sourceComponent: Component {
            SafePopup {
                id: choose

                property var rows: []
                readonly property Asked choices: Asked {
                    sioul: block.sioul
                    kind: "person-card-choices"
                    onArrived: text => choose.rows = JSON.parse(text || "[]")
                }

                function lookFor(words) {
                    choose.choices.args = JSON.stringify({ query: words })
                    choose.choices.again()
                }

                // Opened: every card, at once what it last read for no words, then asked again and
                // said even when unchanged (an unchanged answer is never sent again by itself: a
                // second opening offered nothing, review 63 R63-4).
                function ask() {
                    search.text = ""
                    choose.choices.args = JSON.stringify({ query: "" })
                    const key = choose.choices.kind + " " + choose.choices.args
                    choose.rows = choose.choices.known && choose.choices.textKey === key ? JSON.parse(choose.choices.text || "[]") : []
                    choose.choices.againSaid()
                    choose.open()
                    search.forceActiveFocus()
                }

                objectName: "personCardPicker"
                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(420, choose.roomWidth - 16)
                height: Math.min(480, choose.roomHeight - 16)

                background: PopupGround {
                    theme: block.theme
                }

                contentItem: ColumnLayout {
                    spacing: 6

                    TextField {
                        id: search

                        objectName: "personCardSearch"
                        Layout.fillWidth: true
                        placeholderText: block.sioul.text("ui-search")
                        onTextEdited: choose.lookFor(search.text)
                    }
                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        model: choose.rows

                        delegate: ItemDelegate {
                            id: choice

                            required property var modelData

                            objectName: "personCardChoice"
                            width: ListView.view.width
                            padding: 6
                            onClicked: {
                                block.act("link-card", { id: block.personId, uid: choice.modelData.uid, linked: true })
                                choose.close()
                            }
                            contentItem: ColumnLayout {
                                spacing: 2

                                Label {
                                    Layout.fillWidth: true
                                    text: choice.modelData.name
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: block.theme.text
                                }
                                Label {
                                    readonly property string of: choice.modelData.of ? block.theme.plain(block.sioul.textWith("person-card-of", "name", choice.modelData.of)) : ""

                                    visible: text !== ""
                                    Layout.fillWidth: true
                                    text: [choice.modelData.detail, of].filter(t => t !== "").join(" · ")
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    font.pixelSize: 13
                                    color: block.theme.muted
                                }
                            }
                        }
                    }
                    Button {
                        Layout.alignment: Qt.AlignRight
                        text: block.sioul.text("ui-cancel")
                        onClicked: choose.close()
                    }
                }
            }
        }
    }
}
