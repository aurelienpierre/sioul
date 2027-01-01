// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What there is to pay for a task or an event (« À payer », docs/tasks.md,
// "What there is to pay"): a line a sum, typed in one go (« 2,10 € bus »),
// and at its right how it is paid: not said, in cash, by card. A press on a
// line edits it in place; emptied, it goes. One field adds a line. Words with
// no sum first stay in their field, with a line that says what is missing;
// nothing is guessed. Each change gives every sum back at once (`edited`).
// The words are the person's own, drawn plain. Fits a phone's width.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: lines

    // Sioul's backend (backend.rs): its words in your language, and what reads a sum typed.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The sums (`pay::Pay`): [{ amount: 2.1, about: false, means: "cash", words: "bus", currency: "EUR" }].
    property var value: []
    // Whose lines they are, where a card shows one thing after another: another one's are other
    // rows, and never take the words being typed in these.
    property var whose: undefined
    // Lines can be changed (a thing you only read: shown, never changed).
    property bool editable: true
    readonly property var means: ["", "cash", "card"]
    // Words typed with no sum: said once, until a line reads.
    property bool unread: false

    // A sum changed, added or taken off: every sum as it is now.
    signal edited(var value)
    // Typing began in one of the lines: their place stays, whatever is read meanwhile.
    signal begun()

    spacing: 2

    // The words of a line changed; its means stays when they say none. False when they say no sum.
    function changed(index, words) {
        const typed = String(words).trim()
        const value = lines.value.slice()
        if (typed === "") {
            lines.unread = false
            if (index >= 0) {
                value.splice(index, 1)
                lines.edited(value)
            }
            return true
        }
        const read = lines.sioul.payTyped(typed)
        lines.unread = read === ""
        if (read === "")
            return false
        const pay = JSON.parse(read)
        if (index < 0) {
            value.push(pay)
        } else {
            if (pay.means === "")
                pay.means = value[index].means || ""
            if (lines.sioul.payText(JSON.stringify(pay)) === lines.sioul.payText(JSON.stringify(value[index])) && pay.means === (value[index].means || ""))
                return true
            value[index] = pay
        }
        lines.edited(value)
        return true
    }

    function paidBy(index, means) {
        if ((lines.value[index].means || "") === means)
            return
        const value = lines.value.slice()
        value[index] = Object.assign({}, value[index], { means: means })
        lines.edited(value)
    }

    onWhoseChanged: lines.unread = false

    // Words whose line is gone: in sight in the field that adds one, which keeps them as it is left.
    function keepWords(words) {
        adding.text = [adding.text.trim(), words.trim()].filter(w => w !== "").join(" ")
        adding.forceActiveFocus()
    }

    KeptRows {
        id: lineRows

        list: lines.value
        whose: lines.whose
        // The line typed in was taken out elsewhere: its words go on in the field that adds one.
        onTypedGone: words => lines.keepWords(words)

        delegate: RowLayout {
            id: row

            required property int rowKey
            readonly property var modelData: lineRows.entry(row.rowKey)
            required property int index
            readonly property string said: lines.sioul.payText(JSON.stringify(row.modelData))

            Layout.fillWidth: true
            spacing: 6

            FormField {
                id: line

                objectName: "payLine:" + row.index
                Layout.fillWidth: true
                readOnly: !lines.editable
                given: [lines.theme.plain(row.said)]
                background: Rectangle {
                    color: line.activeFocus ? lines.theme.surface : "transparent"
                    radius: 4
                }
                Accessible.name: row.said
                onTextEdited: lines.begun()
                onEditingFinished: {
                    if (row.index >= 0)
                        lines.changed(row.index, line.text)
                }
            }
            PlainComboBox {
                objectName: "payMeans:" + row.index
                Layout.preferredWidth: 130
                enabled: lines.editable
                model: ["unsaid", "cash", "card"].map(m => lines.sioul.text("pay-means-" + m))
                currentIndex: Math.max(0, lines.means.indexOf(row.modelData.means || ""))
                Accessible.name: lines.sioul.text("pay-means")
                onActivated: index => lines.paidBy(row.index, lines.means[index])
            }
        }
    }
    FormField {
        id: adding

        whose: lines.whose
        given: [""]

        objectName: "payAdd"
        visible: lines.editable
        Layout.fillWidth: true
        placeholderText: lines.sioul.text("pay-add")
        Accessible.name: lines.sioul.text("pay-section")
        onAccepted: {
            if (lines.changed(-1, adding.text))
                adding.text = ""
        }
        onTextEdited: lines.begun()
        // Escape gives up what is typed here, before the card closes and keeps it.
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Escape && adding.text !== "")
                event.accepted = true
        }
        Keys.onEscapePressed: adding.clear()
        // Left without Enter, what reads is kept too: a sum typed is never lost.
        onEditingFinished: {
            if (adding.text.trim() !== "" && lines.changed(-1, adding.text))
                adding.text = ""
        }
    }
    Label {
        objectName: "payUnread"
        visible: lines.unread
        Layout.fillWidth: true
        text: lines.sioul.text("pay-unread")
        wrapMode: Text.Wrap
        color: lines.theme.muted
    }
}
