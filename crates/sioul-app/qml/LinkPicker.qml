// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Link to…": finds anything, by a few words of its title, of one kind or
// all, and ties it to the thing open. What is already tied says so. The
// kinds are one list, the same on every device: beside the results where the
// dialog is wide, above them on a phone, where it scrolls and each row stays
// a fingertip tall.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: picker

    required property var sioul
    required property var theme
    property var source: null
    property string kind: ""
    // Choosing only (a supply's item's order mail): the thing chosen is given, nothing is tied.
    property bool chooseOnly: false

    signal chosen(var item)
    property var found: []
    // All, then every kind Sioul ties (`sioul.thingKinds`, `links::object_kinds`):
    // the one list "Add" offers among too, never one kept here.
    // On a contact card, agendas too (shared availability §3.3): one chosen is that card's.
    readonly property var kinds: [""].concat(typeof picker.sioul.thingKinds === "function" ? JSON.parse(picker.sioul.thingKinds() || "[]") : []).concat(picker.cardUid !== "" ? ["agenda"] : [])
    // The contact open, by its UID, when « Lier à… » ties to it ("" otherwise, or choosing only).
    readonly property string cardUid: !picker.chooseOnly && picker.source && /^sioul:contact\//.test(picker.source.uri || "") ? decodeURIComponent(picker.source.uri.slice("sioul:contact/".length)) : ""
    // The agendas offered to that card, as `together::card_view` gives them ({place, name, linked}).
    property var agendas: []
    readonly property string agendasAsked: picker.cardUid !== "" ? JSON.stringify({ uid: picker.cardUid }) : ""
    // The kinds beside the results, else above them (a phone held upright).
    readonly property bool wide: picker.width >= 520
    // A kind's row: a fingertip tall on a touch screen, a line's height with a mouse.
    readonly property int kindHeight: picker.theme.touch ? 44 : 32

    // `kind`: what to look among first ("task", "event", "project"…), else all;
    // `words`: what is typed in its search to begin with ("" none).
    function show(source, kind, words) {
        picker.source = source
        picker.kind = kind || ""
        query.text = words || ""
        picker.readAgendas()
        picker.search()
        picker.open()
        query.forceActiveFocus()
    }

    function search() {
        const things = picker.source && picker.kind !== "agenda" ? JSON.parse(picker.sioul.searchThings(query.text, picker.kind, picker.source.uri)) : []
        picker.found = picker.agendasFound().concat(things)
    }

    // The agendas whose names hold the words typed, as rows, when all or « Agendas » is looked among.
    function agendasFound() {
        if (picker.cardUid === "" || (picker.kind !== "" && picker.kind !== "agenda"))
            return []
        const words = query.text.trim().toLowerCase()
        return picker.agendas.filter(a => words === "" || a.name.toLowerCase().indexOf(words) >= 0).map(a => ({ kind: "agenda", uri: "", place: a.place, title: a.name, detail: "", when: "", linked: a.linked }))
    }

    function readAgendas() {
        if (picker.agendasAsked === "" || typeof picker.sioul.ask !== "function") {
            picker.agendas = []
            return
        }
        const kept = picker.sioul.ask("card-agendas", picker.agendasAsked)
        picker.agendas = kept !== "" ? (JSON.parse(kept).agendas || []) : []
    }

    readonly property Connections agendasRead: Connections {
        target: picker.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (picker.agendasAsked !== "" && key === "card-agendas " + picker.agendasAsked) {
                picker.agendas = JSON.parse(answer).agendas || []
                picker.search()
            }
        }
    }

    // A new reading in place (`ties_read`, said with each plan, the first one too): open in
    // the first seconds of a start, the picker found nothing (`work::loaded` reads nothing on
    // the window's thread before it); it looks again by itself.
    readonly property Connections reread: Connections {
        target: picker.sioul
        ignoreUnknownSignals: true

        function onTiesRead() {
            if (picker.opened)
                picker.search()
        }
    }

    // For the window's tests: as if typed, and its picture (the dialog floats outside the page's).
    function type(text) {
        query.text = text
        picker.search()
    }

    function grab(path) {
        picker.contentItem.grabToImage(result => result.saveToFile(path))
    }

    // Looked among one kind, or all ("").
    function chooseKind(kind) {
        picker.kind = kind
        picker.search()
    }

    function chooseFirst() {
        if (picker.found.length > 0)
            picker.choose(picker.found[0])
    }

    function choose(item) {
        if (picker.chooseOnly) {
            picker.chosen(item)
            picker.close()
            return
        }
        if (item.linked || picker.source === null)
            return
        // An agenda: its address written in the card, said with Undo (`setAgendaOwner`).
        if (item.kind === "agenda")
            picker.sioul.setAgendaOwner(item.place, "sioul:contact/" + picker.cardUid)
        else
            picker.sioul.linkThings(picker.source.uri, item.uri)
        picker.close()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(580, (parent ? picker.roomWidth : 580) - 2 * picker.theme.gap)
    height: Math.min(660, (parent ? picker.roomHeight : 660) - 2 * picker.theme.gap)
    // The title may be a message's subject: plain text, a "<" opens no tag.
    title: picker.source ? picker.theme.plain(picker.sioul.textWith("link-title", "title", picker.source.title || "")) : ""

    header: DialogHead {
        sioul: picker.sioul
        theme: picker.theme
        title: picker.title
        closes: false
    }

    Timer {
        id: searching

        interval: 250
        onTriggered: picker.search()
    }

    contentItem: ColumnLayout {
        spacing: 8

        TextField {
            id: query

            Layout.fillWidth: true
            placeholderText: picker.sioul.text("link-search")
            onTextEdited: searching.restart()
            Keys.onDownPressed: results.forceActiveFocus()
            onAccepted: {
                if (picker.found.length > 0)
                    picker.choose(picker.found[0])
            }
        }
        // One kind, or all: one list, beside the results or above them.
        GridLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            columns: picker.wide ? 2 : 1
            columnSpacing: 8
            rowSpacing: 8

            ListView {
                id: kindList

                objectName: "linkKinds"
                Layout.preferredWidth: picker.wide ? 180 : -1
                Layout.fillWidth: !picker.wide
                Layout.fillHeight: picker.wide
                // On a phone, three rows and a half: the half says the list goes on.
                Layout.preferredHeight: picker.wide ? -1 : Math.min(kindList.contentHeight, picker.kindHeight * 3.5)
                clip: true
                model: picker.kinds
                currentIndex: Math.max(0, picker.kinds.indexOf(picker.kind))
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Accessible.role: Accessible.List

                delegate: ItemDelegate {
                    id: kindRow

                    required property string modelData
                    required property int index

                    objectName: "linkKind:" + (kindRow.modelData === "" ? "all" : kindRow.modelData)
                    width: kindList.width - 8
                    height: picker.kindHeight
                    padding: 6
                    highlighted: picker.kind === kindRow.modelData
                    text: picker.sioul.text(kindRow.modelData === "" ? "link-kind-all" : "link-kind-" + kindRow.modelData)
                    font.pixelSize: 14
                    Accessible.role: Accessible.ListItem
                    Accessible.name: kindRow.text
                    Accessible.selected: kindRow.highlighted
                    onClicked: picker.chooseKind(kindRow.modelData)
                    Keys.onReturnPressed: picker.chooseKind(kindRow.modelData)
                    Keys.onEnterPressed: picker.chooseKind(kindRow.modelData)
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 8

                ListView {
                    id: results

                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    model: picker.found
                    ScrollBar.vertical: ScrollBar {}

                    delegate: ItemDelegate {
                        id: thing

                        required property var modelData

                        width: results.width - 12
                        padding: 6
                        Accessible.name: thing.modelData.title
                        enabled: !thing.modelData.linked
                        onClicked: picker.choose(thing.modelData)
                        Keys.onReturnPressed: picker.choose(thing.modelData)
                        Keys.onEnterPressed: picker.choose(thing.modelData)

                        contentItem: RowLayout {
                            spacing: 8

                            Icon {
                                iconName: picker.theme.kindIcons[thing.modelData.kind] || "insert-link"
                                size: 16
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0

                                Label {
                                    Layout.fillWidth: true
                                    text: thing.modelData.title
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: picker.theme.text
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: [picker.sioul.text("link-kind-" + thing.modelData.kind), thing.modelData.detail, thing.modelData.when].filter(t => t !== "").join("  ·  ")
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    font.pixelSize: 12
                                    color: picker.theme.muted
                                }
                            }
                            Label {
                                visible: thing.modelData.linked
                                text: picker.sioul.text("link-already")
                                font.pixelSize: 12
                                color: picker.theme.accent
                            }
                        }
                    }
                }
                Label {
                    visible: picker.found.length === 0
                    Layout.fillWidth: true
                    text: picker.sioul.text("link-nothing")
                    wrapMode: Text.Wrap
                    color: picker.theme.muted
                }
            }
        }
    }

    // Sioul's own button, in your language: Qt's standard ones are not translated.
    footer: DialogFoot {
        sioul: picker.sioul
        theme: picker.theme
        cancelText: picker.sioul.text("ui-close")
        onRejected: picker.reject()
    }
}
