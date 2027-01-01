// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Mail ▸ ⚙ ▸ Topics (docs/topics.md): the topics, each with its seeds in
// words and its senders' rules (× takes one off), Rename and Remove; "Add a
// topic"; and on a computer the groups Sioul noticed in the mail no word of
// yours names yet (NMF on their words: crates/sioul-learn/src/groups.rs),
// each with its senders' names, its size and two subjects, and "Name it",
// which makes a topic and gives it to the whole group in one act; senders
// with much mail of their own, each with "Always a topic…", which gives
// them the rule "Always <topic>". Every act is said with Undo; nothing here
// is counted, nothing asks.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: page

    required property var sioul
    required property var theme
    // What it is, in a sentence: the setting's own, said first.
    property string about: ""
    // The topics (`topics::view`): [{id, name, seeds, senders: [[address, "always" | "never"]]}].
    property var topics: []
    // The groups found (`topicGroups`): {state, waiting, groups: [{size, senders, names, subjects, proposed, proposed_by}], senders: [the same, one sender each, no name proposed], detail}.
    readonly property var groups: page.sioul.topicGroups ? JSON.parse(page.sioul.topicGroups) : null
    property string problem: ""
    // The topic being renamed, by id; "" for none.
    property string renaming: ""
    // The group being named, by its row; -1 for none. Its place changes when they are looked for again.
    property int naming: -1
    // The sender being given a topic, by its row; -1 for none.
    property int namingSender: -1

    // How a name offered was found, in one sentence; that none is, else.
    function how(by) {
        return page.sioul.text(by === "preset" ? "topics-named-preset" : by === "sites" ? "topics-named-sites" : "topics-named-none")
    }
    // The groups are looked for on a computer or a tablet: a phone never reads all
    // the mail for them (`sioul.deviceKind`, what the device is, never its system).
    readonly property bool computer: page.sioul.deviceKind !== "phone"

    // A name typed for a group or a sender no longer offered: kept in sight, in the field of a new topic.
    function keepWords(words) {
        addName.text = addName.text.trim() === "" ? words : addName.text + " " + words
    }

    function read() {
        page.topics = JSON.parse(page.sioul.topics() || "[]")
        page.offered = JSON.parse(page.sioul.topicPresets() || "[]")
    }

    spacing: 8
    Component.onCompleted: page.read()

    // A topic's icon and colour, and its name (docs/looks.md): the one block every type's tags use.
    TagLookDialog {
        id: lookDialog

        sioul: page.sioul
        theme: page.theme
        onRenameAsked: newName => {
            page.problem = page.sioul.renameTopic(lookDialog.key, newName)
            if (page.problem === "") {
                lookDialog.name = newName.trim()
                page.read()
            }
        }
    }
    onVisibleChanged: if (visible) page.read()

    // An act said in the status line (with Undo) has changed the list: read it again.
    Connections {
        target: page.sioul

        function onUndoLineChanged() {
            page.read()
        }
        function onTopicsChanged() {
            page.read()
        }
    }

    Label {
        visible: page.about !== ""
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        text: page.about
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        lineHeight: 1.25
        color: page.theme.muted
    }
    Label {
        visible: page.topics.length === 0
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        text: page.sioul.text("topics-settings-none")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: page.theme.muted
    }

    KeptRows {
        id: topicRows

        keyOf: topic => topic.id
        list: page.topics

        delegate: ColumnLayout {
            id: topic

            required property int rowKey
            readonly property var modelData: topicRows.entry(topic.rowKey)

            objectName: "topicRow:" + topic.modelData.id
            Layout.fillWidth: true
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                // Its icon and colour, as every list shows it (TagChip.qml, docs/looks.md).
                TagChip {
                    id: topicChip

                    objectName: "topicChip:" + topic.modelData.id
                    visible: page.renaming !== topic.modelData.id && topicChip.look !== null
                    theme: page.theme
                    kind: "topic"
                    key: topic.modelData.id
                    name: ""
                    framed: false
                }
                Label {
                    visible: page.renaming !== topic.modelData.id
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: topic.modelData.name
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.weight: Font.DemiBold
                    color: page.theme.text
                }
                TextField {
                    id: newName

                    visible: page.renaming === topic.modelData.id
                    Layout.fillWidth: true
                    text: topic.modelData.name
                    onAccepted: {
                        page.problem = page.sioul.renameTopic(topic.modelData.id, newName.text)
                        if (page.problem === "")
                            page.renaming = ""
                    }
                }
                Button {
                    flat: true
                    text: page.sioul.text("topics-rename")
                    onClicked: {
                        if (page.renaming === topic.modelData.id) {
                            page.problem = page.sioul.renameTopic(topic.modelData.id, newName.text)
                            if (page.problem === "")
                                page.renaming = ""
                        } else {
                            newName.text = topic.modelData.name
                            page.renaming = topic.modelData.id
                            newName.forceActiveFocus()
                        }
                    }
                }
                Button {
                    objectName: "topicLook:" + topic.modelData.id
                    flat: true
                    text: page.sioul.text("look-edit")
                    onClicked: lookDialog.edit("topic", topic.modelData.name, topic.modelData.id, true)
                }
                Button {
                    objectName: "topicRemove:" + topic.modelData.id
                    flat: true
                    text: page.sioul.text("topics-remove")
                    onClicked: page.sioul.removeTopic(topic.modelData.id)
                }
            }
            Label {
                visible: topic.modelData.seeds !== ""
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: topic.modelData.seeds
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: page.theme.muted
            }
            // How it is sorted: by Sioul's table too, or by your words and its rules until it has more mail.
            Label {
                objectName: "topicLearned:" + topic.modelData.id
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: page.sioul.text(topic.modelData.learned ? "topics-learned" : "topics-not-learned")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: page.theme.muted
            }
            Repeater {
                model: topic.modelData.senders

                delegate: RowLayout {
                    id: rule

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 4

                    Label {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 0
                        text: page.sioul.textWith(rule.modelData[1] === "always" ? "topics-sender-always" : "topics-sender-never", "address", rule.modelData[0])
                        textFormat: Text.PlainText
                        elide: Text.ElideMiddle
                        font.pixelSize: 13
                        color: page.theme.muted
                    }
                    RemoveButton {
                        what: page.sioul.text("topics-sender-off")
                        onClicked: page.sioul.forgetSenderTopic(rule.modelData[0], topic.modelData.id)
                    }
                }
            }
        }
    }

    // The topics Sioul knows, not started yet (`presets/topics.json`): one tap starts one.
    property var offered: []
    Label {
        visible: page.offered.length > 0
        Layout.topMargin: 6
        text: page.sioul.text("topics-offered")
        textFormat: Text.PlainText
        font.pixelSize: 13
        color: page.theme.muted
    }
    Flow {
        visible: page.offered.length > 0
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: page.offered

            delegate: Button {
                id: preset

                required property var modelData

                objectName: "topicPreset:" + preset.modelData.id
                text: page.theme.plain(preset.modelData.name)
                onClicked: {
                    page.problem = page.sioul.startTopicPreset(preset.modelData.id)
                    page.read()
                }
            }
        }
    }
    // A topic from its name alone: messages are given it from the mail.
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: addName

            objectName: "topicAddName"
            Layout.fillWidth: true
            placeholderText: page.sioul.text("topic-new-name")
            onAccepted: addButton.clicked()
        }
        Button {
            id: addButton

            objectName: "topicAdd"
            enabled: addName.text.trim() !== ""
            text: page.sioul.text("topics-add")
            onClicked: {
                page.problem = page.sioul.newTopic("[]", addName.text)
                if (page.problem === "")
                    addName.text = ""
            }
        }
    }
    Label {
        visible: page.problem !== ""
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        text: page.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: page.theme.warm
    }

    // The groups Sioul noticed, on a computer: looked for when you ask.
    Label {
        visible: page.computer
        Layout.topMargin: 8
        text: page.sioul.text("topics-groups")
        font.weight: Font.DemiBold
        color: page.theme.text
    }
    Button {
        objectName: "topicGroupsLook"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: page.computer
        enabled: page.groups === null || page.groups.state !== "looking"
        text: page.groups !== null && page.groups.state === "looking" ? page.sioul.text("topics-groups-looking") : page.sioul.text("topics-groups-look")
        onClicked: page.sioul.findTopicGroups()
    }
    Label {
        visible: page.groups !== null && (page.groups.state === "failed" || (page.groups.state === "done" && page.groups.groups.length === 0))
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        objectName: "topicGroupsNone"
        text: page.groups === null ? "" : page.groups.state === "failed" ? page.sioul.textWith("topics-groups-failed", "detail", page.groups.detail || "") : page.groups.waiting ? page.sioul.text("topics-groups-waiting") : page.sioul.text("topics-groups-none")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: page.theme.muted
    }
    KeptRows {
        id: groupRows

        list: page.groups !== null && page.groups.state === "done" ? page.groups.groups : []
        keyOf: offered => JSON.stringify(offered.names)
        onTypedGone: words => page.keepWords(words)

        delegate: ColumnLayout {
            id: group

            required property int rowKey
            readonly property var modelData: groupRows.entry(group.rowKey)
            required property int index

            objectName: "topicGroup:" + group.index
            Layout.fillWidth: true
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                // Its senders, as they name themselves: the mail's words, plain text.
                Label {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: group.modelData.names.join(", ")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: page.theme.text
                }
                Label {
                    text: page.sioul.textCounted("topics-groups-size", group.modelData.size)
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: page.theme.muted
                }
                Button {
                    objectName: "topicGroupName:" + group.index
                    visible: page.naming !== group.rowKey
                    text: page.sioul.text("topics-name-it")
                    onClicked: {
                        page.naming = group.rowKey
                        groupName.text = group.modelData.proposed || ""
                        groupName.forceActiveFocus()
                        groupName.selectAll()
                    }
                }
            }
            Label {
                visible: group.modelData.subjects.length > 0
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: group.modelData.subjects.join(" · ")
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 13
                color: page.theme.muted
            }
            // How the name offered was found, in one sentence; that none is (its senders are persons).
            Label {
                objectName: "topicGroupHow:" + group.index
                visible: page.naming === group.rowKey
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: page.how(group.modelData.proposed_by)
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: page.theme.muted
            }
            RowLayout {
                visible: page.naming === group.rowKey
                Layout.fillWidth: true
                spacing: 6

                FormField {
                    id: groupName

                    objectName: "topicGroupField:" + group.index
                    Layout.fillWidth: true
                    placeholderText: page.sioul.text("topic-new-name")
                    onAccepted: nameIt.clicked()
                }
                Button {
                    id: nameIt

                    objectName: "topicGroupMake:" + group.index
                    enabled: groupName.text.trim() !== ""
                    text: page.sioul.text("topic-make")
                    onClicked: {
                        page.problem = page.sioul.nameTopicGroup(group.index, groupName.text)
                        if (page.problem === "")
                            page.naming = -1
                    }
                }
            }
        }
    }

    // Senders with much mail of their own: "Always a topic…" for each.
    Label {
        visible: page.groups !== null && page.groups.state === "done" && (page.groups.senders || []).length > 0
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        Layout.topMargin: 4
        text: page.sioul.text("topics-offers")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: page.theme.muted
    }
    KeptRows {
        id: senderRows

        list: page.groups !== null && page.groups.state === "done" ? page.groups.senders || [] : []
        keyOf: offered => JSON.stringify(offered.names)
        onTypedGone: words => page.keepWords(words)

        delegate: ColumnLayout {
            id: offered

            required property int rowKey
            readonly property var modelData: senderRows.entry(offered.rowKey)
            required property int index

            objectName: "topicSender:" + offered.index
            Layout.fillWidth: true
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Label {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: offered.modelData.names.join(", ")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: page.theme.text
                }
                Label {
                    text: page.sioul.textCounted("topics-groups-size", offered.modelData.size)
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: page.theme.muted
                }
                Button {
                    objectName: "topicSenderAlways:" + offered.index
                    visible: page.namingSender !== offered.rowKey
                    text: page.sioul.text("topics-offer-always")
                    // You name the topic: none is proposed for one sender (a choir's leader is a person).
                    onClicked: {
                        page.namingSender = offered.rowKey
                        senderTopic.text = ""
                        senderTopic.forceActiveFocus()
                    }
                }
            }
            RowLayout {
                visible: page.namingSender === offered.rowKey
                Layout.fillWidth: true
                spacing: 6

                FormField {
                    id: senderTopic

                    objectName: "topicSenderField:" + offered.index
                    Layout.fillWidth: true
                    placeholderText: page.sioul.text("topic-new-name")
                    onAccepted: giveIt.clicked()
                }
                Button {
                    id: giveIt

                    objectName: "topicSenderMake:" + offered.index
                    enabled: senderTopic.text.trim() !== ""
                    text: page.sioul.text("topic-make")
                    onClicked: {
                        page.problem = page.sioul.nameTopicSender(offered.index, senderTopic.text)
                        if (page.problem === "")
                            page.namingSender = -1
                    }
                }
            }
        }
    }
}
