// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A record of a client's file (ClientsPage.qml; `clients::view::RowView`): its
// day and its hour, then its kind's fields in their order, each by its type.
// A session begins here with its appointment's day and hour, the cursor in
// the first field; one saved with nothing filled is not kept. Only the fields
// changed are written, its day and hour like them, so that what another device
// wrote meanwhile stays; one written with a newer template shows, and nothing
// of it changes here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // The page it stands on (ClientsPage.qml): its acts.
    required property var page
    required property var sioul
    required property var theme

    property var asked: ({ client: "", kind: "", id: "", visit: null })
    property var row: null
    // The fields changed, by id: what each holds now.
    property var changed: ({})
    // What each field held as it was last in sight, by id: one touched here keeps what it began from.
    property var seen: ({})
    property string problem: ""
    property bool saving: false
    // The attachments added to the client's file from here.
    property var filesAdded: []
    readonly property var files: dialog.row === null ? [] : (dialog.row.files || []).concat(dialog.filesAdded.filter(f => !(dialog.row.files || []).some(there => there.id === f.id)))
    // Which opening of the form this is: an answer that comes once it was left for another is the
    // page's to say (ClientsPage.qml), and changes nothing here.
    property int turn: 0
    // Its own health mark as the form holds it, as it is kept, and the version read that taking it
    // off goes over; then what makes it health already, in words: its kind, or a marked field filled.
    property bool health: false
    property bool healthKept: false
    property string read: ""
    property bool rereads: false
    readonly property string healthBy: {
        if (dialog.row === null)
            return ""
        if ((dialog.row.health_by || "") !== "")
            return dialog.row.health_by
        const filled = value => value !== null && value !== undefined && (Array.isArray(value) ? value.length > 0 : String(value).trim() !== "")
        const by = dialog.row.fields.find(f => (f.health_by || "") !== "" && filled(dialog.touched(f.id) ? dialog.changed[f.id] : f.value))
        return by !== undefined ? by.health_by : ""
    }
    readonly property bool readOnly: dialog.row !== null && dialog.row.read_only === true

    readonly property Asked rowAsk: Asked {
        sioul: dialog.sioul
        fresh: true
        onArrived: text => {
            // Read once: an answer made again while it is written never takes what was typed. Once
            // more when the record was changed elsewhere, for what arrived (`takeArrived`).
            if (!dialog.visible || dialog.row !== null && !dialog.rereads)
                return
            const got = JSON.parse(text)
            if (dialog.rereads) {
                dialog.rereads = false
                if (!got.gone)
                    dialog.takeArrived(got)
                return
            }
            if (got.gone) {
                dialog.problem = got.problem || ""
                return
            }
            // The one form serves every record: its day and hour are set by hand, whatever was typed for the last one.
            dialog.day = got.day
            dialog.time = got.time
            dayField.date = got.day
            timeField.text = got.time
            dialog.whenSeen = [got.day, got.time]
            dialog.health = got.health === true
            dialog.healthKept = dialog.health
            dialog.read = got.read || ""
            dialog.look(got)
            dialog.row = got
            Qt.callLater(dialog.focusFirst)
        }
    }
    // Its day and hour as they are kept.
    property string day: ""
    property string time: ""
    // The two as they were last in sight untouched, and what the record holds now when one typed
    // here was changed elsewhere too, in words ("" nothing to say).
    property var whenSeen: ["", ""]
    property string whenNow: ""

    function begin(asked) {
        dialog.turn += 1
        dialog.asked = asked
        dialog.row = null
        dialog.changed = {}
        dialog.seen = {}
        dialog.problem = ""
        dialog.saving = false
        dialog.rereads = false
        dialog.whenNow = ""
        dialog.filesAdded = []
        dialog.open()
        dialog.rowAsk.kind = "client-row"
        dialog.rowAsk.args = JSON.stringify({ client: asked.client, kind: asked.kind, id: asked.id, start: asked.visit ? asked.visit.start : 0 })
        dialog.rowAsk.again(true)
    }
    // The first field takes the keyboard, once the form is laid out.
    signal firstWanted
    function focusFirst() {
        if (dialog.visible && !dialog.readOnly)
            dialog.firstWanted()
    }
    function touched(id) {
        return Object.prototype.hasOwnProperty.call(dialog.changed, id)
    }
    // What is in sight of each field not touched here.
    function look(got) {
        const seen = Object.assign({}, dialog.seen)
        got.fields.filter(f => !dialog.touched(f.id)).forEach(f => seen[f.id] = JSON.stringify(f.value))
        dialog.seen = seen
    }
    // What was typed in field `f`, in words.
    function typedWords(f) {
        const value = dialog.changed[f.id]
        if (f.type === "yes-no")
            return value === true ? dialog.sioul.text("clients-yes") : value === false ? dialog.sioul.text("clients-no") : ""
        if (f.type === "choice" || f.type === "choices")
            return (f.choices || []).filter(c => Array.isArray(value) ? value.indexOf(c.id) >= 0 : value === c.id).map(c => c.name).join(", ")
        if (f.type === "supply")
            return dialog.supplyLines(f).map(l => l.name + " × " + l.quantity).join(", ")
        if (f.type === "attachment")
            return (value || []).map(id => (dialog.files.find(a => a.id === id) || { name: dialog.sioul.text("clients-file-gone") }).name).join(", ")
        return value === null || value === undefined ? "" : String(value)
    }
    // What field `f` holds as the form has it now.
    function listOf(f) {
        const value = dialog.touched(f.id) ? dialog.changed[f.id] : f.value
        return Array.isArray(value) ? value : []
    }
    // The supplies of field `f`, each with its name: one no longer offered keeps the one it was read with.
    function supplyLines(f) {
        const names = (dialog.row !== null ? dialog.row.supplies || [] : []).concat(Array.isArray(f.value) ? f.value : [])
        return dialog.listOf(f).map(l => ({ id: l.id, quantity: l.quantity, name: (names.find(n => n.id === l.id && n.name) || { name: l.id }).name }))
    }
    // Files of this device's put in the client's file, then in field `id`.
    function addFiles(f) {
        const turn = dialog.turn
        dialog.page.attach(dialog.asked.client, answer => {
            if (turn !== dialog.turn)
                return
            dialog.problem = answer.problem || ""
            const made = answer.files || []
            if (made.length === 0)
                return
            dialog.filesAdded = dialog.filesAdded.concat(made)
            dialog.change(f.id, dialog.listOf(f).concat(made.map(a => a.id)))
        })
    }
    // The record as another device left it meanwhile: each thing not touched here shows it, what was
    // typed stays, and under it what the record holds now when that is not what was in sight.
    // Marked, it is ticked again: taking the mark off is asked over what is in sight. One that can
    // only be read here now keeps what was typed in sight, to be copied.
    function takeArrived(got) {
        const fixed = got.read_only === true
        const typed = f => {
            const value = dialog.changed[f.id]
            const now = fixed || JSON.stringify(f.value) !== dialog.seen[f.id]
            return Object.assign({}, f, { value: f.type === "choice" ? (value ? [value] : []) : value, says: "", words: dialog.typedWords(f), now: now ? dialog.sioul.textWith("clients-field-now", "value", f.words || "–") : "" })
        }
        dialog.look(got)
        if (fixed)
            dialog.problem = ""
        // The day and the hour as the fields: each followed while untouched, said when it was typed.
        const typedDay = dayField.date !== dialog.day
        const typedTime = timeField.text.trim() !== dialog.time
        if (!typedDay)
            dayField.date = got.day
        if (!typedTime)
            timeField.text = got.time
        const held = []
        if (typedDay && got.day !== dayField.date && (fixed || got.day !== dialog.whenSeen[0]))
            held.push(got.day || "–")
        if (typedTime && got.time !== timeField.text.trim() && (fixed || got.time !== dialog.whenSeen[1]))
            held.push(got.time || "–")
        dialog.whenNow = held.length > 0 ? dialog.sioul.textWith("clients-field-now", "value", held.join("  ·  ")) : ""
        dialog.whenSeen = [typedDay ? dialog.whenSeen[0] : got.day, typedTime ? dialog.whenSeen[1] : got.time]
        dialog.day = got.day
        dialog.time = got.time
        dialog.healthKept = got.health === true
        dialog.health = dialog.healthKept
        dialog.read = got.read || ""
        dialog.row = Object.assign({}, got, { fields: got.fields.map(f => dialog.touched(f.id) ? typed(f) : f) })
    }
    function change(id, value) {
        const changed = Object.assign({}, dialog.changed)
        changed[id] = value
        dialog.changed = changed
    }
    // Its appointment's card, over the page; what was typed here first is saved or given up by hand.
    function openAppointment(about) {
        if (Object.keys(dialog.changed).length > 0 || dayField.date !== dialog.day || timeField.text.trim() !== dialog.time || dialog.health !== dialog.healthKept) {
            dialog.problem = dialog.sioul.text("clients-save-first")
            return
        }
        dialog.close()
        dialog.page.window.openThing({ uri: about.uri, kind: "event", key: about.key, title: about.title, start: about.start })
    }
    function save() {
        if (dialog.saving || dialog.row === null)
            return
        // A quantity still being typed is taken as it stands.
        const typing = scroll.Window.activeFocusItem
        if (typing && String(typing.objectName).startsWith("supplyQuantity:"))
            typing.editingFinished()
        dialog.saving = true
        dialog.problem = ""
        const turn = dialog.turn
        const visit = dialog.asked.visit
        const day = dayField.date
        const time = timeField.text.trim()
        const asked = { client: dialog.asked.client, kind: dialog.asked.kind, id: dialog.asked.id, fields: dialog.changed, event: visit ? visit.uri : "", start: visit ? visit.start : 0, rid: visit ? visit.rid || "" : "" }
        // Sent together, and only when one changed: written again, an hour of another time zone would move its day.
        if (dialog.asked.id === "" || day !== dialog.day || time !== dialog.time)
            Object.assign(asked, { day: day, time: time })
        const health = dialog.health
        // What was ticked, in sight or under what says it too; only taken off, over the one read alone.
        if (health !== dialog.healthKept)
            Object.assign(asked, health ? { health: true } : { health: false, generation: dialog.read })
        dialog.page.act("row", asked, answer => {
            if (turn !== dialog.turn)
                return
            dialog.saving = false
            if (answer.problem === "") {
                dialog.close()
                return
            }
            dialog.problem = answer.problem
            // Written, and something after it failed: Save again goes to that record, never to a second one.
            if ((answer.id || "") !== "") {
                dialog.healthKept = health
                dialog.read = ""
            } else if (answer.changed === true) {
                dialog.rereads = true
                dialog.rowAsk.again(true)
            }
            if (dialog.asked.id === "" && (answer.id || "") !== "") {
                dialog.asked = Object.assign({}, dialog.asked, { id: answer.id })
                dialog.day = day
                dialog.time = time
            }
        })
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    // What is typed is never lost by a press outside: Cancel or Esc says it.
    closePolicy: Popup.CloseOnEscape
    width: Math.min(560, (parent ? dialog.roomWidth : 560) - 2 * dialog.theme.gap)
    title: dialog.row === null ? dialog.sioul.text("clients-record") : dialog.theme.plain(dialog.row.kind_name + "  ·  " + dialog.row.client_name)

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 8

            Label {
                visible: dialog.readOnly
                Layout.fillWidth: true
                text: dialog.sioul.text("clients-row-read-only")
                wrapMode: Text.Wrap
                color: dialog.theme.muted
            }
            RowLayout {
                visible: dialog.row !== null
                enabled: !dialog.readOnly
                Layout.fillWidth: true
                spacing: 8

                DateField {
                    id: dayField

                    objectName: "clientRowDay"
                    theme: dialog.theme
                    sioul: dialog.sioul
                    pickLabel: dialog.sioul.text("clients-day")
                }
                TextField {
                    id: timeField

                    objectName: "clientRowTime"
                    Layout.preferredWidth: 90
                    placeholderText: "14:00"
                    inputMethodHints: Qt.ImhTime
                    Accessible.name: dialog.sioul.text("clients-hour")
                }
                Item {
                    Layout.fillWidth: true
                }
            }
            Label {
                objectName: "clientRowWhenNow"
                visible: dialog.whenNow !== ""
                Layout.fillWidth: true
                text: dialog.whenNow
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.warm
            }
            // The appointment it was written on; one no longer there is said, and opens nothing.
            Button {
                objectName: "clientRowAppointment"
                readonly property var about: dialog.row !== null && dialog.row.appointment ? dialog.row.appointment : null

                visible: about !== null
                enabled: about !== null && (about.key || "") !== ""
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                flat: true
                icon.name: "view-calendar"
                icon.color: dialog.theme.text
                text: about === null ? "" : dialog.theme.plain([about.day, about.time, about.title].filter(t => (t || "") !== "").join("  ·  "))
                onClicked: dialog.openAppointment(about)
            }
            HealthMark {
                objectName: "clientRowHealth"
                visible: dialog.row !== null && (!dialog.readOnly || on || by !== "")
                enabled: !dialog.readOnly
                Layout.fillWidth: true
                sioul: dialog.sioul
                theme: dialog.theme
                on: dialog.health
                by: dialog.healthBy
                onMarked: on => dialog.health = on
            }
            KeptRows {
                id: fieldRows

                keyOf: field => field.id
                list: dialog.row !== null ? dialog.row.fields : []

                delegate: ColumnLayout {
                    id: field

                    required property int rowKey
                    readonly property var modelData: fieldRows.entry(field.rowKey)
                    required property int index
                    // The choices ticked, by id; one no longer offered stays among them.
                    property var ticked: Array.isArray(field.modelData.value) ? field.modelData.value : []
                    readonly property bool lists: ["supply", "attachment"].indexOf(field.modelData.type) >= 0
                    // Shown and never written here: a type this Sioul does not know, a value of a
                    // newer template, supplies or attachments that do not read as such.
                    readonly property bool fixed: dialog.readOnly || (field.lists ? (field.modelData.says || "") !== "" : ["line", "text", "number", "amount", "day", "duration", "choice", "choices", "yes-no"].indexOf(field.modelData.type) < 0)
                    // A value its editor can't show, written before the field's type changed: said under it.
                    readonly property bool apart: !field.fixed && (field.modelData.says || "") !== "" && ["day", "choice", "choices", "yes-no"].indexOf(field.modelData.type) >= 0
                    readonly property bool typedLine: ["line", "number", "amount", "duration"].indexOf(field.modelData.type) >= 0

                    function focusField() {
                        for (const one of [lineEdit, textEdit, choiceEdit, yesEdit]) {
                            if (one.visible) {
                                one.forceActiveFocus()
                                return
                            }
                        }
                    }

                    Connections {
                        target: dialog

                        function onFirstWanted() {
                            if (field.index === 0)
                                field.focusField()
                        }
                    }

                    objectName: "clientField"
                    // Supplies are asked of who keeps some, and shown wherever a record used some.
                    visible: field.modelData.type !== "supply" || (dialog.row !== null && (dialog.row.supplies || []).length > 0) || (field.modelData.words || "") !== "" || dialog.listOf(field.modelData).length > 0
                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        text: field.modelData.name + (field.modelData.unit !== "" ? " (" + field.modelData.unit + ")" : "")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: dialog.theme.muted
                    }
                    TextEdit {
                        objectName: "clientFieldFixed"
                        visible: field.fixed
                        Layout.fillWidth: true
                        text: field.modelData.words !== "" ? field.modelData.words : "–"
                        textFormat: TextEdit.PlainText
                        wrapMode: TextEdit.Wrap
                        readOnly: true
                        selectByMouse: true
                        font: dialog.font
                        color: dialog.theme.text
                        selectionColor: dialog.theme.accent
                        selectedTextColor: dialog.theme.accentText
                        Accessible.role: Accessible.StaticText
                        Accessible.name: field.modelData.name + ": " + text
                    }
                    TextField {
                        id: lineEdit

                        objectName: "clientFieldLine"
                        visible: !field.fixed && field.typedLine
                        Layout.fillWidth: true
                        text: field.typedLine && field.modelData.value !== null ? String(field.modelData.value) : ""
                        Accessible.name: field.modelData.name
                        onTextEdited: dialog.change(field.modelData.id, lineEdit.text)
                        onAccepted: dialog.save()
                    }
                    Loader {
                        active: textEdit.visible
                        visible: active
                        Layout.fillWidth: true

                        sourceComponent: Component {
                            MarkdownBar {
                                sioul: dialog.sioul
                                theme: dialog.theme
                                field: textEdit
                            }
                        }
                    }
                    MarkdownField {
                        id: textEdit

                        property bool ready: false
                        readonly property string holds: field.modelData.type === "text" && field.modelData.value !== null ? String(field.modelData.value) : ""

                        // Shown, never taken for something typed.
                        function fill() {
                            textEdit.ready = false
                            textEdit.show(textEdit.holds)
                            textEdit.ready = true
                        }

                        objectName: "clientFieldText"
                        visible: !field.fixed && field.modelData.type === "text"
                        Layout.fillWidth: true
                        Layout.minimumHeight: 80
                        theme: dialog.theme
                        Accessible.name: field.modelData.name
                        onTextChanged: if (textEdit.ready) dialog.change(field.modelData.id, textEdit.written())
                        onFinished: dialog.save()
                        onHoldsChanged: if (textEdit.ready && !dialog.touched(field.modelData.id)) textEdit.fill()
                        Component.onCompleted: textEdit.fill()
                    }
                    Loader {
                        active: !field.fixed && field.modelData.type === "day"
                        visible: active

                        sourceComponent: Component {
                            DateField {
                                id: dayEdit

                                theme: dialog.theme
                                sioul: dialog.sioul
                                pickLabel: field.modelData.name
                                given: [field.modelData.value !== null && !field.apart ? String(field.modelData.value) : ""]
                                onEdited: dialog.change(field.modelData.id, dayEdit.date)
                            }
                        }
                    }
                    PlainComboBox {
                        id: choiceEdit

                        readonly property var ids: [""].concat((field.modelData.choices || []).map(c => c.id))

                        objectName: "clientFieldChoice"
                        visible: !field.fixed && field.modelData.type === "choice"
                        Layout.fillWidth: true
                        model: ["–"].concat((field.modelData.choices || []).map(c => dialog.theme.plain(c.name)))
                        currentIndex: Math.max(0, choiceEdit.ids.indexOf((Array.isArray(field.modelData.value) ? field.modelData.value : [])[0] || ""))
                        Accessible.name: field.modelData.name
                        onActivated: index => dialog.change(field.modelData.id, choiceEdit.ids[index])
                    }
                    PlainComboBox {
                        id: yesEdit

                        objectName: "clientFieldYesNo"
                        visible: !field.fixed && field.modelData.type === "yes-no"
                        model: ["–", dialog.sioul.text("clients-yes"), dialog.sioul.text("clients-no")]
                        currentIndex: field.modelData.value === true ? 1 : field.modelData.value === false ? 2 : 0
                        Accessible.name: field.modelData.name
                        onActivated: index => dialog.change(field.modelData.id, index === 0 ? null : index === 1)
                    }
                    Flow {
                        visible: !field.fixed && field.modelData.type === "choices"
                        Layout.fillWidth: true
                        spacing: 8

                        Repeater {
                            model: field.modelData.type === "choices" ? field.modelData.choices : []

                            delegate: CheckBox {
                                id: tick

                                required property var modelData

                                objectName: "clientFieldTick"
                                text: dialog.theme.plain(tick.modelData.name)
                                checked: (Array.isArray(field.modelData.value) ? field.modelData.value : []).indexOf(tick.modelData.id) >= 0
                                onToggled: {
                                    const others = field.ticked.filter(id => id !== tick.modelData.id)
                                    field.ticked = tick.checked ? others.concat([tick.modelData.id]) : others
                                    dialog.change(field.modelData.id, field.ticked)
                                }
                            }
                        }
                    }
                    Loader {
                        active: !field.fixed && field.modelData.type === "supply"
                        visible: active
                        Layout.fillWidth: true

                        sourceComponent: Component {
                            SupplyLines {
                                objectName: "clientFieldSupplies"
                                sioul: dialog.sioul
                                theme: dialog.theme
                                choices: dialog.row !== null ? dialog.row.supplies || [] : []
                                value: dialog.supplyLines(field.modelData)
                                onEdited: value => dialog.change(field.modelData.id, value)
                            }
                        }
                    }
                    Loader {
                        active: !field.fixed && field.modelData.type === "attachment"
                        visible: active
                        Layout.fillWidth: true

                        sourceComponent: Component {
                            ClientFieldFiles {
                                objectName: "clientFieldFiles"
                                sioul: dialog.sioul
                                theme: dialog.theme
                                what: field.modelData.name
                                files: dialog.files
                                value: dialog.listOf(field.modelData)
                                onEdited: value => dialog.change(field.modelData.id, value)
                                onOpened: id => dialog.page.openFile(id, dialog.asked.client)
                                onWanted: dialog.addFiles(field.modelData)
                            }
                        }
                    }
                    Label {
                        objectName: "clientFieldNow"
                        visible: (field.modelData.now || "") !== ""
                        Layout.fillWidth: true
                        text: field.modelData.now || ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: dialog.theme.warm
                    }
                    Label {
                        objectName: "clientFieldSays"
                        visible: (field.modelData.says || "") !== ""
                        Layout.fillWidth: true
                        text: (field.apart && field.modelData.words !== "" ? field.modelData.words + "  ·  " : "") + (field.modelData.says || "")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: dialog.theme.muted
                    }
                }
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: dialog.sioul.text("ui-save")
        mainEnabled: dialog.row !== null && !dialog.readOnly && !dialog.saving
        problem: dialog.problem
        onAccepted: dialog.save()
        onRejected: dialog.reject()

        Button {
            objectName: "clientRowRemove"
            visible: dialog.row !== null && dialog.asked.id !== ""
            flat: true
            text: dialog.sioul.text("ui-remove")
            onClicked: {
                dialog.page.act("remove", { what: "row", client: dialog.asked.client, kind: dialog.asked.kind, id: dialog.asked.id })
                dialog.close()
            }
        }
    }
}
