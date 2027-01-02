// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Hours ▸ Time for you (SettingRow.qml's "foryou" kind; docs/areas.md,
// "Time for you"): hours Sioul keeps free for what the person enjoys. One
// sentence says what it is, and the reason is given once under it (KT16).
// Each time for you is a card, as each meal is in the part below: its words if
// any, from and to, its weekdays, the word before about the work, the quiet
// word at its opening. "Keep a time" opens a card whose hours are asked first;
// it is kept once both read. Sioul never proposes one, and a new Sioul has none
// (KT5). Nothing here counts or records anything: there is no such field.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: section

    // The setting, as the core describes it (`settings::Setting`): its value is the list.
    required property var setting
    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // A new one being set: its card shows, its hours asked first.
    property bool adding: false

    // As SettingRow's: `shown`, the list the block showed.
    signal save(string key, var value, var shown)

    // One change to the list as shown, then saved over the list as the file holds it now.
    function edit(change) {
        const list = JSON.parse(JSON.stringify(section.setting.value || []))
        change(list)
        section.save(section.setting.key, list, section.setting.value)
    }

    spacing: 8

    // What it is, then the reason, once.
    Label {
        objectName: "forYouAbout"
        Layout.fillWidth: true
        text: section.setting.help
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        lineHeight: 1.25
        color: section.theme.text
    }
    Label {
        objectName: "forYouReason"
        Layout.fillWidth: true
        text: section.sioul.text("for-you-reason")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        lineHeight: 1.25
        color: section.theme.muted
    }

    KeptRows {
        id: timeRows

        list: section.setting.value || []
        keyOf: one => one.id

        delegate: Editor {
            required property int rowKey
            readonly property var modelData: timeRows.entry(rowKey)
            required property int index

            one: modelData
            position: index
        }
    }

    // A new one: its card, empty, until both hours read.
    Editor {
        objectName: "forYouNew"
        visible: section.adding
        one: ({ id: "", name: "", from: "", to: "", days: [true, true, true, true, true, true, true], before: true, opening: false, open: "" })
        position: -1
    }

    // What a card's words open, chosen among what Sioul keeps ("Link to…", choosing only).
    Later {
        id: openPicker

        property var editor: null

        sourceComponent: Component {
            LinkPicker {
                sioul: section.sioul
                theme: section.theme
                chooseOnly: true
                onChosen: item => {
                    if (openPicker.editor !== null)
                        openPicker.editor.change(one => one.open = item.uri)
                }
            }
        }
    }

    Button {
        objectName: "forYouAdd"
        visible: !section.adding
        implicitWidth: implicitContentWidth + leftPadding + rightPadding
        icon.name: "list-add"
        icon.color: section.theme.text
        text: section.theme.plain(section.sioul.text("for-you-keep"))
        onClicked: section.adding = true
    }

    // One time for you: its words, its hours, its weekdays, its two words.
    // `position` -1 is the one being added: kept once both hours read.
    component Editor: Panel {
        id: editor

        property var one
        property int position
        readonly property bool fresh: editor.position < 0
        // What the card holds, the new one's as typed.
        property var draft: JSON.parse(JSON.stringify(editor.one))

        function change(apply) {
            if (editor.fresh) {
                const next = JSON.parse(JSON.stringify(editor.draft))
                apply(next)
                editor.draft = next
                if (next.from !== "" && next.to !== "" && next.from !== next.to) {
                    section.edit(list => list.push(next))
                    section.adding = false
                    editor.draft = JSON.parse(JSON.stringify(editor.one))
                }
                return
            }
            section.edit(list => apply(list[editor.position]))
        }

        objectName: editor.fresh ? "forYouNew" : "forYouCard"
        Layout.fillWidth: true
        theme: section.theme

        ColumnLayout {
            anchors.fill: parent
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                FormField {
                    objectName: "forYouName"
                    Layout.fillWidth: true
                    given: [editor.draft.name || ""]
                    placeholderText: section.theme.plain(section.sioul.text("for-you-name-hint"))
                    Accessible.name: section.sioul.text("for-you-name")
                    onEditingFinished: {
                        if (text.trim() !== (editor.draft.name || ""))
                            editor.change(one => one.name = text.trim())
                    }
                }
                ToolButton {
                    objectName: "forYouRemove"
                    icon.name: "user-trash"
                    icon.color: section.theme.text
                    Accessible.name: section.sioul.text(editor.fresh ? "ui-cancel" : "for-you-remove")
                    ToolTip.visible: hovered
                    ToolTip.text: section.sioul.text(editor.fresh ? "ui-cancel" : "for-you-remove")
                    ToolTip.delay: 400
                    onClicked: {
                        if (editor.fresh) {
                            section.adding = false
                            editor.draft = JSON.parse(JSON.stringify(editor.one))
                        } else {
                            section.edit(list => list.splice(editor.position, 1))
                        }
                    }
                }
            }
            Flow {
                Layout.fillWidth: true
                spacing: 10

                Repeater {
                    model: ["from", "to"]

                    delegate: ColumnLayout {
                        id: bound

                        required property string modelData

                        spacing: 2

                        RowLayout {
                            spacing: 6

                            Label {
                                text: section.sioul.text("for-you-" + bound.modelData)
                                textFormat: Text.PlainText
                                color: section.theme.muted
                            }
                            ClockField {
                                id: hour

                                objectName: bound.modelData === "from" ? "forYouFrom" : "forYouTo"
                                theme: section.theme
                                sioul: section.sioul
                                end: bound.modelData === "to"
                                midnight: false
                                inputMethodHints: Qt.ImhTime
                                given: [editor.draft[bound.modelData] || ""]
                                Accessible.name: section.sioul.text("for-you-" + bound.modelData)
                                onEditingFinished: {
                                    if (hour.clock !== "" && hour.clock !== editor.draft[bound.modelData])
                                        editor.change(one => one[bound.modelData] = hour.clock)
                                }
                            }
                        }
                        ClockWrong {
                            Layout.maximumWidth: 240
                            fields: [hour]
                            theme: section.theme
                        }
                    }
                }
            }
            // Set it wide: the time is kept, and when to begin is the person's (KT2).
            Label {
                Layout.fillWidth: true
                text: section.sioul.text("for-you-wide")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
            Flow {
                Layout.fillWidth: true
                spacing: 4

                Repeater {
                    model: 7

                    // Its weekdays, Monday first.
                    delegate: Button {
                        id: day

                        required property int index

                        objectName: "forYouDay"
                        implicitWidth: implicitContentWidth + leftPadding + rightPadding
                        checkable: true
                        checked: editor.draft.days[day.index]
                        flat: !checked
                        text: section.sioul.text("weekday-" + (day.index + 1)).slice(0, 3)
                        Accessible.name: section.sioul.text("weekday-" + (day.index + 1))
                        onToggled: editor.change(one => one.days[day.index] = checked)
                    }
                }
            }
            CheckBox {
                objectName: "forYouBefore"
                Layout.fillWidth: true
                text: section.sioul.text("for-you-before")
                checked: editor.draft.before !== false
                onToggled: editor.change(one => one.before = checked)
            }
            // What the word before says, and what it never says.
            Label {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                text: section.sioul.text("for-you-before-help")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
            CheckBox {
                objectName: "forYouOpening"
                Layout.fillWidth: true
                text: section.sioul.text("for-you-opening")
                checked: editor.draft.opening === true
                onToggled: editor.change(one => one.opening = checked)
            }
            // What its words open, if the person wants (a note, a project, a task): chosen, or none.
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Label {
                    text: section.sioul.text("for-you-opens")
                    textFormat: Text.PlainText
                    color: section.theme.muted
                }
                Label {
                    objectName: "forYouOpens"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: (editor.draft.open || "") !== "" ? editor.draft.open : section.sioul.text("for-you-opens-none")
                    textFormat: Text.PlainText
                    elide: Text.ElideMiddle
                    color: section.theme.muted
                }
                Button {
                    objectName: "forYouChoose"
                    flat: true
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: section.sioul.text("for-you-choose")
                    onClicked: {
                        openPicker.editor = editor
                        openPicker.now().show({ uri: "" }, "")
                    }
                }
                RemoveButton {
                    objectName: "forYouOpensClear"
                    visible: (editor.draft.open || "") !== ""
                    what: section.sioul.text("for-you-opens-clear")
                    onClicked: editor.change(one => one.open = "")
                }
            }
        }
    }
}
