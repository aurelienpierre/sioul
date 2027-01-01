// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One agenda's card (Agenda ⚙ ▸ Your agendas, its row's Details…; 26 November
// 2026): what needs more room than its row, in headed sections (the owner's
// rule 3), each setting in this one place, never one its row changes (its
// colour, whose it is, what for, when it reaches you, what you may do, its
// busy time). In this order: where it comes from (its account and server,
// Sioul's own, an account no longer set up, the extensions that fill it);
// its name (yours, on its server; a calendar read by its address keeps its
// name in its settings); whose it is, the way to that person's page and to
// the card it is written in; a child's other parent and who usually takes
// each kind; who sees it, as its server says, shared with a person, a group
// or by a link; for its availability only, whether its events' titles show;
// whether its tasks are in your plan, for an agenda that takes tasks too; a
// calendar read by its address: its line, Refresh now, its address, its
// name, whether it holds holidays; its rotation; kept hidden on this device;
// Remove… (or Stop showing…), asked in one sentence first. A task list's card
// (Tasks ⚙) is the same without what is about events. A calendar of busy
// blocks Sioul keeps says for which availability, opens it, and is removed
// after its question. Every
// change is saved at once through the page (AgendasSetup.qml), which reads
// itself again: the card shows the agenda as the page has it now.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: card

    // The page that opened it (AgendasSetup.qml): its words, its saves, its view.
    required property var setup
    // The agenda shown, by its place.
    property string agendaId: ""
    // The agenda as the page reads it now; {} when it is gone.
    readonly property var agenda: (card.setup.view.agendas || []).find(a => a.id === card.agendaId) || ({})
    readonly property var on: String(card.agenda.area || "").split("+")
    readonly property var sub: card.agenda.subscription || null
    readonly property bool mirror: card.agenda.mirror === true
    // Its server answered who sees it (`agendaShared`); null while asked.
    readonly property var share: card.setup.sharing[card.agendaId] || null
    readonly property bool canShare: card.share !== null && card.share.sharer !== undefined && card.share.sharer !== "none" && !!card.agenda.server && card.agenda.server.own === true
    readonly property bool onServer: !!card.agenda.server && card.agenda.server.server !== "local"
    readonly property bool own: !!card.agenda.server && card.agenda.server.own === true
    // Of an account no longer set up: removed from this device alone.
    readonly property bool orphan: !!card.agenda.server && card.agenda.server.orphan === true
    // A subscription's address being changed, or its stop asked.
    property bool changing: false
    property bool stopping: false

    function show(id) {
        card.agendaId = id
        card.changing = false
        card.stopping = false
        card.open()
    }

    // A person's page or a contact's card, the agenda's put away first.
    function go(address, hint) {
        card.close()
        card.setup.goAsked(address, hint)
    }

    objectName: "agendaCard"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(640, (parent ? card.roomWidth : 640) - 2 * card.setup.theme.gap)
    title: card.setup.theme.plain(card.agenda.name || "")

    header: DialogHead {
        sioul: card.setup.sioul
        theme: card.setup.theme
        title: card.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(column.implicitHeight, (card.parent ? card.roomHeight : 700) - 160)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            width: scroll.availableWidth
            spacing: card.setup.theme.rowGap

            Label {
                visible: card.setup.problem !== ""
                Layout.fillWidth: true
                text: card.setup.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.setup.theme.warm
            }

            // Where it comes from (`servers::origin`, 10 December 2026): its account and server,
            // Sioul's own, an account no longer set up; each extension that puts its sets into it.
            Section {
                visible: (card.agenda.origin || []).length > 0
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-card-origin")

                Repeater {
                    model: card.agenda.origin || []

                    delegate: Label {
                        required property string modelData

                        objectName: "agendaOrigin"
                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.setup.theme.text
                    }
                }
            }

            // A calendar of busy blocks Sioul keeps: for which availability, and the way there.
            Section {
                visible: card.mirror
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-card-mirror")

                Label {
                    Layout.fillWidth: true
                    text: card.agenda.kept_for ? card.setup.sioul.textWith("agenda-mirror-kept-for", "name", card.agenda.kept_for) : card.setup.sioul.text("agenda-mirror-kept")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.setup.theme.text
                }
                Button {
                    objectName: "agendaMirrorOpen"
                    text: card.setup.sioul.text("agenda-mirror-open")
                    onClicked: {
                        card.close()
                        card.setup.availabilityAsked()
                    }
                }
            }

            // Its name: yours on its server (a list of tasks alone too, as in Tasks ⚙ ▸ Task lists),
            // or a calendar read by its address (its colour is changed on its row).
            Section {
                visible: !card.mirror && (card.own || (card.sub !== null && card.sub.unread !== true))
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-card-name")

                FormField {
                    objectName: "agendaRename"
                    visible: card.own && card.sub === null
                    Layout.fillWidth: true
                    given: [card.agenda.name || ""]
                    Accessible.name: card.setup.sioul.text("agenda-new-name")
                    onEditingFinished: if (text.trim() !== "" && text.trim() !== card.agenda.name) {
                        card.setup.problem = card.setup.sioul.renameAgenda(card.agendaId, text.trim())
                        card.setup.read()
                    }
                }
                // A calendar read by its address: its own name, its domain's shown when none is given.
                FormField {
                    objectName: "subscriptionName"
                    visible: card.sub !== null
                    Layout.fillWidth: true
                    given: [card.sub ? card.sub.name : ""]
                    placeholderText: card.setup.theme.plain(card.agenda.name || "")
                    Accessible.name: card.setup.sioul.text("subscribe-name")
                    onEditingFinished: if (card.sub && text.trim() !== card.sub.name)
                        card.setup.saveSubscription(card.sub.id, "name", text.trim())
                }
            }

            // Whose it is, chosen on its row: the way to that person's page, and to the contact
            // card its address is written in, for the programs that read cards.
            Section {
                readonly property bool toPerson: (card.agenda.person_id || "") !== ""
                readonly property bool toCard: !!card.agenda.card

                visible: !card.mirror && (toPerson || toCard)
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text(card.setup.lists ? "task-list-whose" : "agenda-whose")

                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "agendaOwnerPage"
                        visible: (card.agenda.person_id || "") !== ""
                        flat: true
                        text: card.setup.theme.plain(card.setup.sioul.textWith("agenda-owner-page", "name", card.agenda.person || ""))
                        onClicked: card.go("sioul:person/" + encodeURIComponent(card.agenda.person_id), "")
                    }
                    Button {
                        objectName: "agendaOwnerCard"
                        visible: !!card.agenda.card
                        flat: true
                        text: card.setup.theme.plain(card.setup.sioul.textWith("agenda-owner-card", "name", card.agenda.card ? card.agenda.card.name : ""))
                        onClicked: card.go("sioul:contact/" + encodeURIComponent(card.agenda.card.uid), card.agenda.card.key)
                    }
                }
            }

            // A child's: the other parent who may take its events, how they answer, who usually takes each kind.
            Section {
                visible: !card.mirror && card.agenda.whose === "child"
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-parent")

                // The other parent: a person, a child's other parent; their address stays this agenda's (where invitations go).
                PersonChooser {
                    objectName: "agendaParent"
                    Layout.fillWidth: true
                    sioul: card.setup.sioul
                    theme: card.setup.theme
                    persons: (card.setup.view.persons || {}).parent || []
                    personId: card.agenda.parent_person || ""
                    fallback: card.agenda.parent || ""
                    Accessible.name: card.setup.sioul.text("agenda-parent-name")
                    onChosen: id => card.setup.setPerson(card.agendaId, "parent_person", id)
                    onNewAsked: card.setup.newPerson(card.agenda, "parent_person")
                }
                FormField {
                    objectName: "agendaParentAddress"
                    Layout.fillWidth: true
                    given: [card.agenda.parent_address || ""]
                    placeholderText: card.setup.sioul.text("agenda-parent-address")
                    inputMethodHints: Qt.ImhEmailCharactersOnly
                    Accessible.name: placeholderText
                    onEditingFinished: if (text.trim() !== (card.agenda.parent_address || ""))
                        card.setup.save(card.agendaId, "parent_address", text.trim())
                }
                Label {
                    text: card.setup.sioul.text("agenda-parent-answers")
                    color: card.setup.theme.text
                }
                PlainComboBox {
                    readonly property var choices: ["mail", "sioul"]

                    Layout.fillWidth: true
                    model: choices.map(c => card.setup.sioul.text("agenda-parent-answers-" + c))
                    currentIndex: Math.max(0, choices.indexOf(card.agenda.parent_answers))
                    Accessible.name: card.setup.sioul.text("agenda-parent-answers")
                    onActivated: index => card.setup.save(card.agendaId, "parent_answers", choices[index])
                }
                Label {
                    text: card.setup.sioul.text("agenda-standing")
                    color: card.setup.theme.text
                }
                KeptRows {
                    id: kindRows

                    keyOf: kind => kind.id
                    list: card.agenda.whose === "child" ? card.setup.view.children.kinds : []

                    delegate: RowLayout {
                        id: standing

                        required property int rowKey
                        readonly property var modelData: kindRows.entry(standing.rowKey)
                        readonly property var choices: ["", "me", "other"]
                        readonly property string now: (card.agenda.standing || {})[standing.modelData.id] || ""

                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            Layout.preferredWidth: 110
                            text: standing.modelData.label
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: card.setup.theme.text
                        }
                        PlainComboBox {
                            objectName: "agendaStanding"
                            Layout.fillWidth: true
                            model: standing.choices.map(c => c === "" ? card.setup.sioul.text("agenda-standing-ask") : c === "me" ? card.setup.sioul.text("holder-me") : card.setup.theme.plain(card.agenda.parent || card.setup.sioul.text("agenda-parent")))
                            currentIndex: Math.max(0, standing.choices.indexOf(standing.now))
                            Accessible.name: card.setup.sioul.text("agenda-standing") + " · " + standing.modelData.label
                            onActivated: index => {
                                card.setup.problem = card.setup.sioul.setStandingHolder(card.agendaId, standing.modelData.id, standing.choices[index])
                                card.setup.read()
                            }
                        }
                    }
                }
            }

            // Who sees it, as its server says; shared with a person, a group, or by a link.
            Section {
                visible: !card.mirror && card.onServer && card.sub === null
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text(card.setup.lists ? "task-list-sharing" : "agenda-sharing")

                Label {
                    objectName: "agendaSharingLine"
                    Layout.fillWidth: true
                    text: card.share === null ? card.setup.sioul.text("agenda-sharing-reading") : (card.share.problem || card.share.line || "")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.share !== null && (card.share.problem || "") !== "" ? card.setup.theme.warm : card.setup.theme.text
                }
                Repeater {
                    model: card.canShare ? card.share.people : []

                    delegate: RowLayout {
                        id: sharee

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            text: sharee.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: card.setup.theme.text
                        }
                        RemoveButton {
                            objectName: "agendaUnshare"
                            what: card.setup.sioul.textWith("agenda-unshare", "who", sharee.modelData.name)
                            onClicked: card.setup.sioul.unshareAgenda(card.agendaId, sharee.modelData.id)
                        }
                    }
                }
                // The name on a line of its own, then how and Share, wrapping on a phone.
                TextField {
                    id: shareWith

                    objectName: "agendaShareWith"
                    visible: card.canShare
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    placeholderText: card.setup.sioul.text("agenda-share-with")
                    Accessible.name: placeholderText
                }
                Flow {
                    visible: card.canShare
                    Layout.fillWidth: true
                    spacing: 6

                    CheckBox {
                        id: shareGroup

                        objectName: "agendaShareGroup"
                        visible: card.share !== null && card.share.sharer === "nextcloud"
                        text: card.setup.sioul.text("agenda-share-group")
                    }
                    PlainComboBox {
                        id: shareAccess

                        readonly property var choices: card.share && card.share.sharer === "google" ? ["read", "write", "busy"] : ["read", "write"]

                        width: 170
                        model: choices.map(c => card.setup.sioul.text("agenda-share-" + c))
                        Accessible.name: card.setup.sioul.text("agenda-sharing")
                    }
                    Button {
                        objectName: "agendaShare"
                        enabled: shareWith.text.trim() !== ""
                        text: card.setup.sioul.text("agenda-share")
                        onClicked: {
                            card.setup.sioul.shareAgenda(card.agendaId, (shareGroup.visible && shareGroup.checked ? "group:" : "") + shareWith.text.trim(), shareAccess.choices[shareAccess.currentIndex])
                            shareWith.text = ""
                            shareGroup.checked = false
                        }
                    }
                }
                WrapCheckBox {
                    objectName: "agendaLink"
                    Layout.fillWidth: true
                    visible: card.canShare && card.share.links === true
                    text: card.setup.sioul.text("agenda-link-on")
                    checked: card.share !== null && !!card.share.link
                    onToggled: card.setup.sioul.agendaLink(card.agendaId, checked)
                }
                // The link itself, to select or copy.
                LinkLine {
                    objectName: "agendaLinkLine"
                    visible: card.canShare && card.share.links === true && !!card.share.link
                    Layout.fillWidth: true
                    sioul: card.setup.sioul
                    theme: card.setup.theme
                    link: card.share !== null ? card.share.link || "" : ""
                }
                Label {
                    visible: card.share !== null && ((card.share.said || "") !== "" || (card.share.note || "") !== "")
                    Layout.fillWidth: true
                    text: card.share === null ? "" : [card.share.said || "", card.share.note || ""].filter(w => w !== "").join(" ")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.setup.theme.muted
                }
            }

            // What you may do with it, chosen on its row: here, for its availability only, what its
            // events say shown; and why its server lets you read it only.
            Section {
                visible: !card.mirror && (card.agenda.access === "availability" || card.agenda.server_read_only === true)
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-access")

                CheckBox {
                    objectName: "agendaTitles"
                    visible: card.agenda.access === "availability"
                    Layout.fillWidth: true
                    text: card.setup.sioul.text("agenda-titles")
                    checked: card.agenda.titles === true
                    onToggled: card.setup.save(card.agendaId, "titles", checked ? "shown" : "")
                }
                Label {
                    visible: card.agenda.server_read_only === true
                    Layout.fillWidth: true
                    // A calendar read by its address has no server to say so: its own words.
                    text: card.setup.sioul.text(card.sub !== null ? "agenda-subscribed-read-only" : "agenda-server-read-only")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.setup.theme.muted
                }
            }

            // An agenda that takes tasks too: its tasks in your plan, or kept out of it, staying on the Tasks
            // page (review R7, decision 25): your word, whatever your hours. A list's is on its row.
            Section {
                visible: !card.mirror && !card.setup.lists && card.agenda.tasks === true
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-plan")
                sioul: card.setup.sioul
                notes: [{ text: card.setup.sioul.text("agenda-in-plan-help") }]

                WrapCheckBox {
                    objectName: "agendaInPlan"
                    Layout.fillWidth: true
                    text: card.setup.sioul.text("agenda-in-plan")
                    checked: card.agenda.in_plan !== false
                    onToggled: card.setup.save(card.agendaId, "plan", checked ? "" : "no")
                }
            }

            // Its events in What comes, or left out of it until ticked in the filter (the bins'
            // collections, which their tasks stand for): never for a list of tasks alone.
            Section {
                visible: !card.mirror && !card.setup.lists && card.agenda.events === true
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-mode-agenda")
                sioul: card.setup.sioul
                notes: [{ text: card.setup.sioul.text("agenda-in-what-comes-help") }]

                WrapCheckBox {
                    objectName: "agendaInWhatComes"
                    Layout.fillWidth: true
                    text: card.setup.sioul.text("agenda-in-what-comes")
                    checked: card.agenda.in_what_comes !== false
                    onToggled: card.setup.save(card.agendaId, "what_comes", checked ? "" : "no")
                }
            }

            // It names the people you care for (a care practice's): said without a name outside
            // Sioul's window, read by no agent nor rule. Never for a list of tasks alone.
            Section {
                visible: !card.mirror && !card.setup.lists && card.agenda.events === true
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-care-title")
                sioul: card.setup.sioul
                notes: [{ text: card.setup.sioul.text("agenda-care-help") }].concat(card.agenda.care === true && card.agenda.care_on_server === true ? [{ text: card.setup.sioul.text("agenda-care-on-server") }] : [])

                WrapCheckBox {
                    objectName: "agendaCare"
                    Layout.fillWidth: true
                    text: card.setup.sioul.text("agenda-care")
                    checked: card.agenda.care === true
                    onToggled: card.setup.save(card.agendaId, "care", checked ? "yes" : "")
                }
            }

            // A calendar subscribed by its address: when this device last read it, or why not;
            // Refresh now, Change the address, Stop; whether it holds holidays.
            Section {
                visible: card.sub !== null
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-card-address")

                Label {
                    objectName: "subscriptionLine"
                    Layout.fillWidth: true
                    text: card.sub ? card.sub.line : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.setup.theme.text
                }
                Flow {
                    visible: !card.changing && !card.stopping
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "subscriptionRefresh"
                        visible: card.sub !== null && card.sub.unread !== true
                        text: card.setup.sioul.text("subscribe-refresh")
                        onClicked: card.setup.problem = card.setup.sioul.refreshSubscription(card.sub.id)
                    }
                    Button {
                        objectName: "subscriptionChange"
                        visible: card.sub !== null && card.sub.unread !== true
                        text: card.setup.sioul.text("subscribe-change")
                        onClicked: {
                            newAddress.text = card.sub.url
                            card.changing = true
                        }
                    }
                    Button {
                        objectName: "subscriptionStop"
                        text: card.setup.sioul.text("subscribe-stop")
                        onClicked: card.stopping = true
                    }
                }
                TextField {
                    id: newAddress

                    objectName: "subscriptionAddress"
                    visible: card.changing
                    Layout.fillWidth: true
                    inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                    Accessible.name: card.setup.sioul.text("subscribe-address")
                }
                Flow {
                    visible: card.changing
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "subscriptionAddressSave"
                        enabled: newAddress.text.trim() !== ""
                        text: card.setup.sioul.text("subscribe-change-save")
                        onClicked: {
                            card.setup.saveSubscription(card.sub.id, "url", newAddress.text.trim())
                            if (card.setup.problem === "")
                                card.changing = false
                        }
                    }
                    Button {
                        flat: true
                        text: card.setup.sioul.text("agenda-keep")
                        onClicked: card.changing = false
                    }
                }
                Label {
                    visible: card.stopping
                    Layout.fillWidth: true
                    text: card.setup.sioul.text("subscribe-stop-question")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.setup.theme.text
                }
                Flow {
                    visible: card.stopping
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "subscriptionStopConfirm"
                        text: card.setup.sioul.text("subscribe-stop-confirm")
                        onClicked: {
                            card.setup.problem = card.setup.sioul.stopSubscription(card.sub.id)
                            card.stopping = false
                            card.setup.read()
                            if (card.setup.problem === "")
                                card.close()
                        }
                    }
                    Button {
                        flat: true
                        text: card.setup.sioul.text("agenda-keep")
                        onClicked: card.stopping = false
                    }
                }
                PlainComboBox {
                    readonly property var kinds: ["", "public", "school"]

                    objectName: "subscriptionKind"
                    visible: card.sub !== null && card.sub.unread !== true
                    Layout.fillWidth: true
                    model: kinds.map(k => card.setup.sioul.text("subscribe-holidays-" + (k === "" ? "none" : k)))
                    currentIndex: card.sub ? Math.max(0, kinds.indexOf(card.sub.holidays)) : 0
                    Accessible.name: card.setup.sioul.text("subscribe-holidays")
                    onActivated: index => card.setup.saveSubscription(card.sub.id, "holidays", kinds[index])
                }
                // Whether its days count as your days off is Settings ▸ Hours' alone (VacationsCalendars.qml);
                // whether its events count as busy time, its row's switch.
                WrapCheckBox {
                    objectName: "subscriptionAfterClass"
                    visible: card.sub !== null && card.sub.unread !== true && card.sub.holidays === "school"
                    Layout.fillWidth: true
                    text: card.setup.sioul.text("subscribe-after-class")
                    checked: card.sub !== null && card.sub.after_class === true
                    onToggled: card.setup.saveSubscription(card.sub.id, "after_class", checked ? "true" : "false")
                }
            }

            // « Roulement » (custody planner, phase 1): who holds what, turn by turn, its turns laid
            // in this agenda; only in an agenda of events one may write that is no mirror.
            Section {
                visible: !card.mirror && card.agenda.events === true && card.agenda.access === "write" && card.agenda.server_read_only !== true
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("rotation-title")

                RotationForm {
                    Layout.fillWidth: true
                    sioul: card.setup.sioul
                    theme: card.setup.theme
                    calendar: card.opened ? card.agendaId : ""
                }
            }

            // On this device: hidden for good, whatever the hours, until shown again.
            Section {
                visible: !card.mirror
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-card-device")

                Button {
                    objectName: "agendaKeepHidden"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    text: card.setup.sioul.text(card.agenda.kept_hidden === true ? "agenda-show-again" : "agenda-keep-hidden")
                    onClicked: {
                        card.setup.problem = card.setup.sioul.keepAgendaHidden(card.agendaId, card.agenda.kept_hidden !== true)
                        card.setup.read()
                    }
                }
            }

            // Removed (yours, or of an account no longer set up), or no longer
            // shown (someone else's; a calendar read by its address is stopped in
            // its own section above): its card
            // (RemovalCard.qml) says what it holds and what goes; a list of tasks
            // alone too, here as in Tasks ⚙ ▸ Task lists, the same card (10 December
            // 2026: looked for here, it was not offered); a mirror says whom it stops sharing with.
            Section {
                readonly property bool can: card.mirror || (!!card.agenda.server && card.agenda.server.server !== undefined && (card.own || card.onServer || card.orphan) && card.sub === null)

                visible: can
                Layout.fillWidth: true
                theme: card.setup.theme
                title: card.setup.sioul.text("agenda-card-remove")

                Label {
                    objectName: "agendaRefused"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: card.agenda.server ? (card.agenda.server.refused || "") : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.setup.theme.warm
                }
                Button {
                    objectName: card.mirror ? "agendaMirrorRemove" : "agendaRemove"
                    text: card.setup.sioul.text(card.mirror || card.own || card.orphan ? "agenda-remove" : "agenda-stop-showing")
                    onClicked: card.setup.askRemoval(card.agendaId, card.agenda.name || "")
                }
            }
        }
    }

    footer: DialogFoot {
        sioul: card.setup.sioul
        theme: card.setup.theme
        cancelText: card.setup.sioul.text("ui-close")
        onRejected: card.close()
    }
}
