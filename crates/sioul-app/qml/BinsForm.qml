// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Collectes » (the bins' design §1.6; `bins.rs`): the routine « Sortir et
// rentrer les bacs » set up from the collection days, by one of two doors:
// the town's calendar address, or the days by hand, one line per collection.
// Then the two times and « Une amende s'applique », off unless ticked. The
// form is checked at once (`makeBins` says what it lacks); the agenda, the
// two routines and the two rules are made off the window's thread, said
// with one Undo.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    objectName: "binsForm"
    required property var sioul
    required property var theme
    // « Les jours, à la main » (else the address).
    property bool byHand: true
    // One {name, weekday, fortnight, next_week, at} per collection.
    property var streams: []
    property string problem: ""

    function blank() {
        return { name: "", weekday: 2, fortnight: false, next_week: false, at: "04:00" }
    }

    function show() {
        form.byHand = true
        form.streams = [form.blank()]
        feedField.text = ""
        outField.time = "19:00"
        backField.time = "10:00"
        fineBox.checked = false
        form.problem = ""
        form.open()
    }

    // One field of a collection changed, the list given again whole.
    function change(index, key, value) {
        const list = form.streams.slice()
        const one = Object.assign({}, list[index])
        one[key] = value
        list[index] = one
        form.streams = list
    }

    // What the form says, as `bins::Form` reads it.
    function asked() {
        return {
            feed: form.byHand ? "" : feedField.text.trim(),
            streams: form.byHand ? form.streams : [],
            out_from: outField.time,
            back_by: backField.time,
            fine: fineBox.checked
        }
    }

    function make() {
        form.problem = form.sioul.makeBins(JSON.stringify(form.asked()))
        if (form.problem === "")
            form.close()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, (parent ? form.roomWidth : 560) - 2 * form.theme.gap)
    title: form.sioul.text("bins-title")

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    contentItem: ScrollView {
        id: formScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: formScroll.availableWidth
            spacing: 8

            // The two doors exclude each other.
            RadioButton {
                objectName: "binsByHand"
                checked: form.byHand
                text: form.sioul.text("bins-door-hand")
                onClicked: form.byHand = true
            }
            WrapRadioButton {
                objectName: "binsByFeed"
                Layout.fillWidth: true
                checked: !form.byHand
                text: form.sioul.text("bins-door-feed")
                onClicked: form.byHand = false
            }
            TextField {
                id: feedField

                objectName: "binsFeed"
                visible: !form.byHand
                Layout.fillWidth: true
                placeholderText: form.sioul.text("bins-feed-placeholder")
                inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
            }

            KeptRows {
                id: streamRows

                // Rows with no name: the form's own list, which nothing else changes.
                list: form.byHand ? form.streams : []

                ColumnLayout {
                    id: stream

                    required property int rowKey
                    readonly property var modelData: streamRows.entry(stream.rowKey)
                    required property int index
                    objectName: "binsStream_" + index
                    Layout.fillWidth: true
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true

                        TextField {
                            objectName: "binsStreamName"
                            Layout.fillWidth: true
                            text: stream.modelData.name
                            placeholderText: form.sioul.text("bins-stream-name")
                            onTextEdited: form.change(stream.index, "name", text)
                        }
                        Button {
                            objectName: "binsStreamRemove"
                            visible: form.streams.length > 1
                            flat: true
                            icon.name: "edit-delete-remove"
                            display: AbstractButton.IconOnly
                            Accessible.name: form.sioul.text("bins-remove-stream")
                            ToolTip.visible: hovered
                            ToolTip.text: form.sioul.text("bins-remove-stream")
                            onClicked: {
                                const list = form.streams.slice()
                                list.splice(stream.index, 1)
                                form.streams = list
                            }
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        PlainComboBox {
                            objectName: "binsStreamDay"
                            model: [1, 2, 3, 4, 5, 6, 7].map(n => form.sioul.text("weekday-" + n))
                            currentIndex: stream.modelData.weekday - 1
                            onActivated: index => form.change(stream.index, "weekday", index + 1)
                        }
                        PlainComboBox {
                            objectName: "binsStreamRhythm"
                            model: [form.sioul.text("bins-every-week"), form.sioul.text("bins-fortnight")]
                            currentIndex: stream.modelData.fortnight ? 1 : 0
                            onActivated: index => form.change(stream.index, "fortnight", index === 1)
                        }
                        PlainComboBox {
                            objectName: "binsStreamPhase"
                            visible: stream.modelData.fortnight
                            model: [form.sioul.text("bins-this-week"), form.sioul.text("bins-next-week")]
                            currentIndex: stream.modelData.next_week ? 1 : 0
                            onActivated: index => form.change(stream.index, "next_week", index === 1)
                        }
                        RowLayout {
                            Label {
                                text: form.sioul.text("bins-at")
                                color: form.theme.muted
                            }
                            TimeField {
                                objectName: "binsStreamAt"
                                sioul: form.sioul
                                theme: form.theme
                                given: [stream.modelData.at]
                                onEdited: form.change(stream.index, "at", time)
                            }
                        }
                    }
                }
            }
            Button {
                objectName: "binsAddStream"
                visible: form.byHand
                text: form.sioul.text("bins-add-stream")
                icon.name: "list-add"
                onClicked: form.streams = form.streams.concat([form.blank()])
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 10
                rowSpacing: 6

                Label {
                    text: form.sioul.text("bins-out-from")
                    color: form.theme.muted
                }
                TimeField {
                    id: outField

                    objectName: "binsOutFrom"
                    sioul: form.sioul
                    theme: form.theme
                    time: "19:00"
                }
                Label {
                    text: form.sioul.text("bins-back-by")
                    color: form.theme.muted
                }
                TimeField {
                    id: backField

                    objectName: "binsBackBy"
                    sioul: form.sioul
                    theme: form.theme
                    time: "10:00"
                }
            }
            CheckBox {
                id: fineBox

                objectName: "binsFine"
                text: form.sioul.text("bins-fine")
            }
            Label {
                objectName: "binsProblem"
                visible: form.problem !== ""
                Layout.fillWidth: true
                text: form.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.warm
            }
        }
    }

    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainName: "binsMake"
        mainText: form.sioul.text("bins-make")
        onAccepted: form.make()
        onRejected: form.close()
    }
}
