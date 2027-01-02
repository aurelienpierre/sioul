// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Compter » (ClientsPage.qml; docs/clients.md, "Count"): a question over
// every client's records, built from choices, answered as it is built. What
// is counted, among which records, when, for each of what, and only those
// where a field says something; then the figure, a line for each month,
// client or choice, each a press away from the records behind it. A question
// is kept by its name; an answer goes to a spreadsheet, with the clients'
// names or a number in place of each.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

ColumnLayout {
    id: count

    // The page it stands on (ClientsPage.qml): its acts, its records opened.
    required property var page
    required property var sioul
    required property var theme
    // Shown: nothing is asked while it is not.
    property bool active: false

    // The kinds of record and the questions kept (`clients-count-form`).
    property var form: ({ kinds: [], kept: [], problem: "" })
    // The question (`clients::count::Question`), and its answer as it last came.
    property var question: ({ kind: "", when: "", from: "", to: "", where: [], by: "", by_field: "", measure: "", of: "" })
    property var answer: null
    // The line whose records are shown: its key; null none, "*" the whole.
    property var opened: null
    property var behind: null
    readonly property var kind: count.form.kinds.find(k => k.id === count.question.kind) || null
    readonly property var fields: count.kind !== null ? count.kind.fields : []
    readonly property var figures: count.fields.filter(f => f.type === "number" || f.type === "amount" || f.type === "duration")
    readonly property var keptNow: count.form.kept.find(k => JSON.stringify(count.whole(k.question)) === JSON.stringify(count.whole(count.question))) || null

    // What can be chosen, each {text} and what it sets.
    readonly property var periods: [{ text: count.sioul.text("clients-count-ever"), id: "" }, { text: count.sioul.text("clients-count-this-month"), id: "month" }, { text: count.sioul.text("clients-count-last-month"), id: "last-month" }, { text: count.sioul.text("clients-count-this-year"), id: "year" }, { text: count.sioul.text("clients-count-last-year"), id: "last-year" }, { text: count.sioul.text("clients-count-range"), id: "range" }]
    readonly property var measures: {
        const out = [{ text: count.sioul.text("clients-count-records"), measure: "", of: "" }, { text: count.sioul.text("clients-count-clients"), measure: "clients", of: "" }]
        for (const f of count.figures)
            for (const m of ["sum", "average", "lowest", "highest", "median"])
                out.push({ text: f.name + ": " + count.sioul.text("clients-count-" + m).toLowerCase(), measure: m, of: f.id })
        return out
    }
    readonly property var groups: {
        const out = [{ text: count.sioul.text("clients-count-by-none"), by: "", by_field: "" }, { text: count.sioul.text("clients-count-month"), by: "month", by_field: "" }, { text: count.sioul.text("clients-count-year"), by: "year", by_field: "" }, { text: count.sioul.text("clients-count-client"), by: "client", by_field: "" }]
        for (const f of count.fields)
            if (["line", "choice", "choices", "yes-no", "supply"].indexOf(f.type) >= 0)
                out.push({ text: f.name, by: "field", by_field: f.id })
        return out
    }
    // The fields a condition can be about: an attachment, a supply and a day are not.
    readonly property var asked: count.fields.filter(f => ["line", "text", "number", "amount", "duration", "choice", "choices", "yes-no"].indexOf(f.type) >= 0)

    // A question with every part of it, in one order, so that two are compared.
    function whole(q) {
        return { kind: q.kind || "", when: q.when || "", from: q.from || "", to: q.to || "", where: (q.where || []).map(w => ({ field: w.field || "", op: w.op || "", value: w.value || "" })), by: q.by || "", by_field: q.by_field || "", measure: q.measure || "", of: q.of || "" }
    }
    function change(what) {
        count.question = count.whole(Object.assign({}, count.question, what))
        count.close()
        count.countAsk.again()
    }
    function take(q) {
        count.question = count.whole(q)
        // Set by hand: a day typed in them before no longer follows the question.
        fromField.date = count.question.from
        toField.date = count.question.to
        count.close()
        count.countAsk.again()
    }
    function close() {
        count.opened = null
        count.behind = null
    }
    // Another kind of record: its own fields, so what named the earlier one's goes.
    function choose(kind) {
        if (kind !== count.question.kind)
            count.change({ kind: kind, where: [], by: count.question.by === "field" ? "" : count.question.by, by_field: "", measure: count.question.of !== "" ? "" : count.question.measure, of: "" })
    }
    function reload() {
        count.formAsk.again()
        if (count.question.kind !== "")
            count.countAsk.again()
        if (count.opened !== null)
            count.behindAsk.again()
    }
    function opsOf(field) {
        if (["choice", "choices", "yes-no"].indexOf(field.type) >= 0)
            return ["is"]
        return field.type === "line" || field.type === "text" ? ["holds"] : ["at-least", "at-most"]
    }
    // What a condition's field can be, when it is a choice: {id, text}.
    function valuesOf(field) {
        if (field.type === "yes-no")
            return [{ id: "yes", text: count.sioul.text("clients-yes") }, { id: "no", text: count.sioul.text("clients-no") }]
        return (field.choices || []).map(c => ({ id: c.id, text: c.name }))
    }
    function condition(field) {
        const values = count.valuesOf(field)
        return { field: field.id, op: count.opsOf(field)[0], value: values.length > 0 ? values[0].id : "" }
    }
    // One whose operation its field can't answer any more (its type changed) takes one it can.
    function changeWhere(at, what) {
        const changed = Object.assign({}, count.question.where[at], what)
        const field = count.fields.find(f => f.id === changed.field)
        if (field && count.opsOf(field).indexOf(changed.op) < 0)
            changed.op = count.opsOf(field)[0]
        count.change({ where: count.question.where.map((w, i) => i === at ? changed : w) })
    }
    function show(key) {
        if (count.opened === key) {
            count.close()
            return
        }
        count.behind = null
        count.opened = key
        count.behindAsk.again()
    }

    onActiveChanged: if (count.active) count.reload()
    Component.onCompleted: if (count.active) count.reload()

    readonly property Asked formAsk: Asked {
        sioul: count.sioul
        kind: "clients-count-form"
        onArrived: text => {
            count.form = JSON.parse(text)
            if (count.kind === null && count.form.kinds.length > 0)
                count.choose(count.form.kinds[0].id)
        }
    }
    readonly property Asked countAsk: Asked {
        sioul: count.sioul
        kind: "clients-count"
        args: JSON.stringify({ question: count.question })
        onArrived: text => count.answer = JSON.parse(text)
    }
    readonly property Asked behindAsk: Asked {
        sioul: count.sioul
        kind: "clients-count-behind"
        args: JSON.stringify({ question: count.question, key: count.opened === "*" ? null : count.opened })
        onArrived: text => {
            if (count.opened !== null)
                count.behind = JSON.parse(text)
        }
    }

    FileDialog {
        id: exportPicker

        title: count.sioul.text("clients-count-export")
        fileMode: FileDialog.SaveFile
        nameFilters: ["CSV (*.csv)"]
        onAccepted: count.page.act("count-export", { question: count.question, names: !noNames.checked, to: exportPicker.selectedFile.toString() }, answer => {
            if (answer.problem === "")
                count.sioul.status = count.sioul.textWith("ui-saved", "path", answer.said || "")
        })
    }

    // One of the question's choices: its name, then what is chosen.
    component Choice: RowLayout {
        id: choice

        property string label: ""
        // [{text, …}], and the place of the one chosen.
        property var options: []
        property int at: 0
        property alias boxName: box.objectName

        signal chosen(var option)

        // Never wider than a phone's page: the box gives way, never its name.
        width: Math.min(implicitWidth, count.width)
        spacing: 6

        Label {
            text: choice.label
            textFormat: Text.PlainText
            color: count.theme.muted
        }
        PlainComboBox {
            id: box

            Layout.fillWidth: true
            Layout.preferredWidth: 220
            model: choice.options.map(o => count.theme.plain(o.text))
            currentIndex: Math.max(0, choice.at)
            Accessible.name: choice.label
            onActivated: index => choice.chosen(choice.options[index])
        }
    }

    // A figure: what it is about, the figure, and a bar beside the others'.
    component FigureLine: ItemDelegate {
        id: line

        property string name: ""
        property string words: ""
        property real part: -1
        property string key: ""

        Layout.fillWidth: true
        padding: 8
        Accessible.name: [line.name, line.words].filter(t => t !== "").join(": ")
        Accessible.description: count.sioul.text("clients-count-behind")
        background: Rectangle {
            color: line.hovered || count.opened === line.key ? count.theme.surface : "transparent"
            radius: count.theme.radius
            border.color: line.visualFocus ? count.theme.focus : "transparent"
        }
        contentItem: ColumnLayout {
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: line.name
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: count.theme.text
                }
                Label {
                    objectName: "countFigure"
                    text: line.words
                    textFormat: Text.PlainText
                    font.bold: line.key === "*"
                    color: count.theme.text
                }
            }
            Rectangle {
                visible: line.part >= 0
                Layout.fillWidth: true
                implicitHeight: 4
                radius: 2
                color: count.theme.line

                Rectangle {
                    width: parent.width * Math.min(1, Math.max(0, line.part))
                    height: parent.height
                    radius: 2
                    color: count.theme.accent
                }
            }
        }
        onClicked: count.show(line.key)
    }

    // The records behind the line open, each a press away.
    component BehindLines: ColumnLayout {
        id: lines

        property string key: ""

        visible: count.opened === lines.key && count.behind !== null
        Layout.fillWidth: true
        Layout.leftMargin: count.theme.indent
        spacing: 0

        Label {
            visible: text !== ""
            Layout.fillWidth: true
            text: count.behind !== null ? count.behind.problem : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: count.theme.warm
        }
        Repeater {
            model: lines.visible ? count.behind.rows : []

            delegate: ItemDelegate {
                id: record

                required property var modelData

                objectName: "countBehind"
                Layout.fillWidth: true
                Accessible.name: record.modelData.name + ", " + record.modelData.line
                contentItem: ColumnLayout {
                    spacing: 0

                    Label {
                        Layout.fillWidth: true
                        text: record.modelData.name
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: count.theme.text
                    }
                    Label {
                        Layout.fillWidth: true
                        text: record.modelData.line
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.pixelSize: 12
                        color: count.theme.muted
                    }
                }
                onClicked: count.page.openRow(record.modelData.client, record.modelData.kind, record.modelData.id, null)
            }
        }
    }

    spacing: 8

    // The questions kept, each asked again at a press.
    Flow {
        objectName: "countKept"
        visible: count.form.kept.length > 0
        Layout.fillWidth: true
        spacing: 8

        Label {
            height: 32
            verticalAlignment: Text.AlignVCenter
            text: count.sioul.text("clients-count-kept")
            color: count.theme.muted
        }
        Repeater {
            model: count.form.kept

            delegate: Button {
                required property var modelData

                objectName: "countKeptOne"
                highlighted: count.keptNow !== null && count.keptNow.id === modelData.id
                text: count.theme.plain(modelData.name)
                onClicked: count.take(modelData.question)
            }
        }
    }
    Label {
        visible: text !== ""
        Layout.fillWidth: true
        text: count.form.problem || ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: count.theme.warm
    }

    Flow {
        Layout.fillWidth: true
        spacing: 12

        Choice {
            boxName: "countWhat"
            label: count.sioul.text("clients-count-what")
            options: count.measures
            at: count.measures.findIndex(m => m.measure === count.question.measure && m.of === count.question.of)
            onChosen: option => count.change({ measure: option.measure, of: option.of })
        }
        Choice {
            boxName: "countOver"
            visible: count.form.kinds.length > 1
            label: count.sioul.text("clients-count-over")
            options: count.form.kinds.map(k => ({ text: k.name, id: k.id }))
            at: count.form.kinds.findIndex(k => k.id === count.question.kind)
            onChosen: option => count.choose(option.id)
        }
        Choice {
            boxName: "countWhen"
            label: count.sioul.text("clients-count-when")
            options: count.periods
            at: count.periods.findIndex(p => p.id === count.question.when)
            onChosen: option => count.change({ when: option.id })
        }
        Choice {
            boxName: "countBy"
            label: count.sioul.text("clients-count-by")
            options: count.groups
            at: count.groups.findIndex(g => g.by === count.question.by && g.by_field === count.question.by_field)
            onChosen: option => count.change({ by: option.by, by_field: option.by_field })
        }
    }
    Flow {
        visible: count.question.when === "range"
        Layout.fillWidth: true
        spacing: 12

        RowLayout {
            spacing: 6

            Label {
                text: count.sioul.text("clients-count-from")
                color: count.theme.muted
            }
            DateField {
                id: fromField

                objectName: "countFrom"
                theme: count.theme
                sioul: count.sioul
                given: [count.question.from]
                pickLabel: count.sioul.text("clients-count-from")
                onEdited: count.change({ from: fromField.date })
            }
        }
        RowLayout {
            spacing: 6

            Label {
                text: count.sioul.text("clients-count-to")
                color: count.theme.muted
            }
            DateField {
                id: toField

                objectName: "countTo"
                theme: count.theme
                sioul: count.sioul
                given: [count.question.to]
                pickLabel: count.sioul.text("clients-count-to")
                onEdited: count.change({ to: toField.date })
            }
        }
    }

    // Only those where a field says something: a line each, all of them holding.
    Repeater {
        model: count.question.where.length

        delegate: Flow {
            id: where

            required property int index
            readonly property var condition: count.question.where[where.index] || ({ field: "", op: "", value: "" })
            readonly property var field: count.fields.find(f => f.id === where.condition.field) || ({ id: "", name: "", type: "", unit: "", choices: [] })
            readonly property var values: count.valuesOf(where.field)
            readonly property var fits: count.opsOf(where.field)
            // As it was kept, beside those its field can answer now.
            readonly property var ops: ["is", "holds", "at-least", "at-most"].filter(o => o === where.condition.op && where.fits.indexOf(o) < 0).concat(where.fits)

            objectName: "countWhere"
            Layout.fillWidth: true
            spacing: 6

            PlainComboBox {
                objectName: "countField"
                width: 200
                model: count.asked.map(f => count.theme.plain(f.name))
                currentIndex: count.asked.findIndex(f => f.id === where.field.id)
                Accessible.name: count.sioul.text("clients-count-where")
                onActivated: index => count.changeWhere(where.index, count.condition(count.asked[index]))
            }
            Label {
                visible: where.ops.length === 1
                height: 32
                verticalAlignment: Text.AlignVCenter
                text: count.sioul.text("clients-count-" + where.ops[0])
                color: count.theme.muted
            }
            PlainComboBox {
                objectName: "countOp"
                visible: where.ops.length > 1
                width: 130
                model: where.ops.map(o => count.sioul.text("clients-count-" + o))
                currentIndex: Math.max(0, where.ops.indexOf(where.condition.op))
                Accessible.name: where.field.name
                onActivated: index => count.changeWhere(where.index, { op: where.ops[index] })
            }
            PlainComboBox {
                objectName: "countValue"
                visible: where.values.length > 0
                width: 200
                model: where.values.map(v => count.theme.plain(v.text))
                currentIndex: where.values.findIndex(v => v.id === where.condition.value)
                Accessible.name: count.sioul.textWith("clients-count-value", "field", where.field.name)
                onActivated: index => count.changeWhere(where.index, { value: where.values[index].id })
            }
            FormField {
                id: typed

                objectName: "countTyped"
                visible: where.fits[0] !== "is"
                width: 160
                given: [where.condition.value]
                inputMethodHints: where.fits[0] === "holds" ? Qt.ImhNone : Qt.ImhFormattedNumbersOnly
                Accessible.name: count.sioul.textWith("clients-count-value", "field", where.field.name)
                onEditingFinished: if (typed.text !== where.condition.value) count.changeWhere(where.index, { value: typed.text })
            }
            Label {
                visible: text !== "" && where.fits[0] !== "is"
                height: 32
                verticalAlignment: Text.AlignVCenter
                text: where.field.unit || ""
                textFormat: Text.PlainText
                color: count.theme.muted
            }
            Button {
                objectName: "countWhereRemove"
                flat: true
                text: count.sioul.text("ui-remove")
                Accessible.name: text + ": " + where.field.name
                onClicked: count.change({ where: count.question.where.filter((w, i) => i !== where.index) })
            }
        }
    }
    Button {
        objectName: "countWhereAdd"
        visible: count.asked.length > 0
        flat: true
        text: count.sioul.text("clients-count-where")
        onClicked: count.change({ where: count.question.where.concat([count.condition(count.asked[0])]) })
    }

    // The answer.
    ColumnLayout {
        visible: count.answer !== null
        Layout.fillWidth: true
        spacing: 0

        Label {
            objectName: "countProblem"
            visible: text !== ""
            Layout.fillWidth: true
            text: count.answer !== null ? count.answer.problem : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: count.theme.warm
        }
        Label {
            objectName: "countNone"
            visible: count.answer !== null && count.answer.problem === "" && count.answer.records === 0
            Layout.fillWidth: true
            text: count.sioul.text("clients-count-none")
            wrapMode: Text.Wrap
            color: count.theme.muted
        }
        Repeater {
            model: count.answer !== null ? count.answer.lines : []

            delegate: ColumnLayout {
                id: figure

                required property var modelData

                Layout.fillWidth: true
                spacing: 0

                FigureLine {
                    objectName: "countLine"
                    name: figure.modelData.name
                    words: figure.modelData.words
                    part: figure.modelData.part
                    key: figure.modelData.key
                }
                BehindLines {
                    key: figure.modelData.key
                }
            }
        }
        FigureLine {
            objectName: "countWhole"
            visible: count.answer !== null && count.answer.records > 0
            name: count.sioul.text("clients-count-whole")
            words: count.answer !== null ? count.answer.total : ""
            key: "*"
        }
        BehindLines {
            key: "*"
        }
        Label {
            objectName: "countUnsaid"
            visible: count.answer !== null && count.answer.unsaid > 0
            Layout.fillWidth: true
            text: count.answer !== null ? count.sioul.textCounted("clients-count-no-number", count.answer.unsaid) : ""
            wrapMode: Text.Wrap
            color: count.theme.muted
        }
        Label {
            visible: count.answer !== null && count.answer.damaged > 0
            Layout.fillWidth: true
            text: count.sioul.text("clients-count-damaged")
            wrapMode: Text.Wrap
            color: count.theme.warm
        }
    }

    // What is done with it: kept by a name, or put in a file.
    Flow {
        visible: count.answer !== null && count.answer.problem === "" && count.keptNow === null
        Layout.fillWidth: true
        spacing: 8

        TextField {
            id: keepName

            objectName: "countName"
            width: 220
            placeholderText: count.sioul.text("clients-count-name")
            Accessible.name: count.sioul.text("clients-count-name")
            onAccepted: keepButton.clicked()
        }
        Button {
            id: keepButton

            objectName: "countKeep"
            enabled: keepName.text.trim() !== ""
            text: count.sioul.text("clients-count-keep")
            onClicked: count.page.act("question-keep", { name: keepName.text.trim(), question: count.question }, answer => {
                if (answer.problem !== "")
                    return
                keepName.text = ""
                count.formAsk.again()
            })
        }
    }
    Button {
        objectName: "countForget"
        visible: count.keptNow !== null
        flat: true
        text: count.keptNow !== null ? count.theme.plain(count.sioul.textWith("clients-count-forget", "name", count.keptNow.name)) : ""
        onClicked: count.page.act("question-forget", { id: count.keptNow.id }, () => count.formAsk.again())
    }
    Flow {
        visible: Qt.platform.os !== "android" && count.answer !== null && count.answer.records > 0
        Layout.fillWidth: true
        spacing: 8

        Button {
            objectName: "countExport"
            text: count.sioul.text("clients-count-export")
            onClicked: {
                exportPicker.selectedFile = exportPicker.currentFolder + "/" + encodeURIComponent(count.sioul.textWith("clients-count-file", "day", Qt.formatDate(new Date(), "yyyy-MM-dd")) + ".csv")
                exportPicker.open()
            }
        }
        CheckBox {
            id: noNames

            objectName: "countNoNames"
            visible: count.question.by === "client"
            text: count.sioul.text("clients-count-no-names")
        }
    }
}
