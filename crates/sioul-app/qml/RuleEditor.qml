// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A rule, new or changed (docs/rules.md, "The view"): one card with two
// headed parts, When and Then, built entirely from what the core declares
// (`sioul_core::wiring::declare::catalogue`, asked once as
// `rulesCatalogue`): never a control written by hand for a pair of types.
// When: a type and what happens to it, then conditions, each a field, a test
// and a value whose control follows the value's kind (words, addresses,
// domains, a choice, a project, a topic, days, a time, a date, a size…).
// A new rule starts generic (docs/rules.md, "Making a rule"): its first step
// asks only what happens, the objects listed under the groups they declare
// (what others send you, what you keep, money, the moments; a type not built
// yet greyed with "later"), then what can happen to the one chosen; nothing
// about mail shows until mail is chosen. The presets wait in one closed fold
// at its foot, grouped by the type of what happens as the Rules page's
// sections are, narrowed to one type once it is chosen, and gone when that
// type has none (RulePresets.qml: a sortable table on a computer, a drop-down
// on a phone), each filling the whole card. Once a message is the thing chosen,
// a folded line offers to start from a message of the last 30 days instead
// (the same draft as its menu's "Make a rule from this…"). Once what happens is chosen, the card is the rule's:
// one condition offered at once on that object's first field, then what it
// does. A rule opened from a row, a message or a preset skips that step.
// Then: one action of one type, its parameters each fixed or taken from what
// triggered the rule ("its subject", "its project"). What the core declares
// as not yet available is shown greyed with "later", and never chosen. Above
// the parts, the rule in words, made by the one function that words every
// rule (`ruleSentence`: the list and the status line say the same); under
// them, what the rule would have done in the last 30 days (`rulePreview`,
// off the window's thread), with "Also for these messages" unticked. Save
// writes it through the core's store; the dialog stays open, saying why,
// when the store refuses it. Made the first time it opens (RulesTab.qml,
// and main.qml for "Make a rule from this…").
// A face opens it with a scope (`editScoped`): a fixed type of what happens
// (a project's mail) or a fixed action (a notice), each hidden once fixed and
// always in the rule saved; the sentence above says the whole rule as ever.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    objectName: "ruleEditor"

    required property var sioul
    required property var theme

    // What the core declares ({format, types}), and what the values choose among
    // ({project, topic, account, list, model, level, contact}: [{id, name}]).
    property var catalogue: ({ types: [] })
    property var choices: ({})
    // The rule as it is being changed (the core's JSON); null when closed.
    property var draft: null
    // The rule in words, and what keeps it from being saved ("" none).
    property string sentence: ""
    property string problem: ""
    // What the store said when saving failed.
    property string refused: ""
    // The token of the model of task being saved (`saveRuleModel`), "" when none waits.
    property string modelAsked: ""
    // The preview: {count, text, lines: [{subject, from, day, does}]}; looking meanwhile.
    property var preview: null
    property bool looking: false
    // The rule as the preview was asked for it: an answer for an older draft is left aside.
    property string previewAsked: ""
    // "Also for these messages" ticked.
    property bool alsoPast: false
    // A phone's width: each label above its control.
    readonly property bool narrow: form.width < 520
    // A preset's rule (`preset:<id>`): its "when" and its action are Sioul's, its parameters yours.
    readonly property bool presetMode: form.draft !== null && String(form.draft.id || "").startsWith("preset:")
    // Shown only (a preset Sioul runs its own way today, a newer Sioul's rule): nothing changes here.
    property bool viewOnly: false
    // The table's row it was opened from (RulesTab.qml): what it did lately, and Remove; null for a new rule.
    property var row: null
    // A new rule's first step ("start": what happens, until an event is chosen), then the rule's ("rule").
    readonly property string step: form.draft !== null && form.draft.when.event === "" && !form.viewOnly ? "start" : "rule"
    // The object chosen in the first step, whose events are shown ("" none yet).
    property string pickedType: ""
    // A face's scope (`editScoped`): the type of what happens ("" any), and the action ({type,
    // action}, null any), fixed and hidden; reset by every opening without one.
    property string fixedType: ""
    property var fixedAction: null
    // What a new rule can start from, found off the window's thread: {messages: [{key, subject, from, day}], presets}.
    property var offered: ({ messages: [], presets: [] })
    // The presets the fold offers: all of them, or those of the type chosen.
    readonly property var presetsHere: form.fixedAction !== null ? [] : (form.offered.presets || []).filter(p => form.pickedType === "" || p.type === form.pickedType)
    property bool startsLooking: false
    // A few words to find a message by, and the messages they find (a dozen at most).
    property string find: ""
    readonly property var found: {
        const words = form.find.trim().toLowerCase()
        const all = form.offered.messages || []
        return (words === "" ? all : all.filter(m => (m.subject + " " + m.from).toLowerCase().includes(words))).slice(0, 12)
    }
    // The objects something can happen to, under their groups, in the declarations' order:
    // [{id, name, types: [{id, name, available}]}]; a group with no object left out.
    readonly property var groups: (form.catalogue.groups || []).map(g => ({ id: g.id, name: g.name, types: (form.catalogue.types || []).filter(t => t.group === g.id && (t.events || []).length > 0).map(t => ({ id: t.id, name: t.name, available: t.available !== false && t.events.some(e => e.available) })) })).filter(g => g.types.length > 0)

    // The card's switch: a rule of yours or a preset's row turned on or off at once, as its row's
    // switch does (said, with Undo); a new rule, on or off once saved.
    function setOn(on) {
        if (form.row !== null && form.row.kind === "preset")
            form.sioul.setPresetOn(form.row.preset, on)
        else if (form.row !== null && form.draft.id !== "")
            form.sioul.setRuleOn(form.draft.id, on)
        form.draft.on = on
        if (form.row !== null)
            form.row = Object.assign({}, form.row, { on: on })
        form.draft = form.copy(form.draft)
    }

    // Saved: the rule's id, its section on the Rules page and the status line's words (`saveRule`);
    // the list reads its rules again and lands on it (the store's change says it too).
    signal saved(string id, string section, string said)
    // Remove pressed at the foot: the table removes it (Undo in the status line), or asks first.
    signal removeAsked(var row)
    // Duplicate pressed: the table opens the copy, new, in this editor.
    signal duplicateAsked(var rule)

    // "Put back as the preset has it": a preset's own details as shipped, or a rule made from
    // a preset given the preset's "when" and "then" again (its id, its switch kept); saved with Undo.
    function putBack() {
        const preset = form.row ? form.row.presetRule : null
        if (!preset)
            return
        let back = form.copy(preset)
        if (form.row.kind !== "preset") {
            back = form.copy(form.row.rule)
            back.when = form.copy(preset.when)
            back.then = form.copy(preset.then)
        }
        const answer = JSON.parse(form.sioul.saveRule(JSON.stringify(back), false) || "{}")
        if (answer.error) {
            form.refused = answer.error
            return
        }
        form.close()
        form.saved(answer.id || "", answer.section || "", answer.said || "")
    }

    // A copy of the rule as it stands in the card, new, to change before saving.
    function duplicate() {
        const copy = form.copy(form.draft)
        copy.id = ""
        copy.on = true
        delete copy.since
        delete copy.origin
        form.close()
        form.duplicateAsked(copy)
    }

    // A rule to change (its JSON as the list gives it), or a draft to fill (a
    // message's example, `rulesFromMessage`); none for a new one.
    function edit(rule, viewOnly, row) {
        // Opened on another rule: what was typed is the rule's that was shown.
        if (form.visible)
            typing.end()
        form.fixedType = ""
        form.fixedAction = null
        form.viewOnly = viewOnly === true
        form.row = row || null
        form.catalogue = JSON.parse(form.sioul.rulesCatalogue() || "null") || { types: [] }
        form.choices = JSON.parse(form.sioul.rulesChoices() || "null") || {}
        form.draft = rule ? form.copy(rule) : form.blank()
        form.pickedType = ""
        form.find = ""
        // The presets' fold, closed each time the card opens.
        presetsFold.open = false
        // A new rule from nothing: what it may start from, looked for off the window's thread.
        if (!rule) {
            form.offered = { messages: [], presets: [] }
            form.startsLooking = true
            form.sioul.rulesStartsAsk()
        }
        if (!form.draft.when)
            form.draft.when = form.blank().when
        if (!form.draft.when.if)
            form.draft.when.if = []
        if (!form.draft.then)
            form.draft.then = { type: "", action: "", with: {} }
        if (!form.draft.then.with)
            form.draft.then.with = {}
        form.refused = ""
        // A model's save still waiting belongs to the card before: its answer is left aside.
        form.modelAsked = ""
        form.alsoPast = false
        form.changed()
        form.open()
    }

    // A rule within a face's scope ({type, action: {type, action}}): the type of what happens or the
    // action fixed, hidden from the card, and kept in the rule whatever else changes.
    function editScoped(rule, scope, row) {
        form.edit(rule, false, row)
        form.fixedType = scope && scope.type ? scope.type : ""
        form.fixedAction = scope && scope.action ? { type: scope.action.type, action: scope.action.action } : null
        if (form.fixedType !== "" && form.draft.when.type === "")
            form.pickedType = form.fixedType
        form.applyScope()
        form.changed()
    }
    // The fixed parts put back in the draft: an action kept with its parameters while it is the one fixed.
    function applyScope() {
        if (!form.draft)
            return
        if (form.fixedAction !== null && (form.draft.then.type !== form.fixedAction.type || form.draft.then.action !== form.fixedAction.action))
            form.draft.then = { type: form.fixedAction.type, action: form.fixedAction.action, with: {} }
    }

    // A new rule: nothing chosen yet, not even what it watches (its first step asks).
    function blank() {
        return { id: "", on: true, when: { type: "", event: "", match: "all", if: [] }, then: { type: "", action: "", with: {} } }
    }

    // The first step: an object chosen, its events shown; one not built yet is never chosen.
    function pickType(id) {
        const type = form.typeOf(id)
        if (type && type.available !== false && (type.events || []).some(e => e.available))
            form.pickedType = id
    }
    // What happens chosen: the rule's own step, one condition offered at once on its object's first field.
    function chooseWhen(type, event) {
        const decl = form.typeOf(type)
        const happens = decl ? (decl.events || []).find(e => e.id === event) : null
        if (!happens || !happens.available)
            return
        form.draft.when = { type: type, event: event, match: "all", if: [] }
        form.dropUnfollowing()
        const field = (decl.fields || []).find(f => f.available)
        if (field)
            form.draft.when.if.push({ field: field.id, test: field.tests[0].id, value: [] })
        form.changed()
    }
    // A preset picked in the first step: the card filled from it (`ruleFromPreset`), every field
    // left to change before saving; saved, a rule of yours that remembers its preset.
    function fromPreset(id) {
        const draft = JSON.parse(form.sioul.ruleFromPreset(id) || "null")
        if (draft === null || draft.error) {
            form.refused = draft ? draft.error : ""
            return
        }
        form.draft = draft
        form.changed()
    }
    // A message chosen in the first step: its draft (`ruleFromMessage`) in this card.
    function fromMessage(key) {
        const draft = JSON.parse(form.sioul.ruleFromMessage(key) || "null")
        if (draft === null || draft.error) {
            form.refused = draft ? draft.error : ""
            return
        }
        form.draft = draft
        form.applyScope()
        form.changed()
    }

    function copy(value) {
        return JSON.parse(JSON.stringify(value))
    }

    // An item by its objectName under `item` (the keyboard's way back to an object).
    function findIn(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (const kid of item.children || []) {
            const found = form.findIn(kid, name)
            if (found)
                return found
        }
        return null
    }

    // ------------------------------------------------------------ the declarations

    function typeOf(id) {
        return form.catalogue.types.find(t => t.id === id) || null
    }
    function whenType() {
        return form.draft ? form.typeOf(form.draft.when.type) : null
    }
    function fieldOf(id) {
        const type = form.whenType()
        return type ? ((type.fields || []).find(f => f.id === id) || null) : null
    }
    function testOf(field, id) {
        return field ? ((field.tests || []).find(t => t.id === id) || null) : null
    }
    // What a condition's value is: its test's own kind ("has the words" reads words), else its field's.
    function valueKind(field, test) {
        return test && test.value ? test.value : field ? field.value : "none"
    }
    // Every action of every type, as one list: {type, action, name, available, phase, after}. One
    // done in its own place (declining a call: the phone's screening) is never offered.
    readonly property var actions: {
        const out = []
        for (const type of form.catalogue.types || []) {
            for (const action of type.actions || []) {
                if (action.elsewhere !== true)
                    out.push({ type: type.id, action: action.id, name: action.name, group: action.group || "", available: action.available === true && type.available !== false, phase: action.phase || type.phase || 0, after: action.after || [] })
            }
        }
        return out
    }
    // Whether an action can follow the rule's "when" (`declare::follows`): any when it says none;
    // else its type ("message"), or its type and event ("call/is-missed").
    function follows(action) {
        if (!form.draft || (action.after || []).length === 0)
            return true
        const when = form.draft.when
        return action.after.some(a => a === when.type || a === when.type + "/" + when.event)
    }
    // The actions that can follow the rule's "when", in the declarations' groups: to this thing,
    // make from it, tie it, tell me (`declare::ACTION_GROUPS`), each named once above its first.
    readonly property var actionGroups: form.catalogue.action_groups || []
    readonly property var actionsHere: {
        const here = form.actions.filter(a => form.follows(a))
        const order = g => { const at = form.actionGroups.findIndex(x => x.id === g); return at < 0 ? form.actionGroups.length : at }
        // In each group the watched thing's own first, then what can be done now, then what comes later.
        const when = form.draft ? form.draft.when.type : ""
        const own = a => a.type === when ? 0 : 1
        const later = a => a.available ? 0 : 1
        return here.map((a, i) => ({ a: a, i: i })).sort((x, y) => order(x.a.group) - order(y.a.group) || own(x.a) - own(y.a) || later(x.a) - later(y.a) || x.i - y.i).map(x => x.a)
    }
    // An action on another thing than the one watched (a task's, after a note) acts on those tied to
    // it: said so ("A task tied to it: mark it done"), so that two "give it a tag" read apart.
    function actionName(a) {
        const when = form.draft ? form.draft.when.type : ""
        const type = form.typeOf(a.type)
        return a.group === "self" && when !== "" && a.type !== when && type ? form.sioul.textArgs("rules-action-tied", JSON.stringify({ type: type.name, action: a.name })) : a.name
    }
    function groupName(id) {
        const group = form.actionGroups.find(g => g.id === id)
        return group ? group.name : ""
    }
    function actionOf() {
        if (!form.draft)
            return null
        const type = form.typeOf(form.draft.then.type)
        return type ? ((type.actions || []).find(a => a.id === form.draft.then.action) || null) : null
    }

    // ------------------------------------------------------------ changes

    // Something changed: the rule said again, its preview looked for again a moment later.
    function changed() {
        const said = JSON.parse(form.sioul.ruleSentence(JSON.stringify(form.draft)) || "{}")
        form.sentence = said.sentence || ""
        form.problem = said.problem || ""
        form.refused = ""
        form.preview = null
        form.alsoPast = false
        if (form.problem === "")
            previewTimer.restart()
        else
            previewTimer.stop()
        // The parts drawn again from the draft.
        form.draft = form.copy(form.draft)
    }

    function setType(id) {
        const type = form.typeOf(id)
        if (!type || !type.available || form.draft.when.type === id)
            return
        const event = (type.events || []).find(e => e.available)
        form.draft.when = { type: id, event: event ? event.id : "", match: form.draft.when.match, if: [] }
        form.dropUnfollowing()
        form.changed()
    }
    function setEvent(id) {
        form.draft.when.event = id
        form.dropUnfollowing()
        form.changed()
    }
    // An action that cannot follow the new "when" is let go: the person chooses again.
    function dropUnfollowing() {
        // A face's action stays: it is what the face is about.
        if (form.fixedAction !== null)
            return
        const then = form.draft.then
        const chosen = form.actions.find(a => a.type === then.type && a.action === then.action)
        if (chosen && !form.follows(chosen))
            form.draft.then = { type: "", action: "", with: {} }
    }
    function setMatch(any) {
        form.draft.when.match = any ? "any" : "all"
        form.changed()
    }
    function addCondition() {
        const type = form.whenType()
        const field = type ? (type.fields || []).find(f => f.available) : null
        if (!field)
            return
        form.draft.when.if.push({ field: field.id, test: field.tests[0].id, value: [] })
        form.changed()
    }
    function removeCondition(index) {
        form.draft.when.if.splice(index, 1)
        form.changed()
    }
    function setField(index, id) {
        const field = form.fieldOf(id)
        if (!field || !field.available)
            return
        form.draft.when.if[index] = { field: id, test: field.tests[0].id, value: [] }
        form.changed()
    }
    function setTest(index, id) {
        const one = form.draft.when.if[index]
        const field = form.fieldOf(one.field)
        const before = form.valueKind(field, form.testOf(field, one.test))
        one.test = id
        // A value of another kind is no value for this test.
        if (form.valueKind(field, form.testOf(field, id)) !== before)
            one.value = []
        if (id !== "between")
            delete one.until
        form.changed()
    }
    function setValue(index, value, until) {
        const one = form.draft.when.if[index]
        one.value = value
        if (until !== undefined && until !== "")
            one.until = until
        else
            delete one.until
        form.changed()
    }
    function setAction(type, action) {
        if (form.draft.then.type === type && form.draft.then.action === action)
            return
        form.draft.then = { type: type, action: action, with: {} }
        form.changed()
    }
    // A parameter fixed (a value) or taken from what triggered the rule ({from: field}); undefined: unset.
    function setParam(id, value) {
        if (value === undefined || value === null || value === "" || (typeof value === "number" && !isFinite(value)) || (Array.isArray(value) && value.length === 0))
            delete form.draft.then.with[id]
        else
            form.draft.then.with[id] = value
        form.changed()
    }

    // What the rule would have done in the last 30 days, off the window's thread.
    function lookBack() {
        if (!form.draft || form.problem !== "")
            return
        form.looking = true
        form.previewAsked = JSON.stringify(form.draft)
        form.sioul.rulePreview(form.previewAsked)
    }

    function save() {
        form.applyScope()
        if (form.fixedType !== "" && form.draft.when.type !== form.fixedType)
            return
        const answer = JSON.parse(form.sioul.saveRule(JSON.stringify(form.draft), form.alsoPast) || "{}")
        if (answer.error) {
            form.refused = answer.error
            return
        }
        form.close()
        form.saved(answer.id || "", answer.section || "", answer.said || "")
    }

    // The field being typed in kept in view: a phone's keyboard takes half the screen,
    // and the form scrolls under it. Asked as the focus moves and as the window shrinks.
    function revealFocus() {
        const item = column.shownIn ? column.shownIn.activeFocusItem : null
        const flick = scroll.contentItem as Flickable
        if (!form.visible || item === null || flick === null)
            return
        let up = item
        while (up !== null && up !== column)
            up = up.parent
        if (up === null)
            return
        const top = item.mapToItem(column, 0, 0).y
        const bottom = top + item.height
        if (top < flick.contentY)
            flick.contentY = Math.max(0, top - form.theme.labelGap)
        else if (bottom > flick.contentY + flick.height)
            flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, bottom - flick.height + form.theme.labelGap))
    }

    TypingEnds {
        id: typing

        of: column
        home: scroll
    }

    onHeightChanged: Qt.callLater(form.revealFocus)

    Connections {
        target: column.shownIn

        function onActiveFocusItemChanged() {
            Qt.callLater(form.revealFocus)
        }
    }

    onClosed: {
        previewTimer.stop()
        form.looking = false
    }

    Timer {
        id: previewTimer

        interval: 500
        onTriggered: form.lookBack()
    }

    Connections {
        target: form.sioul

        // What a new rule may start from: the messages a rule can see, the presets.
        function onRulesStartsFound(found) {
            form.offered = JSON.parse(found || "null") || { messages: [], presets: [] }
            form.startsLooking = false
        }
        // A model of task saved by the settings' writer (`saveRuleModel`): the answer to the last
        // press alone. Refused, said under the card; else the choices as read again there, and the
        // model chosen in the rule.
        function onRuleModelSaved(token, answer) {
            if (token !== form.modelAsked)
                return
            form.modelAsked = ""
            const saved = JSON.parse(answer || "null") || {}
            if (saved.error) {
                form.refused = saved.error
                return
            }
            if (saved.choices)
                form.choices = saved.choices
            if (form.draft !== null && saved.id)
                form.setParam("model", saved.id)
        }
        // The preview found: shown if it is the one asked last (`asked`, the rule as it was sent).
        function onRulesPreviewed(found) {
            if (!form.visible)
                return
            const shown = JSON.parse(found || "null")
            if (shown === null || shown.asked !== form.previewAsked)
                return
            form.looking = false
            form.preview = shown
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(640, (parent ? form.roomWidth : 640) - 2 * form.theme.gap)
    title: form.viewOnly ? form.sioul.text("rules-editor-view") : form.presetMode ? form.sioul.text("rules-editor-preset") : form.draft && form.draft.id ? form.sioul.text("rules-editor-edit") : form.sioul.text("rules-editor-new")

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    // A long rule in a small window: the form scrolls, its foot stays.
    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(column.implicitHeight, (form.parent ? form.roomHeight : 700) - 170)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            // The window the form is shown in: where the keyboard's focus is known.
            readonly property var shownIn: Window.window

            width: scroll.availableWidth
            spacing: form.theme.sectionGap

            // ---------------------------------------------------- What happens? (a new rule's first step)
            Section {
                objectName: "ruleWhat"
                visible: form.step === "start"
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("rules-what-happens")
                body.spacing: form.theme.labelGap

                GridLayout {
                    Layout.fillWidth: true
                    columns: form.narrow ? 1 : 2
                    columnSpacing: form.theme.gap
                    rowSpacing: form.theme.labelGap

                    // The objects, under their groups. On a phone, until one is chosen.
                    ColumnLayout {
                        objectName: "ruleObjects"
                        // A face's type: what can happen to it alone.
                        visible: form.fixedType === "" && (!form.narrow || form.pickedType === "")
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: form.narrow
                        Layout.preferredWidth: form.narrow ? -1 : 220
                        spacing: 0

                        Repeater {
                            model: form.groups

                            delegate: ColumnLayout {
                                id: group

                                required property var modelData
                                required property int index

                                Layout.fillWidth: true
                                spacing: 0

                                Label {
                                    Layout.fillWidth: true
                                    Layout.topMargin: group.index === 0 ? 0 : form.theme.labelGap
                                    text: group.modelData.name
                                    textFormat: Text.PlainText
                                    font.pixelSize: 12
                                    font.weight: Font.DemiBold
                                    font.capitalization: Font.AllUppercase
                                    color: form.theme.muted
                                    Accessible.role: Accessible.Heading
                                }
                                Repeater {
                                    model: group.modelData.types

                                    delegate: ItemDelegate {
                                        id: object

                                        required property var modelData

                                        objectName: "ruleObject:" + object.modelData.id
                                        Layout.fillWidth: true
                                        enabled: object.modelData.available
                                        highlighted: form.pickedType === object.modelData.id
                                        Accessible.name: object.enabled ? object.modelData.name : form.sioul.textWith("rules-later", "name", object.modelData.name)
                                        onClicked: form.pickType(object.modelData.id)
                                        Keys.onReturnPressed: form.pickType(object.modelData.id)
                                        Keys.onEnterPressed: form.pickType(object.modelData.id)
                                        // Up and Down from one object to the next; Right to its events.
                                        Keys.onDownPressed: object.nextItemInFocusChain(true).forceActiveFocus()
                                        Keys.onUpPressed: object.nextItemInFocusChain(false).forceActiveFocus()
                                        Keys.onRightPressed: {
                                            form.pickType(object.modelData.id)
                                            Qt.callLater(() => {
                                                const first = eventsRepeater.itemAt(0)
                                                if (first)
                                                    first.forceActiveFocus()
                                            })
                                        }

                                        contentItem: Label {
                                            text: object.Accessible.name + (object.highlighted && !form.narrow ? "  ›" : "")
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            font.weight: object.highlighted ? Font.DemiBold : Font.Normal
                                            color: object.enabled ? form.theme.text : form.theme.muted
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // What can happen to the object chosen.
                    ColumnLayout {
                        objectName: "ruleEvents"
                        visible: form.pickedType !== ""
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: true
                        spacing: 0

                        // On a phone: back to the objects.
                        BackButton {
                            objectName: "ruleObjectsBack"
                            sioul: form.sioul
                            theme: form.theme
                            visible: form.narrow && form.fixedType === ""
                            words: form.sioul.text("rules-other-objects")
                            onClicked: form.pickedType = ""
                        }
                        Label {
                            Layout.fillWidth: true
                            text: form.typeOf(form.pickedType) ? form.typeOf(form.pickedType).name + "…" : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.weight: Font.DemiBold
                            color: form.theme.text
                        }
                        Repeater {
                            id: eventsRepeater

                            model: form.typeOf(form.pickedType) ? form.typeOf(form.pickedType).events || [] : []

                            delegate: ItemDelegate {
                                id: happens

                                required property var modelData

                                objectName: "ruleHappens:" + happens.modelData.id
                                Layout.fillWidth: true
                                enabled: happens.modelData.available
                                Accessible.name: happens.enabled ? happens.modelData.name : form.sioul.textWith("rules-later", "name", happens.modelData.name)
                                onClicked: form.chooseWhen(form.pickedType, happens.modelData.id)
                                Keys.onReturnPressed: form.chooseWhen(form.pickedType, happens.modelData.id)
                                Keys.onEnterPressed: form.chooseWhen(form.pickedType, happens.modelData.id)
                                Keys.onDownPressed: happens.nextItemInFocusChain(true).forceActiveFocus()
                                Keys.onUpPressed: happens.nextItemInFocusChain(false).forceActiveFocus()
                                Keys.onLeftPressed: {
                                    const back = form.pickedType
                                    if (form.narrow)
                                        form.pickedType = ""
                                    Qt.callLater(() => {
                                        const object = form.findIn(column, "ruleObject:" + back)
                                        if (object)
                                            object.forceActiveFocus()
                                    })
                                }

                                contentItem: Label {
                                    text: (form.narrow ? "" : "○  ") + happens.Accessible.name
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: happens.enabled ? form.theme.text : form.theme.muted
                                }
                            }
                        }
                    }
                }
            }

            // Or from a message of the last 30 days a rule can see: its draft, as its menu's "Make a rule from this…".
            // Mail's own start: offered once a message is the thing chosen, never before (the owner's word of
            // 4 December 2026: mail's special cases only once mail is chosen in the generic card).
            Fold {
                objectName: "ruleFromMessage"
                visible: form.step === "start" && form.pickedType === "message"
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("rules-start-message")
                titleSize: 13

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    TextField {
                        objectName: "ruleStartFind"
                        Layout.fillWidth: true
                        Layout.bottomMargin: form.theme.labelGap
                        placeholderText: form.sioul.text("rules-start-find")
                        Accessible.name: placeholderText
                        onTextEdited: form.find = text
                    }
                    Label {
                        visible: form.found.length === 0
                        Layout.fillWidth: true
                        text: form.sioul.text(form.startsLooking ? "rules-start-looking" : (form.offered.messages || []).length === 0 ? "rules-start-no-message" : "rules-start-none-found")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: form.theme.muted
                    }
                    Repeater {
                        model: form.found

                        delegate: ItemDelegate {
                            id: message

                            required property var modelData

                            objectName: "ruleStartMessage"
                            Layout.fillWidth: true
                            Accessible.name: message.modelData.subject + ", " + message.modelData.from
                            onClicked: form.fromMessage(message.modelData.key)
                            Keys.onReturnPressed: form.fromMessage(message.modelData.key)
                            Keys.onEnterPressed: form.fromMessage(message.modelData.key)

                            contentItem: ColumnLayout {
                                spacing: 1

                                Label {
                                    Layout.fillWidth: true
                                    text: message.modelData.subject
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: form.theme.text
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: message.modelData.from + " · " + message.modelData.day
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    font.pixelSize: 13
                                    color: form.theme.muted
                                }
                            }
                        }
                    }
                }
            }

            // ---------------------------------------------------- Start from a preset, folded at the foot
            // Closed each time the card opens; grouped by the type of what happens, as the Rules page's
            // sections; once a type is chosen, its own presets alone ("Presets under Calls · 2"), and
            // no fold when it has none.
            Fold {
                id: presetsFold

                objectName: "ruleStartPresets"
                visible: form.step === "start" && form.presetsHere.length > 0
                Layout.fillWidth: true
                theme: form.theme
                titleSize: 13
                title: form.pickedType === "" ? form.sioul.textCounted("rules-presets-fold", form.presetsHere.length) : form.sioul.textArgs("rules-presets-fold-under", JSON.stringify({ name: form.presetsHere[0] ? form.presetsHere[0].group : "", n: form.presetsHere.length }))

                RulePresets {
                    Layout.fillWidth: true
                    sioul: form.sioul
                    theme: form.theme
                    narrow: form.narrow
                    presets: form.presetsHere
                    onPicked: id => form.fromPreset(id)
                }
            }

            // The rule in words: what the list and the status line will say.
            ColumnLayout {
                visible: form.step === "rule"
                Layout.fillWidth: true
                spacing: 2

                // A row of what Sioul does by itself with nowhere else to open: its own written
                // sentence, truer than its parts, then why nothing changes here.
                Label {
                    objectName: "ruleSentence"
                    Layout.fillWidth: true
                    text: form.row !== null && (form.row.cardNote || "") !== "" ? form.row.sentence : form.sentence
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 16
                    lineHeight: 1.2
                    color: form.theme.text
                }
                // On or off: at once for a rule of the table (as its row's switch), at saving for a new one.
                Switch {
                    objectName: "ruleOn"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    visible: form.row === null || form.row.switchable === true
                    enabled: !form.viewOnly || (form.row !== null && form.row.unknown === true && form.row.kind === "own")
                    checked: form.draft !== null && (form.row !== null ? form.row.on !== false : form.draft.on !== false)
                    text: form.sioul.text(form.row === null ? "rules-card-on-new" : "rules-card-on")
                    onToggled: form.setOn(checked)
                }
                Label {
                    objectName: "ruleCardNote"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: form.row !== null ? form.row.cardNote || "" : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: form.theme.muted
                }
                // A preset: what is changed here, and what is not.
                Label {
                    objectName: "rulePresetNote"
                    visible: form.presetMode
                    Layout.fillWidth: true
                    text: form.sioul.text(form.viewOnly ? "rules-editor-view-note" : "rules-editor-preset-note")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: form.theme.muted
                }
                Label {
                    objectName: "ruleProblem"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: form.refused !== "" ? form.refused : form.problem
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: form.theme.warm
                }
            }

            // ---------------------------------------------------- When
            Section {
                objectName: "ruleWhen"
                visible: form.step === "rule"
                enabled: !form.viewOnly
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("rules-when")
                body.spacing: form.theme.rowGap

                // A type, and what happens to it.
                GridLayout {
                    Layout.fillWidth: true
                    columns: form.narrow ? 1 : 2
                    columnSpacing: form.theme.labelGap
                    rowSpacing: form.theme.labelGap

                    RuleCombo {
                        sioul: form.sioul
                        theme: form.theme
                        objectName: "ruleType"
                        visible: form.fixedType === ""
                        Layout.fillWidth: true
                        // Only what can happen: a type is chosen for its events (Sioul itself has none).
                        things: (form.catalogue.types || []).filter(t => (t.events || []).length > 0).map(t => ({ id: t.id, name: t.name, available: t.events.some(e => e.available) }))
                        chosen: form.draft ? form.draft.when.type : ""
                        Accessible.name: form.sioul.text("rules-when-type")
                        onPicked: id => form.setType(id)
                    }
                    RuleCombo {
                        sioul: form.sioul
                        theme: form.theme
                        objectName: "ruleEvent"
                        Layout.fillWidth: true
                        things: form.whenType() ? form.whenType().events || [] : []
                        chosen: form.draft ? form.draft.when.event : ""
                        Accessible.name: form.sioul.text("rules-when-event")
                        onPicked: id => form.setEvent(id)
                    }
                }

                // Every condition, or one of them, asked once there are two.
                RowLayout {
                    visible: form.draft !== null && form.draft.when.if.length > 1
                    Layout.fillWidth: true
                    spacing: form.theme.labelGap

                    PlainComboBox {
                        objectName: "ruleMatch"
                        Layout.fillWidth: true
                        model: [form.sioul.text("rules-match-all"), form.sioul.text("rules-match-any")]
                        currentIndex: form.draft && form.draft.when.match === "any" ? 1 : 0
                        Accessible.name: form.sioul.text("rules-match")
                        onActivated: index => form.setMatch(index === 1)
                    }
                }

                KeptRows {
                    id: conditionRows

                    // Rows with no name: the editor's own draft, which nothing else changes.
                    list: form.draft ? form.draft.when.if : []

                    // A condition: what it reads and how it compares, ✕; under them its value.
                    delegate: ColumnLayout {
                        id: condition

                        required property int rowKey
                        readonly property var modelData: conditionRows.entry(condition.rowKey)
                        required property int index
                        readonly property var field: form.fieldOf(condition.modelData.field)
                        readonly property var test: form.testOf(condition.field, condition.modelData.test)

                        objectName: "ruleCondition:" + condition.index
                        Layout.fillWidth: true
                        spacing: form.theme.labelGap

                        GridLayout {
                            Layout.fillWidth: true
                            columns: form.narrow ? 2 : 3
                            columnSpacing: form.theme.labelGap
                            rowSpacing: form.theme.labelGap

                            RuleCombo {
                                sioul: form.sioul
                                theme: form.theme
                                objectName: "ruleField"
                                Layout.row: 0
                                Layout.column: 0
                                Layout.fillWidth: true
                                things: form.whenType() ? form.whenType().fields || [] : []
                                chosen: condition.modelData.field
                                Accessible.name: form.sioul.text("rules-field")
                                onPicked: id => form.setField(condition.index, id)
                            }
                            RuleCombo {
                                sioul: form.sioul
                                theme: form.theme
                                objectName: "ruleTest"
                                Layout.row: form.narrow ? 1 : 0
                                Layout.column: form.narrow ? 0 : 1
                                Layout.columnSpan: form.narrow ? 2 : 1
                                Layout.fillWidth: true
                                things: condition.field ? condition.field.tests || [] : []
                                chosen: condition.modelData.test
                                Accessible.name: form.sioul.text("rules-test")
                                onPicked: id => form.setTest(condition.index, id)
                            }
                            RemoveButton {
                                objectName: "ruleConditionRemove"
                                Layout.row: 0
                                Layout.column: form.narrow ? 1 : 2
                                what: form.sioul.text("rules-condition-remove")
                                onClicked: form.removeCondition(condition.index)
                            }
                        }
                        RuleValue {
                            objectName: "ruleValue"
                            Layout.fillWidth: true
                            sioul: form.sioul
                            theme: form.theme
                            kind: form.valueKind(condition.field, condition.test)
                            between: condition.modelData.test === "between"
                            things: condition.field && condition.field.choices ? condition.field.choices : (form.choices[form.valueKind(condition.field, condition.test)] || []).filter(t => (t.only || "") === "" || t.only === condition.modelData.field)
                            value: condition.modelData.value || []
                            until: condition.modelData.until || ""
                            name: condition.field ? condition.field.name : ""
                            onEdited: (value, until) => form.setValue(condition.index, value, until)
                        }
                    }
                }

                Button {
                    objectName: "ruleAddCondition"
                    Layout.alignment: Qt.AlignLeft
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    enabled: form.whenType() !== null
                    text: "+  " + form.sioul.text("rules-add-condition")
                    onClicked: form.addCondition()
                }
            }

            // ---------------------------------------------------- Then
            Section {
                objectName: "ruleThen"
                visible: form.step === "rule"
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("rules-then")
                body.spacing: form.theme.rowGap

                RuleCombo {
                    sioul: form.sioul
                    theme: form.theme
                    objectName: "ruleAction"
                    visible: form.fixedAction === null
                    enabled: !form.viewOnly
                    Layout.fillWidth: true
                    things: form.actionsHere.map(a => ({ id: a.type + "/" + a.action, name: form.actionName(a), available: a.available, section: form.groupName(a.group) }))
                    chosen: form.draft && form.draft.then.action !== "" ? form.draft.then.type + "/" + form.draft.then.action : ""
                    placeholder: form.sioul.text("rules-choose-action")
                    Accessible.name: form.sioul.text("rules-then-action")
                    onPicked: id => form.setAction(id.split("/")[0], id.split("/").slice(1).join("/"))
                }

                KeptRows {
                    id: paramRows

                    keyOf: param => [form.draft.then.type, form.draft.then.action, param.id].join(" ")
                    list: form.viewOnly ? [] : form.actionOf() ? form.actionOf().params || [] : []

                    // A parameter: its name; fixed here or from what triggered the rule, when both
                    // are possible; then its control, or the field it is taken from.
                    delegate: ColumnLayout {
                        id: param

                        required property int rowKey
                        readonly property var modelData: paramRows.entry(param.rowKey)
                        readonly property var given: form.draft ? form.draft.then.with[param.modelData.id] : undefined
                        readonly property bool fromIt: param.given !== undefined && param.given !== null && typeof param.given === "object" && !Array.isArray(param.given) && param.given.from !== undefined
                        readonly property bool both: param.modelData.fixed !== false && param.sources.length > 0
                        // The trigger's own fields it may be taken from, by their names there ("its title" of a
                        // task, "its subject" of a message): a field the trigger's type does not have is left out.
                        readonly property var sources: (param.modelData.from || []).filter(f => form.fieldOf(f.id) !== null).map(f => ({ id: f.id, name: form.fieldOf(f.id).name, available: f.available !== false }))

                        objectName: "ruleParam:" + param.modelData.id
                        Layout.fillWidth: true
                        spacing: form.theme.labelGap

                        Label {
                            Layout.fillWidth: true
                            text: param.modelData.required ? param.modelData.name : form.sioul.textWith("rules-optional", "name", param.modelData.name)
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: form.theme.muted
                        }
                        // Left unset: what the rule then does, in words (never a 0 or an empty box that says nothing).
                        Label {
                            objectName: "ruleParamDefault"
                            readonly property string key: "rules-default-" + form.draft.then.type + "-" + form.draft.then.action + "-" + param.modelData.id
                            visible: param.given === undefined && text !== key
                            Layout.fillWidth: true
                            text: form.sioul.text(key)
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: form.theme.muted
                        }
                        // Chosen here, or from what triggered it: one choice of two.
                        Flow {
                            visible: param.both
                            Layout.fillWidth: true
                            spacing: form.theme.labelGap

                            Button {
                                objectName: "ruleParamFixed"
                                checkable: true
                                autoExclusive: true
                                // Selected only once a value is chosen here: unset, neither is.
                                checked: param.given !== undefined && !param.fromIt
                                text: form.sioul.text("rules-chosen-here")
                                onClicked: {
                                    if (param.fromIt)
                                        form.setParam(param.modelData.id, undefined)
                                }
                            }
                            Button {
                                objectName: "ruleParamFrom"
                                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                checkable: true
                                autoExclusive: true
                                checked: param.fromIt
                                text: form.sioul.text("rules-taken-from")
                                onClicked: {
                                    if (!param.fromIt && param.sources.length > 0)
                                        form.setParam(param.modelData.id, { from: param.sources[0].id })
                                }
                            }
                        }
                        RuleValue {
                            visible: param.modelData.fixed !== false && !param.fromIt
                            Layout.fillWidth: true
                            sioul: form.sioul
                            theme: form.theme
                            kind: param.modelData.value
                            single: true
                            things: param.modelData.choices ? param.modelData.choices : form.choices[param.modelData.value] || []
                            value: param.given === undefined || param.fromIt ? [] : Array.isArray(param.given) ? param.given : [param.given]
                            name: param.modelData.name
                            onEdited: (value, until) => form.setParam(param.modelData.id, value.length === 0 ? undefined : param.modelData.value === "number" ? Number(value[0]) : param.modelData.value === "flag" ? true : value[0])
                        }
                        RuleCombo {
                            sioul: form.sioul
                            theme: form.theme
                            visible: param.fromIt || (param.modelData.fixed === false && param.sources.length > 0)
                            Layout.fillWidth: true
                            things: param.sources
                            chosen: param.fromIt ? param.given.from : ""
                            Accessible.name: param.modelData.name
                            onPicked: id => form.setParam(param.modelData.id, { from: id })
                        }
                        // A model of task of your own: the model chosen, a general one or a project's,
                        // opened again with what it holds, to change it, else a new one named here when none fits; kept
                        // with your rules and chosen at once. Saved by the settings' writer, never on
                        // the window's thread (`saveRuleModel`, answered by `ruleModelSaved`): what
                        // the fold sends is set over the stored model, so a field it does not show
                        // (the model's project) stays as it was.
                        Fold {
                            id: modelFold

                            objectName: "ruleNewModel"
                            visible: param.modelData.value === "model"
                            Layout.fillWidth: true
                            theme: form.theme
                            title: form.sioul.text(modelFold.item && modelFold.item.editing !== "" ? "rules-model-this" : "rules-model-new")
                            titleSize: 13

                            GridLayout {
                                id: model

                                // The model the rule names, a general one or a project's own, as the choices
                                // hold it ({id, name, prefix, list, business_days, estimate, supplies,
                                // editable}); null for none or one a newer Sioul wrote.
                                readonly property var chosen: {
                                    const id = typeof param.given === "string" ? param.given : ""
                                    const found = (form.choices.models || []).find(m => m.id === id)
                                    return found && found.editable !== false ? found : null
                                }
                                // The model shown: its id, "" for a new one; the one it was filled from.
                                property string editing: ""
                                property string filledFor: ""
                                // Its supplies' lines as edited: [{id, quantity, by}].
                                property var lines: []
                                // Its days asked are sent: a new model's, a model's that has some, or typed.
                                property bool daysSaid: true

                                // The fields filled from a model, or emptied for a new one (null).
                                function fill(m) {
                                    model.editing = m ? m.id : ""
                                    modelName.text = m ? m.name || "" : ""
                                    modelPrefix.text = m ? m.prefix || "" : ""
                                    modelList.chosen = m ? m.list || "" : ""
                                    model.daysSaid = !m || typeof m.business_days === "number"
                                    modelDays.value = m && typeof m.business_days === "number" ? m.business_days : 3
                                    modelEstimate.value = m && m.estimate > 0 ? m.estimate : 0
                                    model.lines = m && m.supplies ? m.supplies.slice() : []
                                }

                                columns: form.narrow ? 1 : 2
                                columnSpacing: form.theme.labelGap
                                rowSpacing: form.theme.labelGap
                                Component.onCompleted: {
                                    model.filledFor = model.chosen ? model.chosen.id : ""
                                    model.fill(model.chosen)
                                }
                                // Another model chosen in the rule: shown, once.
                                onChosenChanged: {
                                    const id = model.chosen ? model.chosen.id : ""
                                    if (id === model.filledFor)
                                        return
                                    model.filledFor = id
                                    model.fill(model.chosen)
                                }

                                Label {
                                    text: form.sioul.text("rules-model-name")
                                    color: form.theme.muted
                                }
                                TextField {
                                    id: modelName

                                    objectName: "ruleModelName"
                                    Layout.fillWidth: true
                                    placeholderText: form.sioul.text("rules-model-name-hint")
                                    Accessible.name: form.sioul.text("rules-model-name")
                                }
                                Label {
                                    text: form.sioul.text("rules-model-prefix")
                                    color: form.theme.muted
                                }
                                TextField {
                                    id: modelPrefix

                                    objectName: "ruleModelPrefix"
                                    Layout.fillWidth: true
                                    placeholderText: form.sioul.text("rules-model-prefix-hint")
                                    Accessible.name: form.sioul.text("rules-model-prefix")
                                }
                                Label {
                                    text: form.sioul.text("rules-model-list")
                                    color: form.theme.muted
                                }
                                RuleCombo {
                                    id: modelList

                                    sioul: form.sioul
                                    theme: form.theme
                                    Layout.fillWidth: true
                                    things: [{ id: "", name: form.sioul.text("rules-model-list-usual"), available: true }].concat(form.choices.list || [])
                                    Accessible.name: form.sioul.text("rules-model-list")
                                    onPicked: id => modelList.chosen = id
                                }
                                Label {
                                    text: form.sioul.text("rules-model-days")
                                    color: form.theme.muted
                                }
                                SpinBox {
                                    id: modelDays

                                    objectName: "ruleModelDays"
                                    from: 0
                                    to: 60
                                    value: 3
                                    editable: true
                                    Accessible.name: form.sioul.text("rules-model-days")
                                    onValueModified: model.daysSaid = true
                                }
                                // The first estimate of each task it makes; 0 for none.
                                Label {
                                    text: form.sioul.text("rules-model-estimate")
                                    color: form.theme.muted
                                }
                                SpinBox {
                                    id: modelEstimate

                                    objectName: "ruleModelEstimate"
                                    from: 0
                                    to: 24 * 60
                                    stepSize: 5
                                    value: 0
                                    editable: true
                                    Accessible.name: form.sioul.text("rules-model-estimate")
                                }
                                // The supplies each task it makes plans to use, named and drawn as the task's form has them.
                                Label {
                                    visible: modelSupplies.visible
                                    Layout.alignment: Qt.AlignTop
                                    text: form.sioul.text("supplies-section")
                                    color: form.theme.muted
                                }
                                SupplyLines {
                                    id: modelSupplies

                                    objectName: "ruleModelSupplies"
                                    visible: (form.choices.supply || []).length > 0 || model.lines.length > 0
                                    Layout.fillWidth: true
                                    sioul: form.sioul
                                    theme: form.theme
                                    choices: form.choices.supply || []
                                    value: model.lines
                                    onEdited: value => model.lines = value
                                }
                                RowLayout {
                                    Layout.columnSpan: form.narrow ? 1 : 2
                                    spacing: form.theme.labelGap

                                    Button {
                                        objectName: "ruleModelKeep"
                                        enabled: modelName.text.trim() !== "" && form.modelAsked === ""
                                        text: form.sioul.text("rules-model-keep")
                                        onClicked: {
                                            const fields = {
                                                id: model.editing,
                                                name: modelName.text.trim(),
                                                prefix: modelPrefix.text.trim(),
                                                list: modelList.chosen,
                                                estimate: modelEstimate.value > 0 ? modelEstimate.value : null,
                                                supplies: model.lines.map(l => l.by ? { id: l.id, quantity: l.quantity, by: l.by } : { id: l.id, quantity: l.quantity })
                                            }
                                            if (model.daysSaid)
                                                fields.business_days = modelDays.value
                                            form.refused = ""
                                            form.modelAsked = String(Date.now()) + "-" + String(Math.floor(Math.random() * 1e9))
                                            form.sioul.saveRuleModel(form.modelAsked, JSON.stringify(fields))
                                        }
                                    }
                                    // A new model beside the one shown: the fields emptied, kept as a new one.
                                    Button {
                                        objectName: "ruleModelAnother"
                                        visible: model.editing !== ""
                                        text: form.sioul.text("rules-model-another")
                                        onClicked: model.fill(null)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ---------------------------------------------------- What it would have done
            Section {
                objectName: "rulePreview"
                visible: form.step === "rule" && form.problem === "" && form.draft !== null
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("rules-preview-title")
                body.spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: form.looking || form.preview === null ? form.sioul.text("rules-preview-looking") : form.preview.text
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: form.looking ? form.theme.muted : form.theme.text
                }
                Repeater {
                    model: !form.looking && form.preview ? form.preview.lines : []

                    delegate: Label {
                        required property var modelData

                        Layout.fillWidth: true
                        text: "•  " + modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        lineHeight: 1.2
                        color: form.theme.text
                    }
                }
                // Those messages too, once each: a choice made at saving, unticked.
                CheckBox {
                    objectName: "ruleAlsoPast"
                    // Only where acting on mail already here does something (never "tell", which tells only what comes).
                    visible: !form.looking && form.preview !== null && form.preview.past === true
                    Layout.fillWidth: true
                    checked: form.alsoPast
                    text: form.preview ? form.sioul.textCounted("rules-also-past", form.preview.count) : ""
                    onToggled: form.alsoPast = checked
                }
            }

            // ---------------------------------------------------- A preset's choices
            // Which calls make a task ("missed-call-task"), each said to Sioul at once; the
            // voicemail threshold, which the Porch's list of calls reads too, where it is set.
            Section {
                objectName: "rulePresetChoices"
                visible: form.row !== null && form.row.kind === "preset" && ((form.row.choices || []).length > 0 || !!form.row.threshold)
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("rules-preset-choices")
                body.spacing: 2

                Repeater {
                    model: form.row && form.row.kind === "preset" ? form.row.choices || [] : []

                    delegate: WrapCheckBox {
                        id: choice

                        required property var modelData

                        objectName: "presetChoice:" + choice.modelData.id
                        Layout.fillWidth: true
                        checked: choice.modelData.on
                        text: choice.modelData.text
                        onToggled: form.sioul.setPresetChoice(form.row.preset, choice.modelData.id, checked)
                    }
                }
                Link {
                    objectName: "presetThreshold"
                    visible: form.row !== null && !!form.row.threshold
                    Layout.fillWidth: true
                    theme: form.theme
                    font.pixelSize: 13
                    text: form.sioul.text("rules-preset-threshold")
                    onActivated: {
                        const open = form.row.threshold
                        form.close()
                        form.sioul.reminderOpened(open.kind, "", "")
                    }
                }
            }

            // ---------------------------------------------------- What it did lately
            // Each result as it stands now: Undo where the rule wrote it, "Not for this one" where it waits.
            Section {
                objectName: "ruleLately"
                visible: form.row !== null && (form.row.lately || []).length > 0
                Layout.fillWidth: true
                theme: form.theme
                title: form.row ? form.sioul.textCounted("rules-lately", (form.row.lately || []).length) : ""
                body.spacing: form.theme.rowGap

                Repeater {
                    model: form.row ? form.row.lately || [] : []

                    delegate: ColumnLayout {
                        id: act

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: act.modelData.line
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: act.modelData.undo || act.modelData.notThis ? form.theme.text : form.theme.muted
                        }
                        Flow {
                            visible: act.modelData.undo || act.modelData.notThis
                            Layout.fillWidth: true
                            spacing: form.theme.labelGap

                            Button {
                                objectName: "ruleActUndo"
                                visible: act.modelData.undo
                                font.pixelSize: 13
                                text: form.sioul.text("ui-undo")
                                Accessible.name: act.modelData.line + ", " + text
                                onClicked: form.sioul.undoRuleAct(JSON.stringify(act.modelData.act))
                            }
                            Button {
                                objectName: "ruleActNotThis"
                                visible: act.modelData.notThis
                                font.pixelSize: 13
                                text: form.sioul.text("rules-not-this-one")
                                Accessible.name: act.modelData.line + ", " + text
                                onClicked: form.sioul.ruleNotForThisOne(form.row.id, act.modelData.object)
                            }
                        }
                    }
                }
            }
        }
    }

    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainText: form.sioul.text("ui-save")
        mainEnabled: form.draft !== null && form.step === "rule" && form.problem === "" && !form.viewOnly
        onAccepted: form.save()
        onRejected: form.close()

        // Back as its preset has it: shown once it was changed (☆).
        WrapButton {
            objectName: "rulePutBack"
            width: Math.min(implicitWidth, parent.width)
            visible: form.row !== null && form.row.mark === "changed" && !!form.row.presetRule && !form.viewOnly
            text: form.sioul.text("rules-put-back")
            onClicked: form.putBack()
        }
        // A copy to change: yours or a preset's.
        WrapButton {
            objectName: "ruleDuplicate"
            width: Math.min(implicitWidth, parent.width)
            visible: form.row !== null && form.row.kind !== "kept" && form.row.unknown !== true && !form.viewOnly
            text: form.sioul.text("rules-duplicate")
            onClicked: form.duplicate()
        }
        // A rule of yours: removed at once, Undo in the status line.
        Button {
            objectName: "ruleRemove"
            visible: form.row !== null && form.row.kind === "own"
            text: form.sioul.text("ui-remove")
            onClicked: {
                const row = form.row
                form.close()
                form.removeAsked(row)
            }
        }
    }
}
