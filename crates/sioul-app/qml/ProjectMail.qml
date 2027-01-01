// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A project's mail card: "Mail that comes here by itself", a face over the
// rules (docs/rules.md, "Faces"; the design of 11 December 2026, §6). Each
// block is one rule "when a message arrives … tie it to this project", one
// row of Mail on the Rules page, shown as the five lists a route had: words
// of its subject and the sender's domain first, then, folded while empty,
// the sender's address, words of its text, words of an attachment's name.
// Every list that is filled must hold; inside a list, any value is enough.
// A value is typed and entered (Enter or a comma); × takes it off, and
// Backspace in an empty field the last one. Each change is written at once
// (`setProjectMail`), with Undo in the status line; a new block makes its
// rule at its first value. The block's switch is its rule's; its menu ⋮:
// Make a task of each message…, More conditions… (the rules' own editor,
// what it does fixed to this project), Remove (Undo). A rule of the project
// the card cannot say is listed as its sentence with Edit in Rules. A route
// not converted yet shows as a block all the same: the first change made
// here converts the project's routes, as Rules' Convert does, in the same
// Undo. The foot says that replies follow, and "These as rules" opens Mail's
// section of the Rules page, searched for the project. Shown on the
// project's page (ProjectsPage.qml); read again when the rules change.
//
// The same card for a budget (`budget` set, BudgetsPage.qml): "Mail that
// counts here", one block per rule "when a message arrives … propose (or
// plan) a line in this budget" (`budgetMail`, `setBudgetMail`), each with
// its way, money out or money in, chosen above the block and written at
// once with Undo; a new block proposes money out unless its way is
// chosen before its first value, of the message's amount. Its budget's
// mail rules not folded into the rules yet are listed as their sentences,
// read-only; those kept in the budgets' file by your choice (the fold's
// Undo) are said so once, with "Make them rules" (`foldBudgetMail`, with
// Undo). No task to make, no foot about replies; "These as rules" opens
// Mail's section of the Rules page.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: card

    objectName: "projectMail"

    required property var sioul
    required property var theme
    // The window, for the rules' editor (main.qml's `editRuleScoped`); none in a test.
    property var window: null
    // The project, by its id.
    property string project: ""
    // Or a budget, by its id: the budget's mail card.
    property string budget: ""
    readonly property bool forBudget: card.budget !== ""
    // A phone's width.
    property bool narrow: width < 520

    // What `projectMail` gives: {blocks: [{id, on, lists, sentence, rule, route}], others: [{id, on,
    // sentence}], routes, readOnly}; a budget's also `stays`, its mail rules kept in the file by choice.
    property var shown: ({ blocks: [], others: [], routes: 0, readOnly: false, stays: 0 })
    // A block being made, before its first value: shown, written at that value.
    property bool adding: false
    // What the last write refused, in words ("" none).
    property string refused: ""
    // A budget's ways, in the order of the way's list: money out, money in.
    readonly property var ways: ["debit", "credit"]
    // The way a budget's new block takes at its first value, chosen before it.
    property string newWay: "debit"

    // The five lists, in their order: the first two always shown, the others folded while empty.
    readonly property var lists: [
        { field: "subject", text: "project-mail-subject" },
        { field: "sender-domain", text: "project-mail-domain" },
        { field: "sender", text: "project-mail-address" },
        { field: "text", text: "project-mail-text" },
        { field: "attachment", text: "project-mail-attachment" }
    ]
    readonly property var blocks: card.adding ? (card.shown.blocks || []).concat([{ id: "", on: true, lists: {}, sentence: "", rule: null, route: false }]) : (card.shown.blocks || [])

    // What a block's rows are known by, by its rule's id, where that is not the id itself: a rule
    // just made goes on in the row of the block that was being filled.
    property var names: ({})
    function nameOf(block) {
        return block.id === "" ? "new " + card.made : card.names[block.id] || block.id
    }
    property int made: 0
    // A block's write answered with its rule's id: the same row from now on, and the next new one another.
    function named(block, id) {
        if (!id || id === block.id)
            return
        const names = Object.assign({}, card.names)
        names[id] = card.nameOf(block)
        card.names = names
        if (block.id === "")
            card.made += 1
    }

    // A word typed in the block of a rule removed elsewhere (`field`, its list): in sight in the
    // same list of a new block, written when it is entered, never in another rule.
    property string typedField: ""
    signal handed(string field, string words)
    function keepWord(words) {
        card.adding = true
        card.handed(card.typedField, words)
    }

    // A write under way: read once it has answered.
    property bool writing: false

    function reload() {
        if (card.writing || (card.project === "" && card.budget === ""))
            return
        const read = card.forBudget ? card.sioul.budgetMail(card.budget) : card.sioul.projectMail(card.project)
        card.shown = JSON.parse(read || "null") || { blocks: [], others: [], routes: 0, readOnly: false, stays: 0 }
    }

    // A block's lists with one of them changed, written at once; a new block's rule made at its
    // first value. Emptied, the block's rule goes (Remove, with its Undo).
    function write(block, field, values) {
        const lists = Object.assign({}, block.lists || {})
        lists[field] = values
        const empty = card.lists.every(l => (lists[l.field] || []).length === 0)
        if (empty) {
            if (block.id !== "")
                card.remove(block)
            if (block.id === "")
                card.adding = false
            card.reload()
            return true
        }
        card.writeMail(block, lists, block.id === "" && card.forBudget ? card.newWay : "")
        // Its rule read before its block being made goes: the same row, the keyboard still in it.
        card.reload()
        if (block.id === "" && card.refused === "") {
            card.adding = false
            card.newWay = "debit"
        }
        return card.refused === ""
    }
    // A block written: its answer, {id, error}, its refusal said and its rule's id known.
    function writeMail(block, lists, way) {
        card.writing = true
        const answer = JSON.parse(card.setMail(block.id, lists, way) || "{}")
        card.writing = false
        card.refused = answer.error || ""
        if (card.refused === "")
            card.named(block, answer.id || "")
        return answer
    }
    // One block written, the project's or the budget's (a budget's way given, or "" as it is).
    function setMail(id, lists, way) {
        return card.forBudget ? card.sioul.setBudgetMail(card.budget, id, JSON.stringify(lists), way || "") : card.sioul.setProjectMail(card.project, id, JSON.stringify(lists))
    }
    // A budget's block: its way as its rule says it (money in for "credit"), a new block's as chosen.
    function wayOf(block) {
        if (block.id === "")
            return card.newWay
        const direction = block.rule && block.rule.then && block.rule.then["with"] ? String(block.rule.then["with"].direction || "") : ""
        return ["credit", "in"].indexOf(direction) >= 0 ? "credit" : "debit"
    }
    // Its way switched, written at once with Undo; a new block's kept for its first value.
    function setWay(block, way) {
        if (card.wayOf(block) === way)
            return
        if (block.id === "") {
            card.newWay = way
            return
        }
        card.writeMail(block, block.lists || {}, way)
        card.reload()
    }
    // Words added to a list: whether they were written.
    function add(block, field, typed) {
        const words = String(typed).split(",").map(w => w.trim()).filter(w => w !== "")
        if (words.length === 0)
            return true
        const values = ((block.lists || {})[field] || []).slice()
        for (const w of words) {
            if (!values.some(v => v.toLowerCase() === w.toLowerCase()))
                values.push(w)
        }
        return card.write(block, field, values)
    }
    function takeOff(block, field, at) {
        card.write(block, field, ((block.lists || {})[field] || []).filter((v, i) => i !== at))
    }
    // A route not converted yet becomes its rule first (the same write, its lists as they are).
    function converted(block) {
        if (!block.route)
            return true
        card.writeMail(block, block.lists || {}, "")
        return card.refused === ""
    }
    function switchTo(block, on) {
        if (card.converted(block))
            card.sioul.setRuleOn(block.id, on)
        card.reload()
    }
    function remove(block) {
        if (card.converted(block))
            card.sioul.removeRule(block.id)
        card.reload()
    }
    // The rules' editor, what it does fixed (RuleEditor.qml's `editScoped`).
    function moreConditions(block) {
        if (card.window && block.rule)
            card.window.editRuleScoped(block.rule, card.forBudget ? { action: { type: "movement", action: "plan" } } : { action: { type: "message", action: "tie-to-project" } })
    }
    function makeTask(block) {
        if (!card.window || !block.rule)
            return
        const draft = { id: "", on: true, when: JSON.parse(JSON.stringify(block.rule.when)), then: { type: "task", action: "make", with: { project: card.project, title: { from: "subject" } } } }
        card.window.editRuleScoped(draft, { action: { type: "task", action: "make" } })
    }
    function editInRules(id) {
        card.sioul.reminderOpened("settings:rules.rule:" + id, "", "")
    }

    spacing: card.theme.labelGap
    onProjectChanged: {
        card.adding = false
        card.refused = ""
        card.reload()
    }
    onBudgetChanged: {
        card.adding = false
        card.refused = ""
        card.newWay = "debit"
        card.reload()
    }
    Component.onCompleted: card.reload()

    Connections {
        target: card.sioul

        // A rule changed here, on the Rules page or on another device.
        function onRulesChanged() {
            card.reload()
        }
    }

    KeptRows {
        id: blockRows

        whose: card.project + " " + card.budget
        // By its rule, never by its place: a rule removed elsewhere would give each block its neighbour's.
        keyOf: block => card.nameOf(block)
        list: card.blocks
        onTypedGone: words => card.keepWord(words)

        delegate: ColumnLayout {
            id: blockItem

            required property int rowKey
            readonly property var modelData: blockRows.entry(blockItem.rowKey)
            required property int index
            // One of the last three lists filled: shown unfolded.
            readonly property bool moreFilled: card.lists.slice(2).some(l => ((blockItem.modelData.lists || {})[l.field] || []).length > 0)
            property bool moreOpen: false

            objectName: "projectMailBlock:" + blockItem.index
            Layout.fillWidth: true
            spacing: card.theme.labelGap

            // "or" between two blocks: any of them brings mail here.
            Label {
                visible: blockItem.index > 0
                Layout.alignment: Qt.AlignHCenter
                text: card.sioul.text("project-mail-or")
                textFormat: Text.PlainText
                color: card.theme.muted
            }
            // A budget's block: its way, money out or money in, as its rule says it, switched here.
            PlainComboBox {
                objectName: "projectMailWay"
                visible: card.forBudget
                enabled: !card.shown.readOnly
                Layout.preferredWidth: card.narrow ? -1 : 220
                Layout.fillWidth: card.narrow
                model: card.ways.map(w => card.sioul.text(w === "credit" ? "budget-mail-in" : "budget-mail-out"))
                currentIndex: Math.max(0, card.ways.indexOf(card.wayOf(blockItem.modelData)))
                Accessible.name: card.sioul.text("budget-mail-way")
                onActivated: index => card.setWay(blockItem.modelData, card.ways[index])
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: inside.implicitHeight + 2 * card.theme.labelGap
                radius: card.theme.radius
                color: "transparent"
                border.width: 1
                border.color: card.theme.line

                ColumnLayout {
                    id: inside

                    x: card.theme.labelGap
                    y: card.theme.labelGap
                    width: parent.width - 2 * card.theme.labelGap
                    spacing: card.theme.labelGap

                    Repeater {
                        model: card.lists

                        delegate: GridLayout {
                            id: list

                            required property var modelData
                            required property int index
                            readonly property var values: (blockItem.modelData.lists || {})[list.modelData.field] || []

                            objectName: "projectMailList:" + list.modelData.field
                            visible: list.index < 2 || blockItem.moreFilled || blockItem.moreOpen
                            Layout.fillWidth: true
                            columns: card.narrow ? 1 : 3
                            columnSpacing: card.theme.labelGap
                            rowSpacing: 2

                            Label {
                                Layout.preferredWidth: card.narrow ? -1 : 150
                                Layout.alignment: Qt.AlignTop
                                topPadding: 6
                                text: card.sioul.text(list.modelData.text)
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: card.theme.muted
                            }
                            Flow {
                                Layout.fillWidth: true
                                spacing: 4

                                Repeater {
                                    model: list.values

                                    delegate: Rectangle {
                                        id: chip

                                        required property string modelData
                                        required property int index

                                        objectName: "projectMailChip"
                                        width: chipRow.implicitWidth + 8
                                        height: chipRow.implicitHeight + 4
                                        radius: height / 2
                                        color: card.theme.button
                                        Accessible.role: Accessible.StaticText
                                        Accessible.name: chip.modelData

                                        RowLayout {
                                            id: chipRow

                                            anchors.centerIn: parent
                                            spacing: 2

                                            Label {
                                                leftPadding: 6
                                                text: chip.modelData
                                                textFormat: Text.PlainText
                                                color: card.theme.text
                                            }
                                            RemoveButton {
                                                objectName: "projectMailChipRemove"
                                                enabled: !card.shown.readOnly
                                                implicitWidth: 28
                                                implicitHeight: 28
                                                what: card.sioul.textWith("project-mail-take-off", "value", chip.modelData)
                                                onClicked: card.takeOff(blockItem.modelData, list.modelData.field, chip.index)
                                            }
                                        }
                                    }
                                }
                                FormField {
                                    id: more

                                    objectName: "projectMailField"
                                    enabled: !card.shown.readOnly
                                    width: Math.max(120, Math.min(220, implicitWidth))
                                    placeholderText: "+"
                                    Accessible.name: card.sioul.text(list.modelData.text)
                                    onAccepted: {
                                        const typed = text
                                        text = ""
                                        if (!card.add(blockItem.modelData, list.modelData.field, typed))
                                            text = typed
                                    }
                                    Connections {
                                        target: card

                                        function onHanded(field, words) {
                                            if (blockItem.modelData.id !== "" || field !== list.modelData.field)
                                                return
                                            blockItem.moreOpen = blockItem.moreOpen || list.index >= 2
                                            more.text = more.text === "" ? words : more.text + ", " + words
                                            more.forceActiveFocus()
                                        }
                                    }
                                    onTextEdited: {
                                        card.typedField = list.modelData.field
                                        if (text.indexOf(",") >= 0) {
                                            const typed = text
                                            text = ""
                                            if (!card.add(blockItem.modelData, list.modelData.field, typed))
                                                text = typed
                                        }
                                    }
                                    Keys.onPressed: event => {
                                        if (event.key === Qt.Key_Backspace && text === "" && list.values.length > 0) {
                                            card.takeOff(blockItem.modelData, list.modelData.field, list.values.length - 1)
                                            event.accepted = true
                                        }
                                    }
                                }
                            }
                            // The block's switch and menu, on its first line.
                            RowLayout {
                                visible: list.index === 0 && blockItem.modelData.id !== ""
                                Layout.alignment: Qt.AlignTop | (card.narrow ? Qt.AlignLeft : Qt.AlignRight)
                                spacing: 2

                                Switch {
                                    objectName: "projectMailSwitch"
                                    enabled: !card.shown.readOnly
                                    checked: blockItem.modelData.on
                                    Accessible.name: blockItem.modelData.sentence
                                    onToggled: card.switchTo(blockItem.modelData, checked)
                                }
                                ToolButton {
                                    id: menuButton

                                    objectName: "projectMailMenu"
                                    enabled: !card.shown.readOnly
                                    text: "⋮"
                                    Accessible.name: card.sioul.text("ui-more")
                                    onClicked: blockMenu.popup(menuButton, 0, menuButton.height)
                                }
                            }
                        }
                    }
                    // The other three, folded while empty.
                    BareButton {
                        objectName: "projectMailMore"
                        Layout.fillWidth: true
                        Layout.maximumWidth: implicitWidth
                        visible: !blockItem.moreFilled && !blockItem.moreOpen
                        flat: true
                        text: "▸  " + card.sioul.text("project-mail-more")
                        onClicked: blockItem.moreOpen = true
                    }
                }
            }

            SioulMenu {
                id: blockMenu

                objectName: "projectMailBlockMenu"

                MenuItem {
                    objectName: "projectMailMakeTask"
                    visible: !card.forBudget
                    height: visible ? implicitHeight : 0
                    text: card.sioul.text("project-mail-make-task")
                    enabled: card.window !== null
                    onTriggered: card.makeTask(blockItem.modelData)
                }
                MenuItem {
                    objectName: "projectMailMoreConditions"
                    text: card.sioul.text("project-mail-more-conditions")
                    enabled: card.window !== null
                    onTriggered: card.moreConditions(blockItem.modelData)
                }
                MenuItem {
                    objectName: "projectMailRemove"
                    text: card.sioul.text("ui-remove")
                    onTriggered: card.remove(blockItem.modelData)
                }
            }
        }
    }

    // What the last write refused.
    Label {
        objectName: "projectMailRefused"
        visible: card.refused !== ""
        Layout.fillWidth: true
        text: card.refused
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: card.theme.warm
    }

    // An action: a rounded button, never a link (the owner's rule of 22 December 2026).
    Button {
        objectName: "projectMailAdd"
        visible: !card.adding && !card.shown.readOnly
        Layout.maximumWidth: parent ? parent.width : implicitWidth
        flat: true
        text: card.sioul.text("project-mail-add")
        icon.name: "list-add"
        icon.color: card.theme.text
        onClicked: card.adding = true
    }

    // The rules of this project the card cannot say: their sentences, each edited on the Rules page.
    Label {
        visible: (card.shown.others || []).length > 0
        Layout.fillWidth: true
        Layout.topMargin: card.theme.labelGap
        text: card.sioul.text("project-mail-others")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: card.theme.muted
    }
    Repeater {
        model: card.shown.others || []

        delegate: RowLayout {
            id: other

            required property var modelData

            objectName: "projectMailOther:" + other.modelData.id
            Layout.fillWidth: true
            spacing: card.theme.labelGap

            Label {
                Layout.fillWidth: true
                text: other.modelData.sentence
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: other.modelData.on ? card.theme.text : card.theme.muted
            }
            Link {
                objectName: "projectMailEditInRules"
                theme: card.theme
                text: card.sioul.text("project-mail-edit-in-rules")
                onActivated: card.editInRules(other.modelData.id)
            }
        }
    }

    // A budget's mail rules kept in the budgets' file since their move into rules was undone:
    // said once, and made rules again in one press, with Undo in the status line.
    Label {
        objectName: "budgetMailStays"
        visible: card.forBudget && (card.shown.stays || 0) > 0
        Layout.fillWidth: true
        text: card.sioul.text("budget-mail-stays")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: card.theme.muted
    }
    Link {
        objectName: "budgetMailMakeRules"
        visible: card.forBudget && (card.shown.stays || 0) > 0 && !card.shown.readOnly
        theme: card.theme
        text: card.sioul.text("budget-mail-make-rules")
        onActivated: {
            card.refused = card.sioul.foldBudgetMail(card.budget) || ""
            card.reload()
        }
    }

    // The foot: what the dropped module row said, once; then the whole view one press away.
    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: card.theme.labelGap
        spacing: card.theme.labelGap

        // That the answers follow the mail filed here: the link's tooltip, never a help sentence of
        // its own (no help text on cards; the real profile's review of 24 December 2026).
        // An action: a rounded button, never a link (the owner's rule of 22 December 2026).
        Button {
            objectName: "projectMailAsRules"
            flat: true
            text: card.sioul.text("project-mail-as-rules")
            Accessible.description: card.forBudget ? "" : card.sioul.text("project-mail-replies")
            ToolTip.visible: !card.forBudget && hovered
            ToolTip.text: card.forBudget ? "" : card.theme.plain(card.sioul.text("project-mail-replies"))
            ToolTip.delay: 400
            onClicked: card.sioul.reminderOpened(card.forBudget ? "settings:rules.section:message" : "settings:rules.project:" + card.project, "", "")
        }
    }
}
