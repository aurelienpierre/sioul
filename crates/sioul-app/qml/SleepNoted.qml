// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sleep noted (Health ▸ « Sommeil noté… », docs/health.md): the nights and
// naps as they were said, the sleep diary a doctor hands out. One line per
// day that has something said, newest first, twenty-four hours across from
// noon to noon so that no night is cut; a bar from lying down to getting up,
// thinner for a nap, its end left open where a time was not said; the times
// in words at the line's end. Its period is a filter (two weeks, four weeks,
// three months); under it, the period's plain lines (the middle value and the
// two ends, never an average). No score, no count of nights, no colour that
// judges: hours in bed, not hours slept.
//
// A line opens its card: the two times as fields, and Delete (the record's
// own line only). « Montrer à un médecin »: the same diary over the whole
// window, read-only, large type, its one sentence, one button, Close.
//
// Its rows come from Rust off the window's thread (`ask("sleep-noted")`,
// `sleepnoted::view`); a change or a deletion is written on a thread of its
// own (`sleepNotedAct`), with Undo, and the rows come again by themselves.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafePopup {
    id: view

    safeGap: 0

    required property var sioul
    required property var theme
    // The period shown, in days (`sleepnoted::PERIODS`).
    property int period: 14
    // « Montrer à un médecin »: read-only, large type, Close alone.
    property bool doctor: false
    // The view as Rust gives it: {period, periods, rows, offers, lines, title, note}.
    readonly property var shown: asked.known ? JSON.parse(asked.text) : ({ period: view.period, periods: [], rows: [], offers: [], lines: [], title: "", note: "" })
    // The line whose card is open: a bar of `shown.rows` ({id, kind, words, down, up, title}).
    property var editing: null

    readonly property Asked asked: Asked {
        sioul: view.sioul
        kind: "sleep-noted"
        args: JSON.stringify({ period: view.period })
    }

    function show(asDoctor) {
        view.doctor = asDoctor === true
        view.editing = null
        view.asked.again()
        view.open()
    }

    function act(what) {
        view.sioul.sleepNotedAct(JSON.stringify(Object.assign({ view: view.asked.args }, what)))
    }

    // Another period: asked again with it.
    onPeriodChanged: {
        view.asked.args = JSON.stringify({ period: view.period })
        view.asked.again()
    }
    // The line's card (the window's tests reach its fields).
    readonly property Popup lineCard: card

    // A night or a nap said, changed or deleted on another device (the record, or the days'
    // file it is filled from): the rows asked again while the view is open.
    readonly property Connections sharedIn: Connections {
        target: view.sioul
        ignoreUnknownSignals: true

        function onSharedIn(stores) {
            if (view.opened && (stores.indexOf("data/sleep/") >= 0 || stores.indexOf("data/health-days.toml") >= 0 || stores.indexOf("data/readings/") >= 0))
                view.asked.again()
        }
    }

    parent: Overlay.overlay
    x: 0
    y: 0
    width: parent ? view.roomWidth : 400
    height: parent ? view.roomHeight : 600
    modal: true
    focus: true
    padding: 0
    closePolicy: Popup.CloseOnEscape
    onClosed: view.editing = null

    background: Rectangle {
        color: view.theme.surface
    }

    contentItem: ColumnLayout {
        spacing: 0

        // The head: its title, its period, « Montrer à un médecin »; nothing but the title for a doctor.
        RowLayout {
            Layout.fillWidth: true
            Layout.margins: view.theme.gap
            spacing: 8

            Label {
                objectName: "sleepNotedTitle"
                Layout.fillWidth: true
                text: view.shown.title || view.sioul.text("sleep-noted-title")
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: view.doctor ? 26 : 20
                font.weight: Font.DemiBold
                color: view.theme.text
            }
            PlainComboBox {
                objectName: "sleepNotedPeriod"
                visible: !view.doctor
                // A filter: what is shown, never an action (square, as every drop-down).
                model: (view.shown.periods || []).map(p => view.theme.plain(p[1]))
                currentIndex: Math.max(0, (view.shown.periods || []).findIndex(p => p[0] === view.period))
                Accessible.name: view.sioul.text("sleep-period")
                onActivated: index => view.period = view.shown.periods[index][0]
            }
            Button {
                objectName: "sleepNotedDoctor"
                visible: !view.doctor
                text: view.sioul.text("sleep-show-doctor")
                onClicked: view.doctor = true
            }
            Button {
                visible: !view.doctor
                text: view.sioul.text("ui-close")
                onClicked: view.close()
            }
        }

        Flickable {
            id: list

            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: width
            contentHeight: column.implicitHeight + 2 * view.theme.gap
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            ColumnLayout {
                id: column

                x: view.theme.gap
                width: list.width - 2 * view.theme.gap
                spacing: view.doctor ? 10 : 6

                // For a doctor: the one sentence first.
                Label {
                    objectName: "sleepNotedNote"
                    visible: view.doctor
                    Layout.fillWidth: true
                    text: view.shown.note || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 19
                    color: view.theme.muted
                }

                Repeater {
                    objectName: "sleepNotedRows"
                    model: view.shown.rows || []

                    delegate: RowLayout {
                        id: line

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            Layout.preferredWidth: view.doctor ? 120 : 84
                            text: line.modelData.label
                            textFormat: Text.PlainText
                            font.pixelSize: view.doctor ? 19 : 13
                            color: view.theme.muted
                        }
                        // Noon to noon: each bar where it was, a nap thinner, an end not said left open.
                        Item {
                            id: track

                            Layout.fillWidth: true
                            Layout.minimumWidth: 80
                            implicitHeight: view.doctor ? 26 : 18

                            Rectangle {
                                y: track.height / 2
                                width: track.width
                                height: 1
                                color: view.theme.line
                            }
                            Repeater {
                                model: line.modelData.bars

                                delegate: Rectangle {
                                    id: bar

                                    required property var modelData
                                    readonly property bool nap: bar.modelData.kind === "nap"
                                    readonly property real from: bar.modelData.from >= 0 ? bar.modelData.from : Math.max(0, bar.modelData.to - 30)
                                    readonly property real to: bar.modelData.to >= 0 ? bar.modelData.to : Math.min(1440, bar.modelData.from + 30)

                                    x: track.width * bar.from / 1440
                                    y: (track.height - bar.height) / 2
                                    width: Math.max(3, track.width * (bar.to - bar.from) / 1440)
                                    height: bar.nap ? track.height / 3 : track.height * 2 / 3
                                    radius: 2
                                    color: view.theme.accent
                                    // An end not said: open, the bar fading out.
                                    opacity: bar.modelData.from >= 0 && bar.modelData.to >= 0 ? 1 : 0.45
                                }
                            }
                        }
                        // The times in words; a press opens the line's card (none for a doctor).
                        Column {
                            Layout.preferredWidth: view.doctor ? 280 : 190
                            spacing: 2

                            Repeater {
                                model: line.modelData.bars

                                delegate: Button {
                                    id: words

                                    required property var modelData

                                    objectName: "sleepNotedLine-" + words.modelData.id
                                    flat: true
                                    enabled: !view.doctor
                                    padding: 2
                                    font.pixelSize: view.doctor ? 19 : 13
                                    text: view.theme.plain(words.modelData.words)
                                    Accessible.name: words.modelData.title + " · " + words.modelData.words
                                    onClicked: view.editing = words.modelData
                                }
                            }
                        }
                    }
                }

                // The watch's nights nobody said: noted with a press, or left for good.
                Label {
                    objectName: "sleepNotedOffers"
                    visible: !view.doctor && (view.shown.offers || []).length > 0
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    text: view.sioul.text("sleep-watch-offers")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 14
                    color: view.theme.muted
                }
                Repeater {
                    model: view.doctor ? [] : (view.shown.offers || [])

                    delegate: Flow {
                        id: offer

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            height: take.height
                            verticalAlignment: Text.AlignVCenter
                            text: offer.modelData.title + " · " + offer.modelData.words
                            textFormat: Text.PlainText
                            font.pixelSize: 14
                            color: view.theme.text
                        }
                        Button {
                            id: take

                            objectName: "sleepNotedTake-" + offer.modelData.id
                            text: view.sioul.text("sleep-watch-take")
                            Accessible.name: text + " · " + offer.modelData.title
                            onClicked: view.act({ act: "take", id: offer.modelData.id })
                        }
                        Button {
                            objectName: "sleepNotedLeave-" + offer.modelData.id
                            text: view.sioul.text("sleep-watch-leave")
                            Accessible.name: text + " · " + offer.modelData.title
                            onClicked: view.act({ act: "leave", id: offer.modelData.id })
                        }
                    }
                }

                // The period's plain lines, in words.
                Repeater {
                    model: view.shown.lines || []

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: view.doctor ? 19 : 14
                        color: view.theme.text
                    }
                }
            }
        }

        // For a doctor: one button, Close, which goes back to the diary.
        Button {
            objectName: "sleepNotedDoctorClose"
            visible: view.doctor
            Layout.alignment: Qt.AlignHCenter
            Layout.margins: view.theme.gap
            font.pixelSize: 19
            text: view.sioul.text("ui-close")
            onClicked: view.doctor = false
        }
    }

    // A line's card: its two times, and Delete.
    Popup {
        id: card

        objectName: "sleepNotedCard"
        parent: view.contentItem
        anchors.centerIn: parent
        width: Math.min(parent ? parent.width - 2 * view.theme.gap : 360, 380)
        modal: true
        focus: true
        visible: view.editing !== null
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        // Its field lets the focus go, as SafePopup.qml's.
        onClosed: {
            card.background.focus = true
            card.background.focus = false
            view.editing = null
        }

        background: PopupGround {
            theme: view.theme
        }

        contentItem: ColumnLayout {
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: view.editing ? view.editing.title : ""
                textFormat: Text.PlainText
                font.weight: Font.DemiBold
                color: view.theme.text
            }
            GridLayout {
                columns: 2
                columnSpacing: 8

                Label {
                    text: view.sioul.text("sleep-field-down")
                    color: view.theme.muted
                }
                ClockField {
                    id: lainDown

                    objectName: "sleepNotedDown"
                    theme: view.theme
                    sioul: view.sioul
                    given: [view.editing ? view.editing.down : ""]
                    whose: view.editing ? view.editing.id : ""
                    onEditingFinished: if (view.editing && clock !== "" && clock !== view.editing.down) view.act({ act: "change", id: view.editing.id, field: "down", value: clock })
                }
                Label {
                    text: view.sioul.text("sleep-field-up")
                    color: view.theme.muted
                }
                ClockField {
                    id: gotUp

                    objectName: "sleepNotedUp"
                    theme: view.theme
                    sioul: view.sioul
                    end: true
                    midnight: false
                    given: [view.editing ? view.editing.up : ""]
                    whose: view.editing ? view.editing.id : ""
                    onEditingFinished: if (view.editing && clock !== "" && clock !== view.editing.up) view.act({ act: "change", id: view.editing.id, field: "up", value: clock })
                }
                ClockWrong {
                    Layout.columnSpan: 2
                    Layout.maximumWidth: 260
                    fields: [lainDown, gotUp]
                    theme: view.theme
                }
            }
            RowLayout {
                Layout.fillWidth: true

                Button {
                    objectName: "sleepNotedDelete"
                    text: view.sioul.text("ui-delete")
                    onClicked: {
                        view.act({ act: "delete", id: view.editing.id })
                        card.close()
                    }
                }
                Item {
                    Layout.fillWidth: true
                }
                Button {
                    text: view.sioul.text("ui-close")
                    onClicked: card.close()
                }
            }
        }
    }
}
