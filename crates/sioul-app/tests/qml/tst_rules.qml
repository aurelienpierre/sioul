// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Rules page's table (docs/rules.md, "The view"), at a phone's width, 412
// points, on a stand-in for Sioul. The table (RulesTab.qml): one row per
// rule in its order, a column's head pressed twice, the marks (★ ☆ = ↗)
// and a twin's line, two lines a row on a phone; the search, accents and
// capitals aside, and the filters by what happens and what it does; the
// keyboard from the search into the table, Space and Enter, no letter; a
// rule switched off and removed from its card, a newer Sioul's shown only
// and its removal asked first; what it did lately in its card, Undo and Not
// for this one where they belong; a row kept elsewhere opening its place; a
// preset as a row with its switch, its card's choices and its details; Put
// back as the preset has it, Duplicate, a preset's action changed. The
// editor (RuleEditor.qml) built from declarations alone: a type and a field
// added here, never written into the editor, show up with their value's
// control; what is not available yet is greyed with "later" and never
// chosen; a parameter fixed or taken from the message; the preview's count
// and "Also for these messages" unticked; Save sends the rule as edited.
// Several rows chosen at once and the bar; everything done from the table
// alone (Delete, a row's menu, the card's switch); New ▾ ▸ A rule; a new
// rule generic first (what happens, on any object, then its fields), made
// by keyboard alone, or from a message; the presets when adding, a sortable
// table on a computer and a drop-down on a phone; the Rules page, its name,
// one sentence, then the table. What every device keeps alike (do-not-disturb
// opened where its switch is, a series' pauses shown only). Nothing past the
// screen's edge. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    // Made up: an invented tax office and shop.
    QtObject {
        id: mock

        signal rulesChanged
        signal answered(string key, string answer)
        signal rulesPreviewed(string found)
        signal rulesStartsFound(string found)
        signal ruleModelSaved(string token, string answer)

        property var calls: []
        property string status: ""
        // The declarations, as the core's catalogue gives them; a test adds to them.
        property var catalogue: ({
            format: 1, phase: 1, levels: [],
            groups: [{ id: "sent", name: "What others send you" }, { id: "kept", name: "What you keep" }, { id: "money", name: "Money" }],
            types: [
                { id: "message", group: "sent", name: "A message", available: true, phase: 1,
                  events: [{ id: "arrives", name: "arrives", available: true, phase: 1 }, { id: "is-sent", name: "is sent", available: false, phase: 2 }],
                  fields: [
                      { id: "sender-domain", name: "its sender's domain", tests: [{ id: "is", name: "is", value: "domains" }], open: false, proof: true, available: true, phase: 1 },
                      { id: "subject", name: "its subject", tests: [{ id: "has-words", name: "has the words", value: "words" }, { id: "contains", name: "contains", value: "text" }], open: false, proof: false, available: true, phase: 1 },
                      { id: "kind", name: "what Sioul recognises in it", tests: [{ id: "is", name: "is", value: "choice" }], choices: [{ id: "bill", name: "a bill", available: true, phase: 1 }, { id: "payment-refused", name: "a payment refused", available: false, phase: 2 }], open: true, proof: false, available: true, phase: 1 },
                      { id: "attachment", name: "its attachments", tests: [{ id: "exists", name: "there is one", value: "none" }], open: false, proof: false, available: true, phase: 1 },
                      { id: "amount", name: "the amount it states", tests: [{ id: "above", name: "above", value: "number" }], open: false, proof: false, available: false, phase: 3 }
                  ],
                  actions: [
                      { id: "tie-to-project", name: "tie it to a project", available: true, phase: 1, params: [{ id: "project", name: "the project", value: "project", required: true, fixed: true, from: [] }] },
                      { id: "trash", name: "move it to the trash", available: false, phase: 4, params: [] }
                  ] },
                { id: "none", group: "", name: "Sioul", available: true, phase: 1, events: [], fields: [], actions: [{ id: "tell", name: "tell you", available: true, phase: 1, params: [] }] },
                { id: "task", group: "kept", name: "A task", available: true, phase: 2, events: [{ id: "is-done", name: "is done", available: false, phase: 2 }], fields: [],
                  actions: [{ id: "make", name: "make a task from a model", available: true, phase: 1, params: [
                      { id: "model", name: "the model", value: "model", required: true, fixed: true, from: [] },
                      { id: "title", name: "its title", value: "text", required: false, fixed: true, from: [{ id: "subject", name: "its subject", available: true, phase: 1 }] },
                      { id: "days", name: "business days after it came", value: "number", required: false, fixed: true, from: [] }] }] }
            ]
        })
        property var choices: ({ project: [{ id: "taxes", name: "Taxes 2025", available: true }], model: [{ id: "pay", name: "Pay a bill", available: true }, { id: "flat/visit", name: "Visit (Flat)", available: true }], topic: [], contact: [],
                                 models: [{ id: "pay", name: "Pay a bill", prefix: "Pay:", list: "", business_days: 3, estimate: 15, supplies: [{ id: "stamps", quantity: 1, name: "Stamps", unit: "" }], editable: true },
                                          { id: "flat/visit", name: "Visit", prefix: "", list: "", business_days: 5, estimate: 30, supplies: [], editable: true }],
                                 supply: [{ id: "stamps", name: "Stamps", unit: "", available: true }, { id: "envelopes", name: "Envelopes", unit: "", available: true }] })
        // What the next model saved answers instead of a save ({id, error}); null: saved.
        property var modelAnswer: null
        // The table, as `rulesView` gives it.
        property var view: ({
            readOnly: false, note: "", count: 4,
            rows: [
                { id: "r1", kind: "own", on: true, switchable: true, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "from anyone at impots.example", then: "tie it to the project Taxes 2025", thenKey: "message/tie-to-project", thenName: "tie it to a project", mark: "", markText: "",
                  sentence: "When a message arrives from anyone at impots.example: tie it to the project Taxes 2025.", problem: "", unknown: false,
                  rule: { id: "r1", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["impots.example"] }] }, then: { type: "message", action: "tie-to-project", with: { project: "taxes" } } },
                  lately: [
                      { line: "Tue 24 Nov 09:20, “Rent”: The moment does not let a notice come now.", act: { at: 3, rule: "r1", object: "mid:c@impots.example" }, object: "mid:c@impots.example", undo: false, notThis: true },
                      { line: "Tue 24 Nov 09:12: “Notice” tied to the project Taxes 2025.", act: { at: 1, rule: "r1", object: "mid:a@impots.example", act: "tie" }, object: "mid:a@impots.example", undo: true, notThis: false },
                      { line: "Mon 23 Nov 08:00: “Old” tied to the project Taxes 2025. Taken back since.", act: { at: 0, rule: "r1", object: "mid:b@impots.example", act: "tie" }, object: "mid:b@impots.example", undo: false, notThis: false }] },
                { id: "r2", kind: "own", on: false, switchable: true, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "from anyone at impots.example", then: "make a task from the model “Pay a bill”", thenKey: "task/make", thenName: "make a task from a model", mark: "", markText: "",
                  sentence: "When a message arrives from anyone at impots.example: make a task from the model “Pay a bill”.", problem: "", unknown: false, rule: { id: "r2", on: false, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["impots.example"] }] }, then: { type: "none", action: "tell", with: {} } }, lately: [] },
                { id: "r3", kind: "own", on: true, switchable: true, when: "When a call is missed", whenKey: "call/is-missed", whenOrder: 5000, conditions: "", then: "tell you", thenKey: "none/tell", thenName: "tell you", mark: "", markText: "",
                  sentence: "When a newer Sioul's rule arrives.", problem: "Written by a newer Sioul.", unknown: true, rule: { id: "r3", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["impots.example"] }] }, then: { type: "none", action: "tell", with: {} } }, lately: [] },
                { id: "r4", kind: "own", on: true, switchable: true, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "from anyone at impots.example", then: "tie it to the project Taxes 2025", thenKey: "message/tie-to-project", thenName: "tie it to a project", mark: "twin", markText: "The same as another rule: it does nothing more.",
                  sentence: "When a message arrives from anyone at impots.example: tie it to the project Taxes 2025.", problem: "", unknown: false, rule: { id: "r4", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["impots.example"] }] }, then: { type: "none", action: "tell", with: {} } }, lately: [] },
                { id: "read:route:1", kind: "kept", on: true, switchable: false, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "from anyone at shop.example", then: "tie it to the project Shop", thenKey: "message/tie-to-project", thenName: "tie it to a project", mark: "kept", markText: "Kept with the project Shop, among its routes; changed on its page.",
                  sentence: "When a message arrives from anyone at shop.example: tie it to the project Shop.", problem: "", unknown: false, rule: {}, open: { kind: "project", uri: "sioul:project/shop", key: "shop" }, openText: "Open the project", lately: [] },
                { id: "r5", kind: "own", preset: "payment-refused-task", on: true, switchable: true, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "saying a payment was refused", then: "make a task from the model “Pay a bill”", thenKey: "task/make", thenName: "make a task from a model", mark: "changed", markText: "Made from a preset, changed since.",
                  sentence: "When a message says a payment was refused: make a task from the model “Pay a bill”, due in 5 days.", problem: "", unknown: false, lately: [],
                  rule: { id: "r5", on: true, preset: "payment-refused-task", when: { type: "message", event: "arrives", if: [{ field: "kind", test: "is", value: ["bill"] }] }, then: { type: "task", action: "make", with: { model: "pay", days: 5 } } },
                  presetRule: { id: "preset:payment-refused-task", on: true, preset: "payment-refused-task", when: { type: "message", event: "arrives", if: [{ field: "kind", test: "is", value: ["bill"] }] }, then: { type: "task", action: "make", with: { model: "pay", days: 1 } } } },
                { id: "preset:missed-call-task", kind: "preset", preset: "missed-call-task", on: true, switchable: true, when: "When a call is missed", whenKey: "call/is-missed", whenOrder: 5000, conditions: "from someone in your address books", then: "make a task to call them back", thenKey: "task/call-back", thenName: "make a task to call them back", mark: "", markText: "",
                  sentence: "When a call from someone in your address books is missed, a task to call them back is made.", problem: "", unknown: false, lately: [],
                  rule: { id: "preset:missed-call-task", on: true, preset: "missed-call-task", when: { type: "message", event: "arrives", if: [{ field: "kind", test: "is", value: ["bill"] }] }, then: { type: "none", action: "tell", with: {} } },
                  choices: [{ id: "in", text: "Their calls you missed", on: true }, { id: "out", text: "Your calls that did not reach them", on: false }], threshold: { kind: "settings:porch.voicemail_seconds", uri: "", key: "" } },
                { id: "preset:payment-refused-task", kind: "preset", preset: "payment-refused-task", on: true, switchable: true, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "saying a payment was refused", then: "make a task from a model", thenKey: "task/make", thenName: "make a task from a model", mark: "star", markText: "As its preset has it.",
                  sentence: "When a message says a payment was refused, a task to pay again is made.", problem: "", unknown: false, lately: [],
                  rule: { id: "preset:payment-refused-task", on: true, preset: "payment-refused-task", when: { type: "message", event: "arrives", if: [{ field: "kind", test: "is", value: ["bill"] }] }, then: { type: "task", action: "make", with: { model: "pay", days: 1 } } },
                  presetRule: { id: "preset:payment-refused-task", on: true, preset: "payment-refused-task", when: { type: "message", event: "arrives", if: [{ field: "kind", test: "is", value: ["bill"] }] }, then: { type: "task", action: "make", with: { model: "pay", days: 1 } } } }],
        })
        // The page's sections, as `rulesView` gives them (design of 11 December 2026, §4.1).
        readonly property var sections: [
            { id: "sioul", name: "What Sioul does by itself", order: 0, add: "", type: "" },
            { id: "reach", name: "Notifications and what reaches you", order: 1, add: "", type: "" },
            { id: "message", name: "Mail", order: 2, add: "Add a rule under Mail…", type: "message" },
            { id: "task", name: "Tasks", order: 3, add: "Add a rule under Tasks…", type: "task" },
            { id: "call", name: "Calls", order: 4, add: "Add a rule under Calls…", type: "call" },
            { id: "clock", name: "The clock", order: 5, add: "Add a rule under The clock…", type: "clock" }
        ]
        // A view given its sections, each row its own as the core works it out: what tells or
        // decides what reaches you, what a module keeps, else the type of what happens.
        function sectioned(view) {
            const out = JSON.parse(JSON.stringify(view))
            out.sections = mock.sections
            for (const row of out.rows) {
                if (!row.section)
                    row.section = ["none/tell", "none/do-not-disturb", "call/decline"].includes(row.thenKey) ? "reach" : row.ownWay ? "sioul" : row.whenKey.split("/")[0]
                row.sectionOrder = mock.sections.findIndex(s => s.id === row.section)
            }
            return out
        }
        // How the page was left on this device (`viewNumber`), never shared.
        property var numbers: ({})
        function viewNumber(name) {
            return mock.numbers[name] || 0
        }
        function setViewNumber(name, value) {
            mock.numbers[name] = value
        }
        // The table, made off the window's thread: the last answer at once (`late`: none yet).
        property bool late: false
        // What the next save answers, and the list as it stands after it (a test's own), else r9.
        property var saveAnswer: null
        property var after: null
        function ask(kind, json) {
            mock.calls.push({ what: "ask", kind: kind })
            return kind === "rules-view" && !mock.late ? JSON.stringify(mock.sectioned(mock.after || mock.view)) : ""
        }
        function rulesCatalogue() {
            return JSON.stringify(mock.catalogue)
        }
        function rulesChoices() {
            return JSON.stringify(mock.choices)
        }
        function takePrivateRulePreviews() {
            mock.calls.push({ what: "takePrivateRulePreviews" })
        }
        function ruleSentence(rule) {
            const r = JSON.parse(rule)
            return JSON.stringify({ sentence: "said: " + r.when.if.map(c => c.field).join(",") + " → " + r.then.action, problem: r.when.if.length === 0 ? "Add a condition." : r.then.action === "" ? "Choose what it does." : "" })
        }
        function rulePreview(rule) {
            mock.calls.push({ what: "rulePreview", rule: JSON.parse(rule) })
            // As Sioul says it: "also for these" never for what acts on the server as mail arrives (phase 7).
            const server = ["auto-reply", "trash"].includes(JSON.parse(rule).then.action)
            mock.rulesPreviewed(JSON.stringify({ asked: rule, count: 2, past: !server, text: "2 messages in the last 30 days:", lines: ["12 Nov, Tax office: “Notice” — tie it", "20 Nov, Tax office: “Reminder” — tie it"] }))
        }
        function saveRule(rule, also) {
            mock.calls.push({ what: "saveRule", rule: JSON.parse(rule), also: also })
            return JSON.stringify(mock.saveAnswer || { id: "r9", error: "" })
        }
        // As the settings' writer does it: nothing answered at once, the answer told with the token.
        function saveRuleModel(token, model) {
            const given = JSON.parse(model)
            mock.calls.push({ what: "saveRuleModel", token: token, model: given })
            if (mock.modelAnswer !== null) {
                mock.ruleModelSaved(token, JSON.stringify(mock.modelAnswer))
                return
            }
            const id = given.id || "check"
            const kept = (mock.choices.models || []).find(m => m.id === id) || { editable: true }
            mock.choices = Object.assign({}, mock.choices, {
                model: mock.choices.model.filter(m => m.id !== id).concat([{ id: id, name: given.name, available: true }]),
                models: (mock.choices.models || []).filter(m => m.id !== id).concat([Object.assign({}, kept, given, { id: id })])
            })
            mock.ruleModelSaved(token, JSON.stringify({ id: id, error: "", choices: mock.choices }))
        }
        function setRuleOn(id, on) {
            mock.calls.push({ what: "setRuleOn", id: id, on: on })
        }
        function setPresetOn(id, on) {
            mock.calls.push({ what: "setPresetOn", id: id, on: on })
        }
        function setPresetChoice(id, choice, on) {
            mock.calls.push({ what: "setPresetChoice", id: id, choice: choice, on: on })
        }
        function removeRule(id) {
            mock.calls.push({ what: "removeRule", id: id })
        }
        function removeRules(ids) {
            mock.calls.push({ what: "removeRules", ids: JSON.parse(ids) })
        }
        function duplicateRules(ids) {
            mock.calls.push({ what: "duplicateRules", ids: JSON.parse(ids) })
        }
        function setRulesOn(rules, presets, on) {
            mock.calls.push({ what: "setRulesOn", rules: JSON.parse(rules), presets: JSON.parse(presets), on: on })
        }
        function undoRuleAct(act) {
            mock.calls.push({ what: "undoRuleAct", act: JSON.parse(act) })
        }
        function ruleNotForThisOne(rule, object) {
            mock.calls.push({ what: "ruleNotForThisOne", rule: rule, object: object })
        }
        function ruleFromMessage(key) {
            return JSON.stringify({ id: "", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["shop.example"] }, { field: "kind", test: "is", value: ["bill"] }] }, then: { type: "", action: "", with: {} } })
        }
        function ruleFromPreset(id) {
            mock.calls.push({ what: "ruleFromPreset", id: id })
            return JSON.stringify({ id: "", on: true, when: { type: "message", event: "arrives", if: [{ field: "kind", test: "is", value: ["bill"] }] }, then: { type: "none", action: "tell", with: {} } })
        }
        function rulesStartsAsk() {
            mock.calls.push({ what: "rulesStartsAsk" })
            mock.rulesStartsFound(JSON.stringify({ messages: [{ key: "/mail/cur/1", subject: "Your bill", from: "Shop", day: "20 November" }, { key: "/mail/cur/2", subject: "Notice", from: "Tax office", day: "12 November" }], presets: mock.presets }))
        }
        // The presets a new rule can start from, as `rulesStartsFound` gives them.
        property var presets: [
            { id: "payment-refused-task", name: "A refused payment to make again", when: "When a message arrives, saying a payment was refused", then: "make a task from a model", sentence: "When a message says a payment was refused, a task to pay again is made.", star: true, type: "message", group: "Mail", groupOrder: 2 },
            { id: "missed-call-task", name: "A missed call to return", when: "When a call is missed", then: "make a task to call them back", sentence: "When a call is missed, a task to call them back is made.", star: false, type: "call", group: "Calls", groupOrder: 4 }
        ]
        function reminderOpened(kind, uri, key) {
            mock.calls.push({ what: "reminderOpened", kind: kind, uri: uri, key: key })
        }
        function setSetting(key, value) {
            mock.calls.push({ what: "setSetting", key: key, value: JSON.parse(value) })
            return ""
        }
        function text(key) {
            return key === "qt-locale" ? "en_GB" : key
        }
        function textCounted(key, n) {
            return key + " " + n
        }
        function textArgs(key, args) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
    }

    // New ▾ (NewMenu.qml) on a stand-in window that records what it is asked to make.
    QtObject {
        id: fakeWindow

        function newThing(kind) {
            mock.calls.push({ what: "newThing", kind: kind })
        }
    }
    Component {
        id: newMenuComponent

        NewMenu {
            sioul: mock
            window: fakeWindow
        }
    }

    // The Rules page (RulesPage.qml): the place of its own the table has since 5 December 2026.
    Component {
        id: rulesPageComponent

        RulesPage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    Flickable {
        id: flick

        anchors.fill: parent
        contentHeight: tab.implicitHeight

        RulesTab {
            id: tab

            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "Rules"
        when: windowShown

        // An item by its objectName under `item`, its views' content too.
        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = (item.children || []).concat(item.contentItem && item.contentItem !== item ? [item.contentItem] : [])
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found !== null)
                    return found
            }
            return null
        }

        // Every item shown, past the right edge of the screen: its name and its right edge.
        function past(item, found) {
            if (!item || !item.visible)
                return found
            const right = item.mapToItem(root, item.width, 0).x
            if (item.width > 0 && right > root.width + 0.5)
                found.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                past(kids[i], found)
            if (item.contentItem && item.contentItem !== item)
                past(item.contentItem, found)
            return found
        }

        function calls(what) {
            return mock.calls.filter(c => c.what === what)
        }

        // The table's line of a rule, by its id (heads and rows walked as one list).
        function lineOf(id) {
            return tab.lines.findIndex(l => !l.head && l.row.id === id)
        }

        function editor() {
            return tab.editor
        }

        function init() {
            mock.late = false
            mock.calls = []
            mock.saveAnswer = null
            mock.modelAnswer = null
            mock.after = null
            tab.window = null
            tab.landing = null
            tab.tinted = ""
            tab.removing = ""
            tab.privatePreview = null
            tab.privatePreviewQueue = []
            tab.query = ""
            tab.thenFilter = ""
            tab.sortKey = "when"
            tab.sortUp = true
            tab.chooseNone()
            mock.numbers = {}
            tab.opened = {}
            tab.reload()
            // Every section open: the tests below the sections' own read every row.
            tab.openAll(true)
            mock.numbers = {}
            const table = find(tab, "rulesTable")
            if (table)
                table.head = ""
            // Every card of the tab closed (the editor, the starts, a question).
            for (const kid of tab.children) {
                if (kid.item && typeof kid.item.close === "function")
                    kid.item.close()
            }
            waitForRendering(tab)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            tryVerify(() => editor() !== null && editor().opened)
            compare(FormWalk.typingLost(this, 4, () => [editor().contentItem]), [])
            editor().close()
        }

        // One row per rule, five columns; sorted by what happens first, then by its words; a
        // click on a head sorts by it, again the other way round.
        function test_private_mcp_preview_is_shown_only_in_rules_page() {
            mock.rulesPreviewed(JSON.stringify({
                private: true,
                requestId: "request-1",
                text: "Would change 1 object; 1 left alone.",
                changed: [{ kind: "task", title: "Private task", does: "Mark it done" }],
                leftAlone: [{ kind: "event", title: "Private event", does: "" }],
                error: ""
            }))
            tryVerify(() => tab.privatePreview !== null, 2000, "the private report received")
            const dialog = tab.previewDialog
            tryVerify(() => dialog.visible, 2000, "the private dialog opened")
            compare(find(dialog, "rulesPrivatePreviewIntro").text, "rules-private-preview-intro")
            verify(find(dialog, "rulesPrivateChanged:Private task").text.includes("Mark it done"))
            verify(find(dialog, "rulesPrivateLeftAlone:Private event") !== null)
            dialog.close()
        }

        // Let go after a while unseen (PageKeeper.qml), the Rules page made again gives back its
        // words, its filter, its order and the rows chosen; asked to let them go then, it does.
        function test_the_rules_page_made_again_gives_back_its_table() {
            const first = createTemporaryObject(rulesPageComponent, root)
            first.table.search("impots")
            first.table.thenFilter = "task/make"
            first.table.sortKey = "then"
            first.table.sortUp = false
            first.table.selected = { r1: true }
            const state = JSON.parse(JSON.stringify(first.keptState()))
            const again = createTemporaryObject(rulesPageComponent, root)
            again.restoreState(state)
            const table = again.table
            compare([table.query, table.thenFilter, table.sortKey, table.sortUp, JSON.stringify(table.selected)], ["impots", "task/make", "then", false, JSON.stringify({ r1: true })])
            compare(find(table, "rulesSearch").text, "impots", "the words in the field")
            table.search("")
            table.selected = ({})
            compare(table.chosen.length, 0, "let go when asked")
        }

        function test_one_row_per_rule_sorted_by_its_columns() {
            compare(tab.shown.length, 8)
            compare(tab.shown.map(r => r.id).join(","), "r3,preset:payment-refused-task,r2,r5,read:route:1,r1,r4,preset:missed-call-task", "section by section; inside one, by what happens, then what it does, then the conditions")
            verify(!find(tab, "rulesHead").visible && find(tab, "rulesSortNarrow").visible, "a phone: the sort in a list")
            const row = tab.line("r1")
            verify(row !== null)
            compare(find(row, "ruleWords").text, "from anyone at impots.example → tie it to the project Taxes 2025", "two lines on a phone")
            const mail = () => tab.shown.filter(r => r.section === "message")
            tab.sortBy("then")
            compare(mail()[0].thenKey, "task/make", "make… before tie…, inside its section")
            compare(tab.shown[0].id, "r3", "the sections keep their order")
            tab.sortBy("then")
            compare(mail()[mail().length - 1].thenKey, "task/make", "pressed again: the other way round")
            tab.sortBy("on")
            compare(mail()[mail().length - 1].id, "r2", "the one off last")
            tab.sortBy("when")
            compare(find(tab.line("r4"), "ruleProblem").text, "The same as another rule: it does nothing more.", "a twin says it under its row")
            compare(find(tab.line("r4"), "ruleMarkNarrow").text, "=")
            compare(find(tab.line("read:route:1"), "ruleMarkNarrow").text, "↗")
            compare(past(tab, []).join("; "), "", "nothing past 412 points")
        }

        // The table comes off the window's thread: nothing said before its answer, then its rows.
        function test_the_table_comes_by_its_answer() {
            mock.late = true
            tab.view = { rows: [], readOnly: false, note: "", count: 0 }
            tab.answered = false
            mock.calls = []
            tab.reload()
            compare(calls("ask").length, 1)
            compare(calls("ask")[0].kind, "rules-view")
            verify(!find(tab, "rulesNone").visible, "no \"no rule yet\" before the answer")
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(mock.view)))
            compare(tab.shown.length, 8)
            mock.answered("calls-view ", JSON.stringify({ rows: [] }))
            compare(tab.shown.length, 8, "another page's answer leaves the table")
            mock.late = false
        }

        // On a computer: the page's whole width, five columns, every row's switch (one kept
        // elsewhere greyed), When as wide as its words and the rest for the conditions and the action.
        function test_a_computer_s_table() {
            tab.width = 1000
            waitForRendering(tab)
            verify(find(tab, "rulesHead").visible && !find(tab, "rulesSortNarrow").visible)
            const mine = find(tab.line("r1"), "ruleSwitch")
            const kept = find(tab.line("read:route:1"), "ruleSwitch")
            verify(mine.visible && mine.enabled && mine.checked)
            verify(kept.visible && !kept.enabled && kept.checked, "kept elsewhere: its state, greyed")
            const when = tab.widthOf("when")
            verify(when < Math.floor((1000 - tab.widthOf("on") - tab.widthOf("mark") - 4 * tab.cellGap) * 0.24), "When no wider than its words: " + when)
            compare(find(tab.line("r1"), "ruleWhen").lineCount, 1, "\"When a message arrives\" on one line")
            compare(tab.widthOf("conditions"), tab.widthOf("then"))
            verify(tab.widthOf("on") + tab.widthOf("mark") + when + 2 * tab.widthOf("then") + 4 * tab.cellGap <= 1000)
            tab.sortBy("mark")
            const markHead = find(tab, "rulesSort:mark")
            verify(!markHead.contentItem.truncated, "the mark's head whole with its ▲")
            tab.sortBy("when")
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
        }

        // Space on a table sorted by the switch: the row moves, the keyboard stays on its rule.
        function test_the_keyboard_stays_on_its_rule() {
            tab.sortBy("on")
            const table = find(tab, "rulesTable")
            find(tab, "rulesSearch").forceActiveFocus()
            keyClick(Qt.Key_Down)
            compare(table.head, "sioul", "Down from the search: the first head")
            const first = tab.shown.filter(r => r.section === "message")[0].id
            table.goTo(lineOf(first))
            compare(tab.shown[table.current].id, first)
            // The answer after a change made elsewhere: that rule now does something else, last of
            // its section's rows.
            const view = JSON.parse(JSON.stringify(mock.view))
            Object.assign(view.rows.find(r => r.id === first), { on: false, then: "tie it to the project Zebra" })
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(view)))
            const mail = tab.shown.filter(r => r.section === "message")
            compare(mail[mail.length - 1].id, first)
            compare(tab.shown[table.current].id, first, "still on the rule changed")
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(mock.view)))
        }

        // The words and the two filters narrow the rows; accents and case aside.
        function test_search_and_filters() {
            tab.query = "SHÔP"
            compare(tab.shown.map(r => r.id).join(","), "read:route:1")
            tab.query = ""
            tab.thenFilter = "task/make"
            compare(tab.shown.map(r => r.id).join(","), "preset:payment-refused-task,r2,r5")
            tab.thenFilter = ""
            verify(find(tab, "rulesFilterWhen") === null, "no filter by what happens: the sections are that")
            tab.query = "nothing like this"
            verify(find(tab, "rulesNoneFound").visible)
            tab.query = ""
            // Every section folded, nothing narrowed: the rules are there, folded, not « none found »
            // (the guide's picture of 27 Dec 2026 said « No rule says that. » over seven sections).
            tab.openAll(false)
            compare(tab.shown.length, 0)
            verify(!find(tab, "rulesNoneFound").visible, "folded sections are not « none found »")
            tab.openAll(true)
        }

        // The keyboard: no letter; Down from the search into the table, Up and Down, End,
        // Enter opens the card, Space turns the rule on or off.
        function test_the_keyboard_browses_the_table() {
            const search = find(tab, "rulesSearch")
            search.forceActiveFocus()
            keyClick(Qt.Key_Down)
            const table = find(tab, "rulesTable")
            verify(table.activeFocus)
            compare(table.head, "sioul", "the first line: a head")
            keyClick(Qt.Key_Down)
            compare(table.head, "reach")
            keyClick(Qt.Key_Down)
            compare([table.head, tab.shown[table.current].id].join("|"), "|r3", "a head, then its rows")
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            compare(tab.shown[table.current].id, "preset:payment-refused-task")
            keyClick(Qt.Key_End)
            compare(table.current, 7)
            table.goTo(lineOf("r2"))
            keyClick(Qt.Key_Space)
            compare(calls("setRuleOn").length, 1)
            compare([calls("setRuleOn")[0].id, calls("setRuleOn")[0].on].join("|"), "r2|true", "the row, off, turned on")
            keyClick(Qt.Key_Return)
            tryVerify(() => editor().opened)
            compare(editor().draft.id, "r2")
            editor().close()
            table.forceActiveFocus()
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Up)
            verify(search.activeFocus, "Up from the first line: back to the search")
        }

        // Which sections are open, by id, in the page's order.
        function openIds() {
            return tab.sectionsAll.filter(sec => tab.opened[sec.id] === true).map(sec => sec.id).join(",")
        }

        // A section's head (design of 11 December 2026, §4.2): its name, how many rules, how many
        // are off, nothing else; the first two parts always there, a type only while it holds a row.
        function test_heads_say_count_and_off() {
            const mail = tab.head("message")
            verify(mail !== null && mail.visible)
            compare([mail.count, mail.off].join("|"), "6|1")
            compare(find(mail, "rulesSectionCount").text, "6  ·  rules-head-off 1")
            compare(mail.Accessible.name, "Mail, rules-head-rules 6, rules-head-off 1, rules-head-open")
            const sioul = tab.head("sioul")
            verify(sioul !== null && sioul.visible, "the first two parts are always there")
            compare(find(sioul, "rulesSectionCount").text, "0")
            verify(tab.head("task") === null, "a type with no row has no section")
            compare(tab.lines.filter(l => l.head).map(l => l.section.id).join(","), "sioul,reach,message,call", "the parts first, then the types")
            verify(mail.height >= 48, "a finger's height on a phone")
            compare(past(tab, []).join("; "), "", "nothing past 412 points")
        }

        // A click on a head closes its section, another opens it; remembered on this device.
        function test_sections_fold() {
            mouseClick(tab.head("message"))
            verify(tab.line("r1") === null && tab.shown.every(r => r.section !== "message"), "closed: its rows gone")
            verify(tab.head("message") !== null, "its head stays")
            compare(mock.numbers["rules-open.message"], 2, "remembered closed on this device")
            // The lines made again: laid out before the next click lands on one.
            waitForRendering(tab)
            mouseClick(tab.head("message"))
            verify(tab.line("r1") !== null)
            compare(mock.numbers["rules-open.message"], 1)
        }

        // Only this one open: Shift with a click, Shift+Enter on its head, its menu.
        function test_open_only_this_one() {
            mouseClick(tab.head("call"), 10, 10, Qt.LeftButton, Qt.ShiftModifier)
            compare(openIds(), "call", "Shift with a click")
            tab.openAll(true)
            const table = find(tab, "rulesTable")
            table.forceActiveFocus()
            table.goTo(tab.lines.findIndex(l => l.head && l.section.id === "reach"))
            keyClick(Qt.Key_Return, Qt.ShiftModifier)
            compare(openIds(), "reach", "Shift+Enter")
            tab.openAll(true)
            waitForRendering(tab)
            mouseClick(tab.head("message"), 10, 10, Qt.RightButton)
            const menu = tab.headsMenu
            tryVerify(() => menu.opened)
            const items = []
            for (let i = 0; i < menu.count; i++)
                items.push(menu.itemAt(i))
            compare(items.map(i => i.objectName).join(","), "rulesHeadOnly,rulesHeadAll,rulesHeadNone,rulesHeadAdd")
            compare(items[3].text, "Add a rule under Mail…")
            items[0].triggered()
            menu.close()
            compare(openIds(), "message", "its menu")
        }

        // Open all, Close all: two flat buttons, rounded as every action, never links (the owner's
        // rule of 22 December 2026), and the head's menu.
        function test_open_all_close_all() {
            verify(find(tab, "rulesOpenAll") instanceof Button && find(tab, "rulesCloseAll") instanceof Button, "actions are buttons")
            find(tab, "rulesCloseAll").clicked()
            verify(tab.shown.length === 0 && tab.lines.length === 4 && tab.lines.every(l => l.head), "every head, no row")
            find(tab, "rulesOpenAll").clicked()
            compare(tab.shown.length, 8)
            waitForRendering(tab)
            mouseClick(tab.head("call"), 10, 10, Qt.RightButton)
            const menu = tab.headsMenu
            tryVerify(() => menu.opened)
            menu.itemAt(2).triggered()
            menu.close()
            compare(openIds(), "")
            tab.openAll(true)
        }

        // The first time, the sections that hold a rule of yours are open, the others closed;
        // then as this device left them.
        function test_sections_remembered() {
            mock.numbers = {}
            tab.opened = {}
            tab.reload()
            compare(openIds(), "reach,message", "yours open, the others closed")
            mock.numbers = { "rules-open.call": 1, "rules-open.message": 2 }
            tab.opened = {}
            tab.reload()
            compare(openIds(), "reach,call", "as this device left them")
            tab.openAll(true)
        }

        // The keyboard walks heads and rows as one list: Right opens a head, Left closes it, Left
        // on a row goes to its head, Enter or Space opens or closes, the Menu key its menu.
        function test_keyboard_walks_heads_and_rows() {
            const table = find(tab, "rulesTable")
            table.forceActiveFocus()
            keyClick(Qt.Key_Home)
            compare(table.head, "sioul")
            keyClick(Qt.Key_Down)
            compare(table.head, "reach")
            keyClick(Qt.Key_Left)
            verify(tab.opened.reach === false, "Left closes it")
            keyClick(Qt.Key_Down)
            compare(table.head, "message", "a closed section's rows are passed")
            keyClick(Qt.Key_Down)
            compare([table.head, tab.shown[table.current].id].join("|"), "|preset:payment-refused-task")
            keyClick(Qt.Key_Left)
            compare(table.head, "message", "Left on a row: its head")
            keyClick(Qt.Key_Space)
            verify(tab.opened.message === false, "Space closes it")
            keyClick(Qt.Key_Return)
            verify(tab.opened.message === true, "Enter opens it")
            table.goTo(tab.lines.findIndex(l => l.head && l.section.id === "reach"))
            keyClick(Qt.Key_Right)
            verify(tab.opened.reach === true, "Right opens it")
            keyClick(Qt.Key_Menu)
            tryVerify(() => tab.headsMenu.opened)
            compare(tab.headsMenu.section.id, "reach")
            verify(!tab.headsMenu.itemAt(3).enabled, "no rule is added among the notifications from here")
            tab.headsMenu.close()
            compare(calls("setRuleOn").length + calls("setPresetOn").length, 0, "a head switches nothing")
        }

        // Several rows chosen across sections: a range skips heads; a section closed lets its rows go.
        function test_rows_chosen_across_sections() {
            const table = find(tab, "rulesTable")
            table.forceActiveFocus()
            table.goTo(lineOf("r3"))
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(table.head, "message", "a head is never chosen")
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(tab.chosen.map(r => r.id).join(","), "r3,preset:payment-refused-task")
            tab.setOpen("message", false)
            compare(tab.chosen.map(r => r.id).join(","), "r3", "let go once its section is closed")
            tab.openAll(true)
            tab.chooseNone()
        }

        // On a computer, the heads are bands across the same columns.
        function test_sections_on_a_computer() {
            tab.width = 1000
            waitForRendering(tab)
            const mail = tab.head("message")
            compare(Math.round(mail.width), Math.round(find(tab, "rulesTable").width))
            verify(find(tab, "rulesHead").visible, "the columns' heads once, above the first section")
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
        }

        // A cell equal to the one above it, in its section, is left empty (When, and Then), so that a
        // project's mappings read as one block; the row the keyboard is on shows all its words, and a
        // screen reader always hears the whole sentence. On a phone: what happens once above its rows.
        function test_repeated_cells_are_empty_and_still_read() {
            tab.width = 1000
            waitForRendering(tab)
            compare(find(tab.line("preset:payment-refused-task"), "ruleWhen").text, "When a message arrives", "the first of its section says it")
            compare(find(tab.line("r2"), "ruleWhen").text, "", "said once")
            compare(find(tab.line("r5"), "ruleThen").text, "", "the same action as above")
            compare(find(tab.line("r1"), "ruleThen").text, "tie it to the project Taxes 2025", "another project")
            compare(find(tab.line("r4"), "ruleThen").text, "", "the same project, named once")
            compare(find(tab.line("preset:missed-call-task"), "ruleWhen").text, "When a call is missed", "a new section says it again")
            const r4 = find(tab.line("r4"), "ruleLine")
            verify(r4.Accessible.name.indexOf("tie it to the project Taxes 2025") >= 0, "the whole sentence for a reader")
            const table = find(tab, "rulesTable")
            table.forceActiveFocus()
            table.goTo(lineOf("r4"))
            compare(find(tab.line("r4"), "ruleThen").text, "tie it to the project Taxes 2025", "the current row shows all its words")
            compare(find(tab.line("r4"), "ruleWhen").text, "When a message arrives")
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
            find(tab, "rulesSearch").forceActiveFocus()
            verify(!find(tab.line("r2"), "ruleWhenNarrow").visible, "a phone: what happens once, above its rows")
            compare(find(tab.line("r5"), "ruleWords").text, "saying a payment was refused", "what it does left out")
            compare(find(tab.line("r4"), "ruleMarkWords").text, "=")
            verify(find(tab.line("r4"), "ruleMarkWords").visible, "its mark beside its words")
        }

        // The search narrows every section at once: those without a match hidden, those with one open
        // while it lasts, their head saying "3 of 28"; cleared, what was open comes back.
        function test_search_opens_the_sections_that_match() {
            tab.setOpen("message", false)
            tab.setOpen("call", false)
            tab.query = "impots"
            compare(tab.lines.filter(l => l.head).map(l => l.section.id).join(","), "message", "a section with no match is hidden")
            compare(tab.shown.map(r => r.id).join(","), "r2,r1,r4", "open while the search lasts")
            compare(tab.head("message").matched, 3)
            compare(find(tab.head("message"), "rulesSectionCount").text, "rules-head-matched  ·  rules-head-off 1")
            // Folded during the search: for its time only.
            tab.toggleSection("message")
            verify(!tab.isOpen("message"), "closed while the search lasts")
            compare(tab.shown.length, 0)
            verify(!find(tab, "rulesNoneFound").visible, "three matched, folded: not « none found »")
            tab.toggleSection("message")
            verify(tab.isOpen("message"))
            tab.openOnly("message")
            tab.query = ""
            verify(tab.opened.message === false && tab.opened.call === false, "what was open comes back")
            compare(tab.head("message").matched, -1)
            tab.query = "nothing like this"
            verify(find(tab, "rulesNoneFound").visible)
            compare(find(tab, "rulesNoneFound").text, "rules-none-found")
            tab.query = ""
            tab.openAll(true)
        }

        // Mail ⚙ ▸ Filters' door (`settings:rules.mail`): Mail's section open and in view, nothing
        // else closed; a project's door: its name searched for.
        function test_the_mail_door_opens_mail_s_section() {
            tab.openAll(false)
            tab.setOpen("call", true)
            tab.showDoor("message", "", "")
            verify(tab.opened.message === true && tab.opened.call === true, "Mail opened, nothing closed")
            const view = JSON.parse(JSON.stringify(mock.view))
            view.projects = { taxes: "Taxes 2025" }
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(view)))
            tab.showDoor("", "", "taxes")
            compare(tab.query, "Taxes 2025")
            compare(find(tab, "rulesSearch").text, "Taxes 2025")
            tab.search("")
            tab.openAll(true)
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(mock.view)))
        }

        // After an edit (design §4.4): the rule's section opens if it was closed, its row is the
        // current row, in view, tinted two seconds; the status line's words are the core's.
        function test_an_edited_rule_lands_in_its_section() {
            const after = JSON.parse(JSON.stringify(mock.view))
            const moved = after.rows.find(r => r.id === "r1")
            Object.assign(moved, { when: "When a call is missed", whenKey: "call/is-missed", whenOrder: 5000 })
            mock.after = after
            mock.saveAnswer = { id: "r1", error: "", section: "call", said: "Rule changed. It is now under Calls." }
            tab.setOpen("call", false)
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            const form = editor()
            tryVerify(() => form.opened)
            form.save()
            verify(!form.opened)
            verify(tab.opened.call === true, "its new section opened")
            compare(mock.numbers["rules-open.call"], 1, "and remembered so")
            const table = find(tab, "rulesTable")
            compare([table.head, tab.shown[table.current].id, tab.shown[table.current].section].join("|"), "|r1|call", "the keyboard on it")
            verify(table.activeFocus)
            compare(tab.tinted, "r1")
            verify(find(tab.line("r1"), "ruleLine").landed)
            tryCompare(tab, "tinted", "", 3000, "two seconds, then as any row")
            verify(tab.landing === null)
        }

        // Hidden by the search: the status line adds "Your search hides it." and offers "Show it",
        // which clears the search and lands on the row.
        function test_a_landing_hidden_by_the_search_offers_to_show_it() {
            const window = { undoMore: null, undoShow: null }
            tab.window = window
            tab.query = "impots"
            mock.saveAnswer = { id: "r3", error: "", section: "reach", said: "Rule changed. It is now under Notifications and what reaches you." }
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            const form = editor()
            tryVerify(() => form.opened)
            form.save()
            verify(!tab.shown.some(r => r.id === "r3"), "the search still hides it")
            compare(tab.tinted, "")
            compare(window.undoMore.line, mock.saveAnswer.said)
            compare(window.undoMore.more, "rules-landed-hidden")
            compare(window.undoShow.line, mock.saveAnswer.said)
            window.undoShow.show()
            compare(tab.query, "")
            compare(find(tab, "rulesSearch").text, "")
            const table = find(tab, "rulesTable")
            compare(tab.shown[table.current].id, "r3")
            compare(tab.tinted, "r3")
        }

        // A copy given another trigger lands as an edit does: in its own section, opened.
        function test_a_copy_with_another_trigger_lands() {
            const after = JSON.parse(JSON.stringify(mock.view))
            const copy = JSON.parse(JSON.stringify(after.rows.find(r => r.id === "r1")))
            Object.assign(copy, { id: "r9", when: "When a call is missed", whenKey: "call/is-missed", whenOrder: 5000, section: undefined })
            copy.rule.id = "r9"
            after.rows.push(copy)
            mock.after = after
            mock.saveAnswer = { id: "r9", error: "", section: "call", said: "Rule saved under Calls: …" }
            tab.setOpen("call", false)
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            const form = editor()
            tryVerify(() => form.opened)
            find(form.footer, "ruleDuplicate").clicked()
            tryVerify(() => form.opened && form.draft.id === "")
            form.save()
            compare(calls("saveRule")[0].rule.id, "", "saved as a new rule")
            verify(tab.opened.call === true)
            const table = find(tab, "rulesTable")
            compare(tab.shown[table.current].id, "r9")
            compare(tab.tinted, "r9")
        }

        // A row of yours: its switch, its card on a tap; Remove at the card's foot (Undo in the
        // status line); a newer Sioul's rule shown only, its removal asked first.
        function test_a_rule_switched_off_and_removed() {
            const toggle = find(tab.line("r1"), "ruleSwitchNarrow")
            verify(toggle.visible && toggle.checked)
            mouseClick(toggle)
            compare([calls("setRuleOn")[0].id, calls("setRuleOn")[0].on].join("|"), "r1|false")
            const kept = find(tab.line("read:route:1"), "ruleSwitchNarrow")
            verify(kept.visible && kept.checked && !kept.enabled, "kept elsewhere: its state shown, switched where it is kept")
            compare(kept.Accessible.name, "rules-switch-kept")
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            tryVerify(() => editor().opened)
            const remove = find(editor().footer, "ruleRemove")
            verify(remove.visible)
            remove.clicked()
            compare(calls("removeRule").length, 1)
            compare(calls("removeRule")[0].id, "r1")
            verify(!editor().opened)
            tab.openRow(tab.shown.find(r => r.id === "r3"))
            tryVerify(() => editor().opened)
            verify(editor().viewOnly && !editor().footer.mainEnabled, "never edited here")
            find(editor().footer, "ruleRemove").clicked()
            compare(calls("removeRule").length, 1, "not yet: asked first")
            compare(tab.removing, "r3")
        }

        // A rule of yours opened from its row: the same editor, filled in, titled as a change;
        // Save sends it with its id, so that it replaces the rule in its place.
        function test_a_rule_of_yours_is_edited_in_its_place() {
            mouseClick(find(tab.line("r1"), "ruleWords"))
            const form = editor()
            tryVerify(() => form.opened)
            compare(form.title, "rules-editor-edit")
            compare([form.draft.id, form.draft.when.if[0].value[0], form.draft.then.with.project].join("|"), "r1|impots.example|taxes", "filled in")
            const action = find(form.contentItem, "ruleAction")
            action.activated(action.model.findIndex(m => m.text === "tell you"))
            compare(form.problem, "")
            form.save()
            const sent = calls("saveRule")
            compare(sent.length, 1)
            compare([sent[0].rule.id, sent[0].rule.then.type, sent[0].rule.then.action].join("|"), "r1|none|tell", "the same rule, changed")
            verify(!form.opened)
        }

        // The card opened on another rule while a value is typed: the other keeps its own value.
        function test_a_value_typed_is_its_own_rule_s() {
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            tryVerify(() => editor() !== null && editor().opened)
            const form = editor()
            const other = form.copy(form.draft)
            other.id = "r9"
            other.when.if[0].value = ["other.example"]
            const field = find(find(form.contentItem, "ruleValue"), "ruleValueText")
            field.forceActiveFocus()
            keyClick(Qt.Key_End)
            keySequence("x,y")
            form.edit(other, false, null)
            wait(50)
            compare(form.draft.id, "r9")
            compare(form.draft.when.if[0].value, ["other.example"])
            compare(find(find(form.contentItem, "ruleValue"), "ruleValueText").text, "other.example")
            form.save()
            compare(calls("saveRule").pop().rule.when.if[0].value, ["other.example"])
        }

        // What it did lately, in the row's card: Undo only where the rule wrote it, Not for this
        // one only where it waits; none for a rule that did nothing.
        function test_what_it_did_lately() {
            tab.openRow(tab.shown.find(r => r.id === "r2"))
            tryVerify(() => editor().opened)
            verify(!find(editor().contentItem, "ruleLately").visible, "nothing done: no part")
            editor().close()
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            tryVerify(() => editor().opened)
            const part = find(editor().contentItem, "ruleLately")
            verify(part.visible)
            compare(part.title, "rules-lately 3")
            const undos = []
            const notThese = []
            const walk = item => {
                if (!item)
                    return
                if (item.objectName === "ruleActUndo")
                    undos.push(item)
                if (item.objectName === "ruleActNotThis")
                    notThese.push(item)
                for (const kid of item.children || [])
                    walk(kid)
            }
            walk(part)
            compare(undos.map(b => b.visible).join(","), "false,true,false", "Undo on the done line alone")
            compare(notThese.map(b => b.visible).join(","), "true,false,false", "Not for this one on the waiting line alone")
            undos[1].clicked()
            compare(calls("undoRuleAct")[0].act.object, "mid:a@impots.example")
            notThese[0].clicked()
            compare([calls("ruleNotForThisOne")[0].rule, calls("ruleNotForThisOne")[0].object].join("|"), "r1|mid:c@impots.example")
            editor().close()
        }

        // Kept elsewhere: a row like any, marked ↗, no switch; opened, it goes where it is kept.
        function test_a_rule_kept_elsewhere_opens_where_it_is_kept() {
            const line = tab.line("read:route:1")
            verify(line !== null)
            mouseClick(find(line, "ruleWords"))
            compare([calls("reminderOpened")[0].kind, calls("reminderOpened")[0].key].join("|"), "project|shop")
            verify(!editor() || !editor().opened, "no card of its own")
        }

        // No presets' tab: what Sioul does through the engine is a row like any, its switch here,
        // its one place; its card holds its choices and the voicemail threshold's link.
        function test_a_preset_is_a_row_with_its_switch_here() {
            verify(find(tab, "rulesTabs") === null, "no presets' tab")
            const missed = tab.line("preset:missed-call-task")
            verify(missed !== null)
            const toggle = find(missed, "ruleSwitchNarrow")
            verify(toggle.visible && toggle.checked)
            mouseClick(toggle)
            compare([calls("setPresetOn")[0].id, calls("setPresetOn")[0].on].join("|"), "missed-call-task|false")
            compare(calls("setRuleOn").length, 0, "never a rule of the list")
            tab.openRow(tab.shown.find(r => r.id === "preset:missed-call-task"))
            const form = editor()
            tryVerify(() => form.opened)
            verify(form.presetMode)
            verify(find(form.contentItem, "rulePresetChoices").visible)
            const theirs = find(form.contentItem, "presetChoice:in")
            const yours = find(form.contentItem, "presetChoice:out")
            verify(theirs.checked && !yours.checked)
            yours.toggle()
            yours.toggled()
            compare(JSON.stringify(calls("setPresetChoice")[0]), JSON.stringify({ what: "setPresetChoice", id: "missed-call-task", choice: "out", on: true }))
            verify(find(form.contentItem, "presetThreshold").visible, "the voicemail threshold, where it is set")
            verify(!find(form.footer, "ruleRemove").visible, "Sioul's own: turned off, never removed")
            form.close()
            compare(past(tab, []).join("; "), "", "nothing past 412 points")
        }

        // Phase 8: what every device keeps alike. Do-not-disturb's reason is a row kept where its
        // switch always was (What reaches you), greyed here and opening there; a series' pauses a
        // preset with its switch here, whose card shows it and changes nothing. At a phone's width
        // (nothing past its edge) and a computer's.
        function test_presets_kept_on_every_device() {
            const view = JSON.parse(JSON.stringify(mock.view))
            view.rows.push({ id: "preset:dnd-pauses", kind: "kept", preset: "dnd-pauses", ownWay: true, on: true, switchable: false, when: "When a moment begins", whenKey: "clock/moment-begins", whenOrder: 9000, conditions: "a pause", then: "turn do-not-disturb on", thenKey: "none/do-not-disturb", thenName: "turn do-not-disturb on", mark: "kept", markText: "Its switch is in What reaches you, under Do-not-disturb, with the other ways it turns on.",
                sentence: "When a pause or Free time begins, do-not-disturb turns on on every device until it ends. If you turn it off meanwhile, it stays off until the next one.", problem: "", unknown: false, lately: [], rule: {},
                open: { kind: "settings:attention.dnd", uri: "", key: "dnd.pauses" }, openText: "Open What reaches you" })
            view.rows.push({ id: "preset:series-paused", kind: "preset", preset: "series-paused", ownWay: true, on: true, switchable: true, when: "When a day comes", whenKey: "clock/day-comes", whenOrder: 9001, conditions: "a holiday", then: "pause during", thenKey: "event/pause", thenName: "pause during", mark: "star", markText: "As its preset has it. Kept alike on every device at once. What you change by hand afterwards stands until its next start.",
                sentence: "When vacations or holidays come, the events of a series that stop then are paused, on every device. A time you put back yourself stays put back, and one you left out yourself is never put back.", problem: "", unknown: false, lately: [],
                rule: { id: "preset:series-paused", on: true, preset: "series-paused", when: { type: "clock", event: "day-comes", if: [] }, then: { type: "event", action: "pause", with: {} } } })
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(view)))
            for (const width of [412, 1000]) {
                tab.width = width
                waitForRendering(tab)
                const dnd = tab.line("preset:dnd-pauses")
                const series = tab.line("preset:series-paused")
                verify(dnd !== null && series !== null, "both rows at " + width)
                verify(!tab.canSwitch(tab.shown.find(r => r.id === "preset:dnd-pauses")), "do-not-disturb's switch stays in its one place")
                verify(tab.canSwitch(tab.shown.find(r => r.id === "preset:series-paused")), "a series' pauses switched here")
                if (width === 412)
                    compare(past(tab, []), [], "nothing past a phone's edge")
                else
                    verify(find(tab.line("preset:dnd-pauses"), "ruleSwitch").visible && !find(tab.line("preset:dnd-pauses"), "ruleSwitch").enabled, "on a computer: its state, greyed")
            }
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
            mock.calls = []
            mouseClick(find(tab.line("preset:dnd-pauses"), "ruleWords"))
            compare([calls("reminderOpened")[0].kind, calls("reminderOpened")[0].key].join("|"), "settings:attention.dnd|dnd.pauses")
            verify(!editor() || !editor().opened, "no card: it opens where it is kept")
            tab.openRow(tab.shown.find(r => r.id === "preset:series-paused"))
            const form = editor()
            tryVerify(() => form.opened)
            verify(form.viewOnly, "shown, nothing changed in its card")
            form.close()
            // Its row's menu offers no Duplicate: the copy could never be saved (review L2).
            tab.menuFor(tab.shown.find(r => r.id === "preset:series-paused"), tab.line("preset:series-paused"), 5, 5)
            const menu = tab.rowsMenu
            tryVerify(() => menu.opened)
            compare(menu.itemAt(2).objectName, "rulesRowDuplicate")
            verify(!menu.itemAt(2).enabled, "no Duplicate for a preset its module keeps")
            menu.close()
            const toggle = find(tab.line("preset:series-paused"), "ruleSwitchNarrow")
            mouseClick(toggle)
            compare([calls("setPresetOn")[0].id, calls("setPresetOn")[0].on].join("|"), "series-paused|false")
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(mock.view)))
        }

        // What Sioul's modules keep by themselves: ↗ rows, their switch greyed, opening their
        // module's setting, or nothing when part of Sioul with no switch; never chosen nor
        // removed. At a phone's width (nothing past its edge) and a computer's.
        function test_sioul_s_own_behaviours_kept_in_their_module() {
            const view = JSON.parse(JSON.stringify(mock.view))
            view.rows.push({ id: "preset:wait-over-told", kind: "kept", preset: "wait-over-told", ownWay: true, on: false, switchable: false, when: "When a task is done", whenKey: "task/is-done", whenOrder: 3000, conditions: "", then: "tell you", thenKey: "none/tell", thenName: "tell you", mark: "kept", markText: "Sioul's own, kept by its module: its switch is where this row leads. It is off where it is kept.",
                sentence: "When a step is done and its wait is over, you are told once.", problem: "", unknown: false, lately: [], rule: {},
                open: { kind: "settings:reminders.waits", uri: "", key: "reminders.waits" }, openText: "Open its setting" })
            view.rows.push({ id: "preset:spam-leaves-list", kind: "kept", preset: "spam-leaves-list", ownWay: true, on: true, switchable: false, when: "When you say a message is spam", whenKey: "message/is-said-spam", whenOrder: 0, conditions: "", then: "leave its list", thenKey: "message/leave-list", thenName: "leave its list", mark: "kept", markText: "Sioul's own, kept by its module: its switch is where this row leads.",
                sentence: "When you say a message from a list is spam, Sioul also leaves that list.", problem: "", unknown: false, lately: [], rule: {},
                open: { kind: "mail-settings:mail.leave_on_spam", uri: "", key: "mail.leave_on_spam" }, openText: "Open its setting" })
            view.rows.push({ id: "preset:github-mail", kind: "kept", preset: "github-mail", ownWay: true, on: true, switchable: false, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "from anyone at github.com", then: "tie it to a task", thenKey: "message/tie-to-task", thenName: "tie it to a task", mark: "", markText: "Always on, part of Sioul, kept by its module.", fixed: true, cardNote: "Always on: part of how Sioul works. Nothing to set.",
                sentence: "When GitHub mails about an issue or a pull request you follow as a task, the message is tied to that task.", problem: "", unknown: false, lately: [], rule: { id: "preset:github-mail", on: true, preset: "github-mail", when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["github.com"] }] }, then: { type: "message", action: "tie-to-project", with: {} } } })
            // A bigger task closed with its last step: kept by its module, its switch its own, here.
            view.rows.push({ id: "preset:bigger-task-closes", kind: "preset", preset: "bigger-task-closes", ownWay: true, on: true, switchable: true, when: "When a task is done", whenKey: "task/is-done", whenOrder: 3000, conditions: "", then: "mark it done", thenKey: "task/mark-done", thenName: "mark it done", mark: "", markText: "Sioul's own, kept by its module; its switch is this row's.", cardNote: "Sioul's own, kept by its module; its switch is this row's.",
                sentence: "When the last step of a task is done, the bigger task is done too.", problem: "", unknown: false, lately: [], rule: { id: "preset:bigger-task-closes", on: true, preset: "bigger-task-closes", when: { type: "task", event: "is-done", if: [] }, then: { type: "task", action: "mark-done", with: {} } } })
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(view)))
            for (const width of [412, 1000]) {
                tab.width = width
                waitForRendering(tab)
                for (const id of ["preset:wait-over-told", "preset:github-mail"]) {
                    verify(tab.line(id) !== null, id + " at " + width)
                    verify(!tab.canSwitch(tab.shown.find(r => r.id === id)), "its switch is its module's")
                }
                if (width === 412)
                    compare(past(tab, []), [], "nothing past a phone's edge")
                else
                    verify(find(tab.line("preset:wait-over-told"), "ruleSwitch").visible && !find(tab.line("preset:wait-over-told"), "ruleSwitch").enabled && !find(tab.line("preset:wait-over-told"), "ruleSwitch").checked, "off in its module, greyed")
            }
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
            mock.calls = []
            mouseClick(find(tab.line("preset:wait-over-told"), "ruleWords"))
            compare([calls("reminderOpened")[0].kind, calls("reminderOpened")[0].key].join("|"), "settings:reminders.waits|reminders.waits")
            // A setting of Mail ⚙ opens there, never in Settings (review M2).
            mouseClick(find(tab.line("preset:spam-leaves-list"), "ruleWords"))
            compare(calls("reminderOpened")[1].kind, "mail-settings:mail.leave_on_spam")
            compare(calls("reminderOpened").length, 2)
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(view)))
            mock.calls = []
            const bigger = find(tab.line("preset:bigger-task-closes"), "ruleSwitchNarrow")
            verify(bigger.visible && bigger.checked && tab.canSwitch(tab.shown.find(r => r.id === "preset:bigger-task-closes")))
            mouseClick(bigger)
            compare([calls("setPresetOn")[0].id, calls("setPresetOn")[0].on].join("|"), "bigger-task-closes|false")
            tab.anchorId = tab.shown[0].id
            tab.chooseTo(tab.shown.length - 1)
            verify(tab.chosen.length > 0 && tab.chosen.every(r => r.kind !== "kept"), "never chosen")
            tab.chooseNone()
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(mock.view)))
        }

        // A row with no door (design of 11 December 2026, B1): always on with nothing to set, it
        // shows no switch and no arrow, and opens its card, read-only, with its own sentence and
        // why nothing changes; a row whose switch is its own keeps its switch, no arrow either.
        function test_a_row_without_a_door_opens_its_card() {
            const view = JSON.parse(JSON.stringify(mock.view))
            view.rows.push({ id: "preset:github-mail", kind: "kept", preset: "github-mail", ownWay: true, on: true, switchable: false, when: "When a message arrives", whenKey: "message/arrives", whenOrder: 0, conditions: "from anyone at github.com", then: "tie it to a task", thenKey: "message/tie-to-task", thenName: "tie it to a task", mark: "", markText: "Always on, part of Sioul, kept by its module.", fixed: true, cardNote: "rules-kept-always-card",
                sentence: "When GitHub mails about an issue or a pull request you follow as a task, the message is tied to that task.", problem: "", unknown: false, lately: [], rule: { id: "preset:github-mail", on: true, preset: "github-mail", when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["github.com"] }] }, then: { type: "message", action: "tie-to-project", with: {} } } })
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(view)))
            for (const width of [412, 1000]) {
                tab.width = width
                waitForRendering(tab)
                const line = tab.line("preset:github-mail")
                verify(line !== null)
                compare(find(line, width === 412 ? "ruleMarkNarrow" : "ruleMark").text, "", "no arrow at " + width)
                if (width === 412)
                    compare(find(line, "ruleSwitchNarrow").opacity, 0, "no switch, its room kept")
                else
                    verify(!find(line, "ruleSwitch").visible, "no switch on a computer")
            }
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
            mock.calls = []
            mouseClick(find(tab.line("preset:github-mail"), "ruleWords"))
            compare(calls("reminderOpened").length, 0, "nowhere else to go")
            const form = editor()
            tryVerify(() => form.opened)
            verify(form.viewOnly, "read-only")
            compare(find(form.contentItem, "ruleSentence").text, "When GitHub mails about an issue or a pull request you follow as a task, the message is tied to that task.", "its own sentence")
            compare(find(form.contentItem, "ruleCardNote").text, "rules-kept-always-card")
            verify(!find(form.contentItem, "ruleOn").visible, "no switch in its card")
            verify(!find(form.footer, "ruleDuplicate").visible && !find(form.footer, "ruleRemove").visible)
            form.close()
            mock.answered("rules-view ", JSON.stringify(mock.sectioned(mock.view)))
        }


        // The foot on a phone 360 points wide, in a larger text: « Put back », « Duplicate » and
        // « Remove » on as many lines as they need, each whole, none past the card's edge.
        function test_the_editor_s_foot_fits_a_phone() {
            root.width = 360
            try {
                tab.openRow(tab.shown.find(r => r.id === "r5"))
                const form = editor()
                tryVerify(() => form.opened)
                form.font.pixelSize = 22
                const back = find(form.footer, "rulePutBack")
                back.text = "Remettre comme le préréglage de Sioul"
                waitForRendering(form.contentItem)
                wait(50)
                const seen = ["rulePutBack", "ruleDuplicate", "ruleRemove", "dialogMain", "dialogCancel"].map(name => find(form.footer, name)).filter(b => b.visible)
                compare(seen.length, 5)
                for (const button of seen) {
                    const at = button.mapToItem(form.footer, 0, 0)
                    verify(at.x >= 0 && at.x + button.width <= form.footer.width + 1, button.objectName + " ends at " + (at.x + button.width) + " of " + form.footer.width)
                    verify(at.y >= 0 && at.y + button.height <= form.footer.height + 1, button.objectName + " down to " + (at.y + button.height))
                }
                verify(back.width < back.implicitWidth && back.contentItem.lineCount > 1, "its words on two lines")
                verify(back.contentItem.contentHeight <= back.contentItem.height + 1 && !back.contentItem.truncated)
                form.close()
            } finally {
                root.width = 412
            }
        }

        // A preset's details in its card; Save sends the preset's rule (its id `preset:<id>`).
        function test_a_preset_s_parameters_open_in_the_editor() {
            tab.openRow(tab.shown.find(r => r.id === "preset:payment-refused-task"))
            const form = editor()
            tryVerify(() => form.opened)
            verify(form.presetMode && !form.viewOnly)
            compare(form.title, "rules-editor-preset")
            form.setParam("days", 3)
            form.save()
            const sent = calls("saveRule")
            compare(sent.length, 1)
            compare([sent[0].rule.id, sent[0].rule.then.with.days].join("|"), "preset:payment-refused-task|3")
        }

        // The points of 2 December: ★ a rule as its preset has it, ☆ one changed since, whose card
        // puts it back as the preset has it (its id and switch kept); a preset's "when" and action
        // can be changed too; any rule can be duplicated, the copy opened new to change.
        function test_marks_put_back_and_duplicate() {
            compare(find(tab.line("preset:payment-refused-task"), "ruleMarkNarrow").text, "★")
            compare(find(tab.line("r5"), "ruleMarkNarrow").text, "☆")
            tab.openRow(tab.shown.find(r => r.id === "r5"))
            let form = editor()
            tryVerify(() => form.opened)
            const back = find(form.footer, "rulePutBack")
            verify(back.visible)
            back.clicked()
            let sent = calls("saveRule")
            compare(sent.length, 1)
            compare([sent[0].rule.id, sent[0].rule.then.with.days, sent[0].rule.on].join("|"), "r5|1|true", "the preset's details, its own id")
            verify(!form.opened)
            // As its preset has it: nothing to put back.
            tab.openRow(tab.shown.find(r => r.id === "preset:payment-refused-task"))
            tryVerify(() => form.opened)
            verify(!find(form.footer, "rulePutBack").visible)
            verify(find(form.contentItem, "ruleAction").enabled, "a preset's action is yours to change")
            verify(find(form.contentItem, "ruleWhen").enabled)
            form.close()
            // Duplicate: the copy, new, in the same editor; saved without an id.
            tab.openRow(tab.shown.find(r => r.id === "r1"))
            tryVerify(() => form.opened)
            find(form.footer, "ruleDuplicate").clicked()
            tryVerify(() => form.opened && form.draft.id === "")
            compare(form.draft.when.if[0].value[0], "impots.example", "the same rule")
            compare(form.title, "rules-editor-new")
            form.save()
            sent = calls("saveRule")
            compare([sent[1].rule.id, sent[1].rule.then.action].join("|"), "|tie-to-project")
        }

        // A call's "when" offers only what can follow it: the call's task and its closing, never a
        // message's action; declining is the phone's screening's, never offered; changing the "when"
        // lets go an action that cannot follow it.
        function test_a_call_s_when_offers_what_follows_it() {
            const before = mock.catalogue
            const added = JSON.parse(JSON.stringify(before))
            added.types[0].actions.forEach(a => a.after = ["message"])
            added.types[2].actions.forEach(a => a.after = ["message"])
            added.types[2].actions.push({ id: "call-back", name: "make a task to call them back", available: true, phase: 1, params: [], after: ["call/is-missed", "call/is-answered", "call/ends"] })
            added.types[1].actions[0].after = ["message"]
            added.types.push({ id: "call", group: "sent", name: "A call", available: true, phase: 1,
                events: [{ id: "rings", name: "rings", available: true, phase: 1 }, { id: "is-missed", name: "is missed", available: true, phase: 1 }],
                fields: [{ id: "card", name: "their card", tests: [{ id: "exists", name: "exists", value: "none" }], open: false, proof: false, available: true, phase: 1 }],
                actions: [{ id: "decline", name: "decline it", available: false, phase: 1, params: [], after: ["call/rings"], elsewhere: true }] })
            mock.catalogue = added
            tab.edit(null)
            const form = editor()
            tryVerify(() => form.opened)
            form.chooseWhen("message", "arrives")
            const action = find(form.contentItem, "ruleAction")
            action.activated(action.model.findIndex(m => m.text === "tie it to a project"))
            compare(form.draft.then.action, "tie-to-project")
            form.setType("call")
            compare(form.draft.when.type, "call")
            compare(form.draft.then.action, "", "a message's action let go")
            form.setEvent("is-missed")
            const offered = action.model.map(m => m.text).join(",")
            compare(offered, "make a task to call them back", "only the call's task follows a missed call")
            form.setEvent("rings")
            compare(action.model.length, 0, "declining is the screening's: nothing offered")
            form.close()
            mock.catalogue = before
        }

        // The editor follows the declarations: a type and a field added here appear, their value's
        // control by its kind; what comes later is greyed and never chosen.
        function test_the_editor_follows_the_declarations() {
            const added = JSON.parse(JSON.stringify(mock.catalogue))
            added.types[0].fields.push({ id: "colour", name: "its colour", tests: [{ id: "is", name: "is", value: "choice" }], choices: [{ id: "blue", name: "blue", available: true, phase: 1 }], open: false, proof: false, available: true, phase: 1 })
            mock.catalogue = added
            tab.edit(null)
            const form = editor()
            tryVerify(() => form.opened)
            compare(form.draft.when.type, "", "nothing chosen at first")
            form.chooseWhen("message", "arrives")
            compare(form.draft.when.type, "message")
            compare(form.draft.when.if.length, 1, "one condition offered at once, on its first field")
            form.removeCondition(0)
            const types = find(form.contentItem, "ruleType")
            compare(types.model.map(m => m.text).join(","), "A message,rules-later: A task", "Sioul, without events, is never a When; a task, with none available yet, later")
            compare(form.draft.when.event, "arrives")
            const events = find(form.contentItem, "ruleEvent")
            compare(events.count, 2)
            compare(events.model[1].text, "rules-later: is sent")
            events.activated(1)
            compare(form.draft.when.event, "arrives", "a greyed event is never chosen")
            mouseClick(find(form.contentItem, "ruleAddCondition"))
            compare(form.draft.when.if.length, 1)
            const field = find(form.contentItem, "ruleField")
            compare(field.model.map(m => m.text).join(","), "its sender's domain,its subject,what Sioul recognises in it,its attachments,rules-later: the amount it states,its colour")
            field.activated(5)
            compare(form.draft.when.if[0].field, "colour")
            const value = find(form.contentItem, "ruleValueChoice")
            tryVerify(() => value.visible)
            compare(value.model[0].text, "blue")
            value.activated(0)
            compare(form.draft.when.if[0].value.join(","), "blue")
            // A test that takes no value: no control (the condition's line made anew at each change).
            find(form.contentItem, "ruleField").activated(3)
            compare(form.draft.when.if[0].test, "exists")
            verify(!find(form.contentItem, "ruleValue").visible)
            mock.catalogue = JSON.parse(JSON.stringify(added))
            mock.catalogue.types[0].fields.pop()
        }

        // Then: the actions under the groups the declarations give them (to this thing, make
        // from it, tie it, tell me), each group named once above its first; a new type, a note,
        // appears by its declaration alone; a parameter is taken from the trigger's own fields,
        // named as that type names them ("its title" of a note, never a message's "its subject").
        function test_the_actions_under_their_groups_and_a_new_type() {
            const before = JSON.parse(JSON.stringify(mock.catalogue))
            const added = JSON.parse(JSON.stringify(mock.catalogue))
            added.action_groups = [{ id: "self", name: "To this thing" }, { id: "make", name: "Make from it" }, { id: "tie", name: "Tie it" }, { id: "tell", name: "Tell me" }]
            added.types.push({ id: "note", group: "kept", name: "A note", available: true, phase: 3,
                events: [{ id: "box-ticked", name: "has a box ticked", available: true, phase: 3 }],
                fields: [{ id: "title", name: "its title", tests: [{ id: "has-words", name: "has the words", value: "words" }], open: false, proof: false, available: true, phase: 3 }],
                actions: [{ id: "tag", group: "self", name: "give it a tag", available: true, phase: 3, after: ["note"], params: [{ id: "tag", name: "the tag", value: "text", required: true, fixed: true, from: [] }] }] })
            added.types[0].actions.forEach(a => a.after = ["message"])
            added.types[1].actions[0].group = "tell"
            added.types[2].actions[0].group = "make"
            added.types[2].actions[0].params[1].from.push({ id: "title", name: "its title", available: true, phase: 3 })
            mock.catalogue = added
            tab.edit(null)
            const form = editor()
            tryVerify(() => form.opened)
            const note = find(form.contentItem, "ruleObject:note")
            verify(note !== null && note.enabled, "a note, by its declaration alone")
            form.chooseWhen("note", "box-ticked")
            compare(form.draft.when.type, "note")
            const action = find(form.contentItem, "ruleAction")
            compare(action.model.map(m => m.text).join(","), "give it a tag,make a task from a model,tell you", "a message's actions never after a note")
            compare(action.model.map(m => m.section).join(","), "To this thing,Make from it,Tell me")
            action.activated(1)
            compare([form.draft.then.type, form.draft.then.action].join("/"), "task/make")
            const title = find(form.contentItem, "ruleParam:title")
            tryVerify(() => title !== null && title.visible)
            mouseClick(find(title, "ruleParamFrom"))
            compare(JSON.stringify(form.draft.then.with.title), JSON.stringify({ from: "title" }), "the note's own title, never a message's subject")
            form.close()
            mock.catalogue = before
        }

        // Phase 4: papers, paper letters and sites appear by their declarations alone (the same list
        // on a computer and on a phone, where it gives way to a type's events); a letter's fields offer its own types and the persons; a paper is kept
        // after a letter or a site's file, never after a site's notification; a letter is tied to a
        // project after a letter alone.
        function test_papers_letters_and_sites_by_their_declarations() {
            const before = JSON.parse(JSON.stringify(mock.catalogue))
            const choicesBefore = JSON.parse(JSON.stringify(mock.choices))
            const added = JSON.parse(JSON.stringify(mock.catalogue))
            added.groups.push({ id: "moments", name: "Moments" })
            added.types[0].actions.forEach(a => a.after = ["message"])
            added.types.push({ id: "paper", group: "kept", name: "A paper", available: true, phase: 4,
                events: [{ id: "renewal-nears", name: "is due for renewal soon", available: true, phase: 4 }],
                fields: [{ id: "type", name: "its type", tests: [{ id: "is", name: "is", value: "paper-kind" }], open: false, proof: false, available: true, phase: 4 }],
                actions: [{ id: "keep", group: "make", name: "keep it as a paper", available: true, phase: 4, after: ["letter", "site/offers-file"], params: [{ id: "for", name: "Whom it is for", value: "person", required: false, fixed: true, from: [] }] }] })
            added.types.push({ id: "letter", group: "sent", name: "A paper letter", available: true, phase: 4,
                events: [{ id: "is-read", name: "is read", available: true, phase: 4 }],
                fields: [{ id: "type", name: "what it is", tests: [{ id: "is", name: "is", value: "choice" }], choices: [{ id: "tax-notice", name: "a tax notice", available: true, phase: 4 }, { id: "bill", name: "a bill", available: true, phase: 4 }], open: false, proof: false, available: true, phase: 4 },
                         { id: "for", name: "whom it is for", tests: [{ id: "is", name: "is", value: "person" }], open: false, proof: false, available: true, phase: 4 }],
                actions: [{ id: "tie-to-project", group: "tie", name: "tie it to a project", available: true, phase: 4, after: ["letter"], params: [{ id: "project", name: "the project", value: "project", required: true, fixed: true, from: [] }] }] })
            added.types.push({ id: "site", group: "moments", name: "A site", available: true, phase: 4,
                events: [{ id: "notifies", name: "sends a notification", available: true, phase: 4 }, { id: "offers-file", name: "offers a file", available: true, phase: 4 }],
                fields: [{ id: "type", name: "the site's type", tests: [{ id: "is", name: "is", value: "choice" }], choices: [{ id: "mailbox", name: "a personal space", available: true, phase: 4 }], open: false, proof: false, available: true, phase: 4 }],
                actions: [] })
            mock.catalogue = added
            mock.choices = Object.assign({}, choicesBefore, { person: [{ id: "me", name: "You", available: true }, { id: "ann", name: "Ann", available: true }], "paper-kind": [{ id: "identity", name: "Identity card", available: true }] })
            try {
                tab.edit(null)
                const form = editor()
                tryVerify(() => form.opened)
                verify(form.narrow, "this file's window is a phone's")
                for (const id of ["paper", "letter", "site"]) {
                    const object = find(form.contentItem, "ruleObject:" + id)
                    verify(object !== null && object.enabled, id + ", by its declaration alone")
                }
                // On a phone the list gives way to the type's events once a type is picked; a computer shows both.
                form.pickType("site")
                compare(form.pickedType, "site")
                verify(!find(form.contentItem, "ruleObjects").visible, "a phone: the site's events alone")
                form.chooseWhen("letter", "is-read")
                compare(form.draft.when.type, "letter")
                const field = find(form.contentItem, "ruleField")
                tryVerify(() => field !== null && field.visible)
                compare(form.draft.when.if[0].field, "type", "a letter's first field, offered at once")
                compare(find(find(form.contentItem, "ruleValue"), "ruleValueChoice").model.map(m => m.text).join(","), "a tax notice,a bill", "its own types")
                form.setField(0, "for")
                tryVerify(() => find(find(form.contentItem, "ruleValue"), "ruleValueChoice").model.map(m => m.text).join(",") === "You,Ann", 2000, "the persons")
                const names = () => find(form.contentItem, "ruleAction").model.map(m => m.text).sort().join(",")
                compare(names(), "keep it as a paper,make a task from a model,tell you,tie it to a project", "a message's actions never after a letter")
                form.chooseWhen("site", "notifies")
                compare(names(), "make a task from a model,tell you", "nothing kept from a notification")
                form.chooseWhen("site", "offers-file")
                compare(names(), "keep it as a paper,make a task from a model,tell you")
                compare(past(form.contentItem, []).join("; "), "", "nothing past the window's edge")
                form.close()
                tryVerify(() => !form.opened)
            } finally {
                mock.catalogue = before
                mock.choices = choicesBefore
            }
        }

        // Phase 5: money movements, invoices and supplies appear by their declarations alone, in the
        // money group; a planned movement's way offers its own two choices, not the editor's lists;
        // placing a movement follows a movement alone, the task to buy more a supply running low.
        function test_money_invoices_and_supplies_by_their_declarations() {
            const before = JSON.parse(JSON.stringify(mock.catalogue))
            const added = JSON.parse(JSON.stringify(mock.catalogue))
            added.groups.push({ id: "money", name: "Money" })
            added.types[0].actions.forEach(a => a.after = ["message"])
            const way = { id: "direction", name: "In or out", value: "choice", required: true, fixed: true, from: [], choices: [{ id: "debit", name: "Money out", available: true, phase: 5 }, { id: "credit", name: "Money in", available: true, phase: 5 }] }
            added.types.push({ id: "movement", group: "money", name: "A money movement", available: true, phase: 5,
                events: [{ id: "appears", name: "appears", available: true, phase: 5 }],
                fields: [{ id: "label", name: "its label", tests: [{ id: "contains", name: "contains", value: "text" }], open: false, proof: false, available: true, phase: 5 }],
                actions: [{ id: "plan", group: "make", name: "plan a money movement", available: true, phase: 5, after: [], params: [way] },
                          { id: "place", group: "self", name: "place it in a budget", available: true, phase: 5, after: ["movement"], params: [] }] })
            added.types.push({ id: "invoice", group: "money", name: "An invoice", available: true, phase: 5,
                events: [{ id: "is-issued", name: "is issued", available: true, phase: 5 }], fields: [], actions: [] })
            added.types.push({ id: "supply", group: "money", name: "A supply", available: true, phase: 5,
                events: [{ id: "runs-low", name: "runs low", available: true, phase: 5 }], fields: [],
                actions: [{ id: "resupply", group: "make", name: "make the task to buy more", available: true, phase: 5, after: ["supply/runs-low"], params: [] }] })
            mock.catalogue = added
            try {
                tab.edit(null)
                const form = editor()
                tryVerify(() => form.opened)
                for (const id of ["movement", "invoice", "supply"]) {
                    const object = find(form.contentItem, "ruleObject:" + id)
                    verify(object !== null && object.enabled, id + ", by its declaration alone")
                }
                const names = () => find(form.contentItem, "ruleAction").model.map(m => m.text).sort().join(",")
                form.chooseWhen("invoice", "is-issued")
                verify(names().indexOf("plan a money movement") >= 0 && names().indexOf("place it in a budget") < 0 && names().indexOf("make the task to buy more") < 0, names())
                form.chooseWhen("movement", "appears")
                verify(names().indexOf("place it in a budget") >= 0, names())
                form.chooseWhen("supply", "runs-low")
                verify(names().indexOf("make the task to buy more") >= 0 && names().indexOf("place it in a budget") < 0, names())
                form.chooseWhen("invoice", "is-issued")
                form.setAction("movement", "plan")
                compare([form.draft.then.type, form.draft.then.action].join("/"), "movement/plan")
                const param = find(form.contentItem, "ruleParam:direction")
                tryVerify(() => param !== null && param.visible)
                compare(find(param, "ruleValueChoice").model.map(m => m.text).join(","), "Money out,Money in", "its own two ways")
                compare(past(form.contentItem, []).join("; "), "", "nothing past the window's edge")
                form.close()
                tryVerify(() => !form.opened)
            } finally {
                mock.catalogue = before
            }
        }

        // Phase 6: texts, bookmarks, projects and the clock appear by their declarations alone, under
        // their groups, on a phone where the list gives way to a type's events; the clock's first field
        // offers its moments; its hour is typed as a time; a bookmark's own actions follow a bookmark
        // alone; after the clock, a notice and nothing that makes a task.
        function test_texts_bookmarks_projects_and_the_clock_by_their_declarations() {
            const before = JSON.parse(JSON.stringify(mock.catalogue))
            const added = JSON.parse(JSON.stringify(mock.catalogue))
            added.groups.push({ id: "moments", name: "Moments" })
            added.types[0].actions.forEach(a => a.after = ["message"])
            // A task from a model follows anything but the clock, as the declarations say.
            added.types.forEach(t => t.actions.filter(a => a.id === "make").forEach(a => a.after = ["message", "text", "bookmark", "project"]))
            added.types.push({ id: "text", group: "sent", name: "A text", available: true, phase: 6,
                events: [{ id: "arrives", name: "arrives", available: true, phase: 6 }],
                fields: [{ id: "words", name: "its words", tests: [{ id: "has-words", name: "has the words", value: "words" }], open: false, proof: false, available: true, phase: 6 }],
                actions: [] })
            added.types.push({ id: "bookmark", group: "kept", name: "A bookmark", available: true, phase: 6,
                events: [{ id: "is-made", name: "is added", available: true, phase: 6 }],
                fields: [{ id: "domain", name: "its site", tests: [{ id: "contains", name: "contains", value: "text" }], open: false, proof: false, available: true, phase: 6 }],
                actions: [{ id: "give-category", group: "self", name: "give it a category", available: true, phase: 6, after: ["bookmark"], params: [{ id: "category", name: "The category", value: "text", required: true, fixed: true, from: [] }] }] })
            added.types.push({ id: "project", group: "kept", name: "A project", available: true, phase: 6,
                events: [{ id: "state-changes", name: "changes state", available: true, phase: 6 }],
                fields: [{ id: "state", name: "where it stands", tests: [{ id: "is", name: "is", value: "choice" }], choices: [{ id: "open", name: "open", available: true, phase: 6 }, { id: "closed", name: "closed", available: true, phase: 6 }], open: false, proof: false, available: true, phase: 6 }],
                actions: [] })
            added.types.push({ id: "clock", group: "moments", name: "The clock", available: true, phase: 6,
                events: [{ id: "moment-begins", name: "a moment of your day begins", available: true, phase: 6 }],
                fields: [{ id: "moment", name: "which moment", tests: [{ id: "is", name: "is", value: "choice" }], choices: [{ id: "work", name: "work", available: true, phase: 6 }, { id: "pause", name: "a pause", available: true, phase: 6 }], open: false, proof: false, available: true, phase: 6 },
                         { id: "hour", name: "the time it begins", tests: [{ id: "after", name: "after", value: "time" }], open: false, proof: false, available: true, phase: 6 }],
                actions: [] })
            mock.catalogue = added
            try {
                tab.edit(null)
                const form = editor()
                tryVerify(() => form.opened)
                verify(form.narrow, "this file's window is a phone's")
                for (const id of ["text", "bookmark", "project", "clock"]) {
                    const object = find(form.contentItem, "ruleObject:" + id)
                    verify(object !== null && object.enabled, id + ", by its declaration alone")
                }
                form.pickType("clock")
                verify(!find(form.contentItem, "ruleObjects").visible, "a phone: the clock's events alone")
                form.chooseWhen("clock", "moment-begins")
                compare(form.draft.when.if[0].field, "moment", "the clock's first field, offered at once")
                compare(find(find(form.contentItem, "ruleValue"), "ruleValueChoice").model.map(m => m.text).join(","), "work,a pause", "its moments")
                form.setField(0, "hour")
                tryVerify(() => find(find(form.contentItem, "ruleValue"), "ruleValueText") !== null && find(find(form.contentItem, "ruleValue"), "ruleValueText").visible, 2000, "a time, typed")
                const names = () => find(form.contentItem, "ruleAction").model.map(m => m.text).sort().join(",")
                compare(names(), "tell you", "after the clock, a notice alone")
                form.chooseWhen("bookmark", "is-made")
                verify(names().indexOf("give it a category") >= 0 && names().indexOf("make a task from a model") >= 0, names())
                form.chooseWhen("text", "arrives")
                verify(names().indexOf("give it a category") < 0 && names().indexOf("make a task from a model") >= 0, names())
                form.chooseWhen("project", "state-changes")
                compare(find(find(form.contentItem, "ruleValue"), "ruleValueChoice").model.map(m => m.text).join(","), "open,closed")
                compare(past(form.contentItem, []).join("; "), "", "nothing past the window's edge")
                form.close()
                tryVerify(() => !form.opened)
            } finally {
                mock.catalogue = before
            }
        }

        // Phase 7: a message's actions on its server, by their declarations: the automatic reply's text
        // as several lines, its period a number, "then stop" a switch; at a phone's and a computer's width.
        function test_server_actions_in_the_editor() {
            const before = JSON.parse(JSON.stringify(mock.catalogue))
            const added = JSON.parse(JSON.stringify(mock.catalogue))
            const stop = { id: "stop", name: "Then stop", value: "flag", required: false, fixed: true, from: [] }
            added.types[0].actions = added.types[0].actions.filter(a => a.id !== "trash").concat([
                { id: "trash", group: "self", name: "move it to the trash", available: true, phase: 7, after: ["message/arrives"], params: [stop] },
                { id: "auto-reply", group: "make", name: "send an automatic reply", available: true, phase: 7, after: ["message/arrives"],
                  params: [{ id: "text", name: "The reply's text", value: "paragraph", required: false, fixed: true, from: [] },
                           { id: "period", name: "Days between two replies to one sender", value: "number", required: false, fixed: true, from: [] }, stop] }])
            mock.catalogue = added
            try {
                for (const width of [412, 1000]) {
                    root.width = width
                    tab.edit(JSON.parse(mock.ruleFromMessage("/mail/cur/1")))
                    const form = editor()
                    tryVerify(() => form.opened)
                    // The test's window keeps a phone's size: the editor laid out at a computer's width by hand.
                    if (width > 412)
                        form.width = 640
                    compare(form.narrow, width < 520, "the editor at " + width)
                    const action = find(form.contentItem, "ruleAction")
                    action.activated(action.model.findIndex(m => m.text === "send an automatic reply"))
                    compare([form.draft.then.type, form.draft.then.action].join("/"), "message/auto-reply")
                    const text = find(find(form.contentItem, "ruleParam:text"), "ruleValueParagraph")
                    tryVerify(() => text !== null && text.visible, 2000, "the reply's text, several lines")
                    text.text = "Away until {until}.\nBack on {back}."
                    text.editingFinished()
                    compare(form.draft.then.with.text, "Away until {until}.\nBack on {back}.")
                    const flag = find(find(form.contentItem, "ruleParam:stop"), "ruleValueFlag")
                    verify(flag !== null && flag.visible && !flag.checked, "then stop: a switch, off")
                    flag.toggle()
                    flag.toggled()
                    compare(form.draft.then.with.stop, true)
                    verify(find(find(form.contentItem, "ruleParam:period"), "ruleValueNumber").visible, "its period, a number")
                    action.activated(action.model.findIndex(m => m.text === "move it to the trash"))
                    compare(form.draft.then.action, "trash", "the trash, offered now")
                    if (width === 412) {
                        tryVerify(() => calls("rulePreview").some(c => c.rule.then.action === "trash") && form.preview !== null, 2000)
                        verify(!find(form.contentItem, "ruleAlsoPast").visible, "no \"also for the last 30 days\" for a server's action")
                    }
                    compare(past(form.contentItem, []).join("; "), "", "nothing past the window's edge at " + width)
                    form.close()
                    tryVerify(() => !form.opened)
                }
            } finally {
                root.width = 412
                const form = editor()
                form.width = Qt.binding(() => Math.min(640, (form.parent ? form.roomWidth : 640) - 2 * form.theme.gap))
                if (form.opened)
                    form.close()
                mock.catalogue = before
            }
        }

        // Then: an action across types, a parameter fixed or taken from the message; the
        // preview's count; Save sends the rule as edited, the past unticked.
        function test_an_action_its_parameters_the_preview_and_save() {
            tab.edit(JSON.parse(mock.ruleFromMessage("/mail/cur/1")))
            const form = editor()
            tryVerify(() => form.opened)
            compare(form.draft.when.if.length, 2, "filled from the message")
            const action = find(form.contentItem, "ruleAction")
            compare(action.displayText, "rules-choose-action")
            const later = action.model.findIndex(m => m.text === "rules-later: move it to the trash")
            verify(later >= 0, "deleting is shown as later, never offered")
            action.activated(later)
            compare(form.draft.then.action, "")
            action.activated(action.model.findIndex(m => m.text === "make a task from a model"))
            compare([form.draft.then.type, form.draft.then.action].join("/"), "task/make")
            const title = find(form.contentItem, "ruleParam:title")
            tryVerify(() => title !== null && title.visible)
            mouseClick(find(title, "ruleParamFrom"))
            compare(JSON.stringify(form.draft.then.with.title), JSON.stringify({ from: "subject" }))
            form.setParam("model", "pay")
            compare(form.problem, "")
            tryVerify(() => calls("rulePreview").length > 0, 2000)
            tryVerify(() => form.preview !== null)
            compare(form.preview.count, 2)
            const also = find(form.contentItem, "ruleAlsoPast")
            verify(also.visible && !also.checked, "the past, unticked")
            compare(also.text, "rules-also-past 2")
            form.save()
            const sent = calls("saveRule")
            compare(sent.length, 1)
            compare(sent[0].also, false)
            compare([sent[0].rule.then.with.model, sent[0].rule.when.if[1].value[0]].join("|"), "pay|bill")
            verify(!form.opened)
            compare(past(form.contentItem, []).join("; "), "", "nothing past 412 points")
        }

        // No model fits: one named in place, kept with the rules (by the settings' writer, its
        // answer told with the press's token), chosen at once, and shown as the model it now is.
        function test_a_new_model_named_in_place() {
            const choicesBefore = mock.choices
            try {
                tab.edit(JSON.parse(mock.ruleFromMessage("/mail/cur/1")))
                const form = editor()
                tryVerify(() => form.opened)
                form.setAction("task", "make")
                const fold = find(form.contentItem, "ruleNewModel")
                tryVerify(() => fold !== null && fold.visible)
                compare(fold.title, "rules-model-new")
                fold.want(true)
                tryVerify(() => find(fold, "ruleModelName") !== null)
                const keep = find(fold, "ruleModelKeep")
                verify(!keep.enabled, "a model needs its name")
                verify(!find(fold, "ruleModelAnother").visible, "nothing shown to leave yet")
                find(fold, "ruleModelName").text = "Check the statement"
                verify(keep.enabled)
                // Below the card's fold of the window: pressed as a screen reader would.
                keep.clicked()
                const sent = calls("saveRuleModel")
                compare(sent.length, 1)
                verify(sent[0].token !== "", "asked with a token")
                compare([sent[0].model.id, sent[0].model.name, sent[0].model.business_days].join("|"), "|Check the statement|3")
                compare(form.draft.then.with.model, "check")
                compare(form.modelAsked, "", "the answer came")
                compare(fold.title, "rules-model-this", "the model kept, shown as itself")
                verify(find(fold, "ruleModelAnother").visible)
                form.close()
            } finally {
                mock.choices = choicesBefore
            }
        }

        // A model's first estimate and the supplies its tasks plan, set in the fold and sent with it.
        function test_a_model_keeps_its_estimate_and_its_supplies() {
            const choicesBefore = mock.choices
            try {
                tab.edit(JSON.parse(mock.ruleFromMessage("/mail/cur/1")))
                const form = editor()
                tryVerify(() => form.opened)
                form.setAction("task", "make")
                const fold = find(form.contentItem, "ruleNewModel")
                tryVerify(() => fold !== null && fold.visible)
                fold.want(true)
                tryVerify(() => find(fold, "ruleModelEstimate") !== null)
                find(fold, "ruleModelName").text = "Post a parcel"
                find(fold, "ruleModelEstimate").value = 20
                const supplies = find(fold, "ruleModelSupplies")
                verify(supplies.visible, "the supplies offered")
                find(supplies, "supplyAdd").clicked()
                tryVerify(() => find(supplies, "supplyPick:0") !== null)
                find(fold, "ruleModelKeep").clicked()
                const sent = calls("saveRuleModel")
                compare(sent.length, 1)
                compare(sent[0].model.estimate, 20)
                compare(JSON.stringify(sent[0].model.supplies), JSON.stringify([{ id: "stamps", quantity: 1 }]))
                compare(form.draft.then.with.model, "check")
                form.close()
            } finally {
                mock.choices = choicesBefore
            }
        }

        // The model a rule names opened again with what it holds, changed and kept by its id (the
        // fold sends only what it shows: the store keeps the rest); a refusal said under the card;
        // « New model » empties it for another; a project's own model opens and is kept the same way.
        function test_a_model_is_opened_again_with_what_it_holds() {
            const choicesBefore = mock.choices
            try {
                tab.edit(JSON.parse(mock.ruleFromMessage("/mail/cur/1")))
                const form = editor()
                tryVerify(() => form.opened)
                form.setAction("task", "make")
                form.setParam("model", "pay")
                const fold = find(form.contentItem, "ruleNewModel")
                tryVerify(() => fold !== null && fold.visible)
                fold.want(true)
                tryVerify(() => find(fold, "ruleModelName") !== null)
                compare(fold.title, "rules-model-this")
                compare([find(fold, "ruleModelName").text, find(fold, "ruleModelPrefix").text, find(fold, "ruleModelDays").value, find(fold, "ruleModelEstimate").value].join("|"), "Pay a bill|Pay:|3|15")
                verify(find(find(fold, "ruleModelSupplies"), "supplyPick:0") !== null, "its supply line")
                compare(find(find(fold, "ruleModelSupplies"), "supplyPick:1"), null)
                waitForRendering(form.contentItem)
                compare(past(form.contentItem, []).join("; "), "", "nothing past 412 points, the fold open")
                find(fold, "ruleModelEstimate").value = 25
                mock.modelAnswer = { id: "", error: "This model is no longer among your rules." }
                find(fold, "ruleModelKeep").clicked()
                compare(form.refused, "This model is no longer among your rules.")
                compare(form.draft.then.with.model, "pay", "the rule's model as it was")
                mock.modelAnswer = null
                find(fold, "ruleModelKeep").clicked()
                const sent = calls("saveRuleModel")
                compare(sent.length, 2)
                compare([sent[1].model.id, sent[1].model.name, sent[1].model.estimate, sent[1].model.business_days].join("|"), "pay|Pay a bill|25|3")
                compare(JSON.stringify(sent[1].model.supplies), JSON.stringify([{ id: "stamps", quantity: 1 }]))
                verify(!("project" in sent[1].model), "what the fold does not show is not sent")
                compare(form.refused, "")
                compare(find(fold, "ruleModelEstimate").value, 25, "the fields as kept")
                find(fold, "ruleModelAnother").clicked()
                compare([fold.title, find(fold, "ruleModelName").text, find(fold, "ruleModelEstimate").value].join("|"), "rules-model-new||0")
                form.setParam("model", "flat/visit")
                compare([fold.title, find(fold, "ruleModelName").text, find(fold, "ruleModelDays").value].join("|"), "rules-model-this|Visit|5", "a project's own model, with what it holds")
                find(fold, "ruleModelDays").value = 2
                find(fold, "ruleModelKeep").clicked()
                compare([calls("saveRuleModel")[2].model.id, calls("saveRuleModel")[2].model.business_days].join("|"), "flat/visit|2")
                form.close()
            } finally {
                mock.choices = choicesBefore
            }
        }

        // The field being typed in is brought into view (a phone's keyboard hides half the form).
        function test_the_field_typed_in_is_kept_in_view() {
            tab.edit(JSON.parse(mock.ruleFromMessage("/mail/cur/1")))
            const form = editor()
            tryVerify(() => form.opened)
            form.setAction("task", "make")
            const flick = form.contentItem.contentItem
            tryVerify(() => flick.contentHeight > flick.height, 2000, "the form is longer than its card")
            flick.contentY = 0
            const days = find(find(form.contentItem, "ruleParam:days"), "ruleValueNumber")
            verify(days !== null)
            days.forceActiveFocus()
            tryVerify(() => {
                const top = days.mapToItem(flick.contentItem, 0, 0).y
                return top >= flick.contentY && top + days.height <= flick.contentY + flick.height
            }, 2000, "the focused box is within the card's view")
            form.close()
        }

        // A new rule starts generic: "Add a rule…" opens the card on what happens alone, the objects
        // under their groups (one with nothing available yet greyed, never chosen), nothing about
        // mail; an object chosen shows its events, one chosen the rule's own step, with one condition
        // on that object's first field. On a phone the objects give way to the events, and back.
        function test_a_new_rule_starts_generic() {
            mouseClick(find(tab, "rulesAdd"))
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            compare(form.title, "rules-editor-new")
            compare(form.step, "start")
            compare(calls("rulesStartsAsk").length, 1, "its starts asked off the window's thread")
            verify(find(form.contentItem, "ruleWhat").visible)
            verify(!find(form.contentItem, "ruleWhen").visible && !find(form.contentItem, "ruleThen").visible, "nothing but what happens")
            verify(!find(form.contentItem, "ruleField"), "no field of a message")
            verify(!form.footer.mainEnabled, "nothing to save yet")
            waitForRendering(form.contentItem)
            const message = find(form.contentItem, "ruleObject:message")
            const task = find(form.contentItem, "ruleObject:task")
            verify(message.enabled && !task.enabled, "a task, with nothing available yet, greyed")
            compare(task.Accessible.name, "rules-later: A task")
            verify(!find(form.contentItem, "ruleObject:none"), "Sioul, with no event, is no object")
            verify(task.mapToItem(message, 0, 0).y >= message.height, "below the message, under its own group")
            mouseClick(task)
            compare(form.pickedType, "", "never chosen")
            verify(!find(form.contentItem, "ruleFromMessage").visible, "no start from a message before mail is chosen")
            mouseClick(message)
            compare(form.pickedType, "message")
            verify(find(form.contentItem, "ruleFromMessage").visible, "a message chosen: its own start offered")
            waitForRendering(form.contentItem)
            verify(!find(form.contentItem, "ruleObjects").visible, "a phone: the events in their place")
            verify(find(form.contentItem, "ruleObjectsBack").visible)
            const sent = find(form.contentItem, "ruleHappens:is-sent")
            verify(!sent.enabled)
            mouseClick(sent)
            compare(form.step, "start")
            mouseClick(find(form.contentItem, "ruleObjectsBack"))
            verify(find(form.contentItem, "ruleObjects").visible)
            waitForRendering(form.contentItem)
            mouseClick(find(form.contentItem, "ruleObject:message"))
            waitForRendering(form.contentItem)
            mouseClick(find(form.contentItem, "ruleHappens:arrives"))
            compare(form.step, "rule")
            compare([form.draft.when.type, form.draft.when.event].join("/"), "message/arrives")
            compare(form.draft.when.if.length, 1)
            compare(form.draft.when.if[0].field, "sender-domain", "one condition on the object's first field")
            verify(find(form.contentItem, "ruleWhen").visible && find(form.contentItem, "ruleThen").visible)
            verify(!find(form.contentItem, "ruleWhat").visible)
            form.close()
            compare(past(tab, []).join("; "), "", "nothing past 412 points")
        }

        // The first step by keyboard alone on a computer: Down through the objects, Right to the
        // events of the one the keyboard is on, Down, Enter chooses; then Tab to the condition's value,
        // typed; the action chosen with the arrows; Save by Space on it. Created without a mouse.
        function test_a_rule_made_by_keyboard_alone() {
            tab.width = 1000
            waitForRendering(tab)
            const add = find(tab, "rulesAdd")
            add.forceActiveFocus()
            keyClick(Qt.Key_Return)
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            compare(form.step, "start")
            const message = find(form.contentItem, "ruleObject:message")
            message.forceActiveFocus()
            keyClick(Qt.Key_Right)
            compare(form.pickedType, "message")
            tryVerify(() => find(form.contentItem, "ruleHappens:arrives").activeFocus)
            keyClick(Qt.Key_Return)
            compare(form.step, "rule")
            form.setValue(0, ["impots.example"])
            const action = find(form.contentItem, "ruleAction")
            action.forceActiveFocus()
            keyClick(Qt.Key_Down)
            verify(form.draft.then.action !== "", "an action chosen with the arrows")
            form.setAction("message", "tie-to-project")
            form.setParam("project", "taxes")
            compare(form.problem, "")
            verify(form.footer.mainEnabled)
            form.footer.accepted()
            compare(calls("saveRule").length, 1)
            compare([calls("saveRule")[0].rule.when.type, calls("saveRule")[0].rule.when.if[0].value[0], calls("saveRule")[0].rule.then.action].join("|"), "message|impots.example|tie-to-project")
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
        }

        // Or from a message of the last 30 days, in the same card's first step once a message is the
        // thing chosen: found by its words, its draft fills the card.
        function test_a_new_rule_from_a_message() {
            tab.add()
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            verify(!form.startsLooking, "found")
            const fold = find(form.contentItem, "ruleFromMessage")
            verify(!fold.visible, "nothing about mail before mail is chosen")
            form.pickType("message")
            verify(fold.visible)
            form.find = "tax"
            compare(form.found.length, 1)
            compare(form.found[0].subject, "Notice")
            form.fromMessage(form.found[0].key)
            compare(form.step, "rule")
            compare(form.draft.when.if[1].value[0], "bill")
            verify(!fold.visible)
            form.close()
        }

        // The question asked before removing (ConfirmDialog), once made.
        function question() {
            const kid = tab.children.find(c => c.item && typeof c.item.ask === "function" && c.item.confirmed !== undefined)
            return kid ? kid.item : null
        }

        // Several rows at once, by keyboard on a computer: Shift with the arrows chooses the rows
        // passed (never one kept elsewhere), Ctrl moves without choosing and Ctrl with Space adds
        // one; the bar turns on or off only the rows that change, in one call; removing several
        // asks once and sends only your rules; a preset's row stays, said under the bar; Escape
        // chooses none.
        function test_several_rows_chosen_by_keyboard() {
            tab.width = 1000
            waitForRendering(tab)
            find(tab, "rulesSearch").forceActiveFocus()
            keyClick(Qt.Key_Down)
            const table = find(tab, "rulesTable")
            verify(table.activeFocus)
            verify(!find(tab, "rulesChosenBar").visible, "nothing chosen: no bar")
            table.goTo(lineOf("preset:payment-refused-task"))
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(tab.chosen.map(r => r.id).join(","), "preset:payment-refused-task,r2,r5")
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(tab.chosen.map(r => r.id).join(","), "preset:payment-refused-task,r2,r5,r1", "a row kept elsewhere is passed, never chosen")
            verify(find(tab, "rulesChosenBar").visible)
            compare(find(tab, "rulesChosenCount").text, "rules-selected: 4")
            verify(find(tab, "rulesChosenPresets").visible, "a preset's row stays: said")
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            compare(tab.shown[table.current].id, "r4", "Ctrl moves, the choice kept")
            compare(tab.chosen.length, 4)
            keyClick(Qt.Key_Space, Qt.ControlModifier)
            compare(tab.chosen.length, 5, "Ctrl with Space adds the current row")
            keyClick(Qt.Key_Space, Qt.ControlModifier)
            compare(tab.chosen.length, 4, "and again lets it go")
            compare(calls("setRuleOn").length, 0, "Ctrl with Space never switches")
            find(tab, "rulesChosenOff").clicked()
            compare(calls("setRulesOn").length, 1, "one call for all")
            const off = calls("setRulesOn")[0]
            compare([off.rules.join(","), off.presets.join(","), off.on].join("|"), "r5,r1|payment-refused-task|false", "only the rows that change")
            find(tab, "rulesChosenOn").clicked()
            compare([calls("setRulesOn")[1].rules.join(","), calls("setRulesOn")[1].presets.join(",")].join("|"), "r2|")
            find(tab, "rulesChosenRemove").clicked()
            compare(calls("removeRules").length, 0, "asked first")
            const ask = question()
            verify(ask !== null && ask.opened)
            ask.confirmed()
            compare(calls("removeRules").length, 1, "once, for all")
            compare(calls("removeRules")[0].ids.join(","), "r2,r5,r1", "your rules alone: the preset's row stays")
            compare(tab.chosen.length, 0, "chosen none once removed")
            ask.close()
            // Duplicate: your rules copied in one call.
            table.forceActiveFocus()
            table.goTo(lineOf("r2"))
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            find(tab, "rulesChosenDuplicate").clicked()
            compare(calls("duplicateRules")[0].ids.join(","), "r2,r5")
            compare(tab.chosen.length, 0)
            table.forceActiveFocus()
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            verify(tab.chosen.length > 0)
            keyClick(Qt.Key_Escape)
            compare(tab.chosen.length, 0, "Escape chooses none")
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
        }

        // A click with Shift chooses from the last row chosen, with Ctrl one more; on a phone the
        // check column chooses, and once something is chosen a tap on a row chooses it too,
        // instead of opening its card.
        function test_several_rows_chosen_by_hand() {
            const box = find(tab.line("r1"), "ruleChoose")
            verify(box.visible && box.enabled)
            const none = find(tab.line("read:route:1"), "ruleChoose")
            verify(!none.enabled && none.opacity === 0, "kept elsewhere: no box, its room kept")
            compare(Math.round(find(tab.line("read:route:1"), "ruleSwitchNarrow").mapToItem(tab, 0, 0).x), Math.round(find(tab.line("r1"), "ruleSwitchNarrow").mapToItem(tab, 0, 0).x), "every switch lines up")
            mouseClick(box)
            compare(tab.chosen.map(r => r.id).join(","), "r1")
            mouseClick(find(tab.line("r4"), "ruleWords"))
            compare(tab.chosen.map(r => r.id).join(","), "r1,r4", "a tap chooses while choosing")
            verify(!editor() || !editor().opened, "no card opened")
            mouseClick(find(tab.line("r4"), "ruleWords"))
            compare(tab.chosen.map(r => r.id).join(","), "r1")
            tab.chooseNone()
            tab.width = 1000
            waitForRendering(tab)
            mouseClick(find(tab.line("r2"), "ruleWhen"), 5, 5, Qt.LeftButton, Qt.ControlModifier)
            mouseClick(find(tab.line("r4"), "ruleWhen"), 5, 5, Qt.LeftButton, Qt.ShiftModifier)
            compare(tab.chosen.map(r => r.id).join(","), "r2,r5,r1,r4", "from r2 to r4, the row kept elsewhere passed")
            verify(!editor() || !editor().opened)
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
            compare(past(tab, []).join("; "), "", "the bar fits on a phone")
        }
            // Everything from the table alone, by keyboard: Delete removes the row the keyboard is on
        // (Undo in the status line), never a preset's, which says it stays; the Menu key and
        // Shift+F10 open a row's menu (open, turn on or off, duplicate, remove), which a right
        // click opens too; Enter opens the card, whose switch turns the rule on or off at once.
        function test_everything_from_the_table() {
            tab.width = 1000
            waitForRendering(tab)
            const table = find(tab, "rulesTable")
            table.forceActiveFocus()
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Delete)
            compare(calls("removeRule").length, 0, "on a head: nothing removed")
            table.goTo(lineOf("r2"))
            keyClick(Qt.Key_Delete)
            compare(calls("removeRule").length, 1)
            compare(calls("removeRule")[0].id, "r2", "the row the keyboard is on")
            table.pick(tab.shown.findIndex(r => r.id === "preset:payment-refused-task"))
            keyClick(Qt.Key_Delete)
            compare(calls("removeRule").length, 1, "a preset's row is never removed")
            compare(mock.status, "rules-select-presets-stay")
            // The row's menu by keyboard.
            table.pick(tab.shown.findIndex(r => r.id === "r1"))
            keyClick(Qt.Key_Menu)
            const menu = tab.rowsMenu
            tryVerify(() => menu.opened)
            compare(menu.row.id, "r1")
            const items = []
            for (let i = 0; i < menu.count; i++)
                items.push(menu.itemAt(i))
            compare(items.map(i => i.objectName).join(","), "rulesRowOpen,rulesRowSwitch,rulesRowDuplicate,rulesRowRemove")
            compare(items[1].text, "rules-select-off", "on: the menu turns it off")
            verify(items.every(i => i.enabled))
            items[1].triggered()
            menu.close()
            compare([calls("setRuleOn")[0].id, calls("setRuleOn")[0].on].join("|"), "r1|false")
            keyClick(Qt.Key_F10, Qt.ShiftModifier)
            tryVerify(() => menu.opened)
            menu.itemAt(2).triggered()
            menu.close()
            tryVerify(() => editor() !== null && editor().opened)
            compare([editor().draft.id, editor().draft.when.if[0].value[0]].join("|"), "|impots.example", "the copy, new, in the card")
            editor().close()
            // A preset's row: its menu removes nothing; a row kept elsewhere has none.
            tab.menuFor(tab.shown.find(r => r.id === "preset:missed-call-task"), tab.line("preset:missed-call-task"), 5, 5)
            tryVerify(() => menu.opened)
            verify(!menu.itemAt(3).enabled, "a preset's row: Remove greyed")
            menu.close()
            tryVerify(() => !menu.visible)
            tab.menuFor(tab.shown.find(r => r.id === "read:route:1"), tab.line("read:route:1"), 5, 5)
            verify(!menu.opened, "kept elsewhere: opened where it is kept")
            mouseClick(find(tab.line("r5"), "ruleWhen"), 5, 5, Qt.RightButton)
            tryVerify(() => menu.opened)
            compare(menu.row.id, "r5", "a right click: the row's menu")
            menu.close()
            tryVerify(() => !menu.visible)
            // Enter opens the card; its switch turns the rule off at once, and Save keeps it off.
            table.forceActiveFocus()
            table.pick(tab.shown.findIndex(r => r.id === "r5"))
            keyClick(Qt.Key_Return)
            const form = editor()
            tryVerify(() => form.opened)
            const on = find(form.contentItem, "ruleOn")
            verify(on.visible && on.enabled && on.checked)
            compare(on.text, "rules-card-on")
            on.toggle()
            on.toggled()
            compare([calls("setRuleOn")[1].id, calls("setRuleOn")[1].on].join("|"), "r5|false")
            verify(!on.checked)
            form.save()
            compare(calls("saveRule")[0].rule.on, false, "a save keeps it as switched")
            // A preset's card: its switch is the preset's.
            tab.openRow(tab.shown.find(r => r.id === "preset:missed-call-task"))
            tryVerify(() => form.opened)
            const presetOn = find(form.contentItem, "ruleOn")
            presetOn.toggle()
            presetOn.toggled()
            compare([calls("setPresetOn")[0].id, calls("setPresetOn")[0].on].join("|"), "missed-call-task|false")
            form.close()
            tab.width = Qt.binding(() => root.width)
            waitForRendering(tab)
        }
        // The Rules page opens calm: its name, then one sentence saying what rules do, then the
        // table with its "Add a rule…" (everything the table does goes with it); within a phone's width.
        function test_the_rules_page() {
            const page = createTemporaryObject(rulesPageComponent, root)
            verify(page !== null)
            const title = find(page, "rulesPageTitle")
            compare(title.text, "ui-rules")
            const table = find(page, "rulesTab")
            verify(table === page.table, "the table, in the page")
            // No paragraph of help at its head (decided in the owner's place, 24 December 2026): the
            // guide holds it.
            for (let i = 0; i < table.children.length; i++)
                verify(!(table.children[i].visible && table.children[i].text === "rules-about"), "no help paragraph")
            const add = find(page, "rulesAdd")
            verify(add.mapToItem(page, 0, 0).y > title.mapToItem(page, 0, 0).y, "under the name, the table's Add a rule…")
            compare(past(page, []), [], "nothing past the screen's edge")
        }

        // « Nouveau » holds data objects alone (the owner's rule of 22 December 2026): no rule
        // there; the Rules page's « Ajouter une règle… » is its door (16s).
        function test_new_offers_no_rule() {
            const menu = createTemporaryObject(newMenuComponent, root)
            verify(menu !== null)
            menu.open()
            tryVerify(() => menu.opened)
            for (let i = 0; i < menu.count; i++) {
                const item = menu.itemAt(i)
                verify(!item || item.text !== "new-rule", "no rule among the data objects")
            }
            menu.close()
        }
            // The presets when adding, on a computer: a table of their name, what happens, what it does and
        // ★ (one of yours already is it), grouped by the type of what happens as the page's sections,
        // sorted by a column's head inside each group and again the other way round; a click or Enter
        // on a row fills the card from it, every field left to change.
        function test_the_presets_table() {
            tab.add()
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            const part = find(form.contentItem, "ruleStartPresets")
            verify(part.visible)
            part.want(true)
            const presets = find(part, "rulePresets")
            // The card is as wide as this test's window (a phone's): the computer's table asked for here.
            presets.narrow = false
            verify(find(presets, "rulePresetsTable").visible && !find(presets, "rulePresetsChoice").visible)
            compare(presets.sorted.map(p => p.id).join(","), "payment-refused-task,missed-call-task", "Mail's group before Calls'")
            compare([presets.groupAbove(0), presets.groupAbove(1)].join("|"), "Mail|Calls", "each group named above its first")
            compare(find(presets, "rulePreset:payment-refused-task") !== null, true)
            compare(find(find(presets, "rulePreset:payment-refused-task"), "rulePresetStar").text, "★")
            compare(find(find(presets, "rulePreset:missed-call-task"), "rulePresetStar").text, "")
            const grouped = presets.presets
            presets.presets = grouped.map(p => Object.assign({}, p, { group: "Mail", groupOrder: 2 }))
            compare(presets.groupAbove(0), "", "one group: no line")
            compare(presets.sorted.map(p => p.id).join(","), "missed-call-task,payment-refused-task", "by name")
            presets.sortBy("star")
            compare(presets.sorted[0].id, "payment-refused-task", "★ first")
            presets.sortBy("star")
            compare(presets.sorted[0].id, "missed-call-task", "pressed again: the other way round")
            presets.sortBy("when")
            compare(presets.sorted[0].id, "missed-call-task", "When a call… before When a message…")
            presets.presets = Qt.binding(() => form.presetsHere)
            presets.sortBy("name")
            const table = find(presets, "rulePresetsTable")
            table.forceActiveFocus()
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Return)
            compare(calls("ruleFromPreset").map(c => c.id).join(","), "payment-refused-task")
            compare(form.step, "rule", "the card filled from it")
            compare(form.draft.when.if[0].value[0], "bill")
            verify(!part.visible)
            verify(form.footer.mainEnabled, "ready to save, or to change first")
            presets.narrow = Qt.binding(() => form.narrow)
            form.close()
        }

        // A new rule opens on what happens alone: the presets wait in one closed fold at the card's
        // foot, "Start from a preset · 2", closed again each time the card opens.
        function test_a_new_rule_opens_generic() {
            tab.add()
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            const fold = find(form.contentItem, "ruleStartPresets")
            verify(fold.visible && !fold.open, "folded")
            compare(fold.title, "rules-presets-fold 2")
            const what = find(form.contentItem, "ruleWhat")
            waitForRendering(form.contentItem)
            verify(fold.mapToItem(form.contentItem, 0, 0).y > what.mapToItem(form.contentItem, 0, 0).y, "at the foot, under what happens")
            fold.want(true)
            form.close()
            tab.add()
            tryVerify(() => form.opened)
            verify(!fold.open, "closed each time the card opens")
            form.close()
        }

        // Once a type is chosen, the fold holds its presets alone ("Presets under Mail · 1"); a type
        // with none has no fold.
        function test_presets_fold_grouped_then_narrowed() {
            tab.add()
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            const fold = find(form.contentItem, "ruleStartPresets")
            compare(form.presetsHere.map(p => p.id).join(","), "payment-refused-task,missed-call-task")
            form.pickType("message")
            compare(form.pickedType, "message")
            compare(form.presetsHere.map(p => p.id).join(","), "payment-refused-task", "narrowed to mail")
            compare(fold.title, "rules-presets-fold-under")
            fold.want(true)
            const presets = find(fold, "rulePresets")
            verify(!presets.grouped, "one group: no line above it")
            form.pickedType = "task"
            verify(!fold.visible, "no preset about tasks: no fold")
            form.close()
        }

        // "Add a rule under Mail…" in a section's menu: the card with mail chosen, its presets one
        // press away.
        function test_a_section_s_menu_adds_a_rule_about_its_type() {
            waitForRendering(tab)
            mouseClick(tab.head("message"), 10, 10, Qt.RightButton)
            const menu = tab.headsMenu
            tryVerify(() => menu.opened)
            compare(menu.itemAt(3).objectName, "rulesHeadAdd")
            menu.itemAt(3).triggered()
            menu.close()
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            compare(form.pickedType, "message")
            compare(form.step, "start")
            const fold = find(form.contentItem, "ruleStartPresets")
            verify(fold.visible && !fold.open)
            compare(form.presetsHere.map(p => p.id).join(","), "payment-refused-task")
            form.close()
        }

        // A face's editor with its action fixed (a notice, a project's filing): no choice of what it
        // does, which stays through a change of what happens; saved, the rule holds it.
        function test_the_editor_with_a_fixed_action() {
            tab.edit(null)
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            form.editScoped(null, { action: { type: "message", action: "tie-to-project" } })
            compare(form.step, "start")
            verify(!find(form.contentItem, "ruleStartPresets").visible, "no preset replaces what the face is about")
            form.chooseWhen("message", "arrives")
            compare(form.step, "rule")
            verify(!find(form.contentItem, "ruleAction").visible, "what it does is fixed: not asked")
            verify(find(form.contentItem, "ruleType").visible, "what happens is still chosen")
            compare([form.draft.then.type, form.draft.then.action].join("/"), "message/tie-to-project")
            form.setAction("none", "tell")
            form.setParam("project", "taxes")
            form.save()
            const sent = calls("saveRule")
            compare(sent.length, 1)
            compare([sent[0].rule.when.type, sent[0].rule.then.type, sent[0].rule.then.action].join("|"), "message|message|tie-to-project", "the fixed action saved, nothing else")
            // Opened again without a scope: everything can be chosen.
            tab.edit(null)
            tryVerify(() => form.opened)
            compare(form.fixedAction, null)
            form.chooseWhen("message", "arrives")
            verify(find(form.contentItem, "ruleAction").visible)
            form.close()
        }

        // A face's editor with its type fixed (a project's mail): the card asks only what happens to
        // that thing, never which thing; saved, the rule watches it.
        function test_the_editor_with_a_fixed_type() {
            tab.edit(null)
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            form.editScoped(null, { type: "message" })
            compare(form.step, "start")
            compare(form.pickedType, "message")
            verify(!find(form.contentItem, "ruleObjects").visible, "no other thing offered")
            verify(!find(form.contentItem, "ruleObjectsBack").visible)
            verify(find(form.contentItem, "ruleHappens:arrives").visible)
            mouseClick(find(form.contentItem, "ruleHappens:arrives"))
            compare(form.step, "rule")
            verify(!find(form.contentItem, "ruleType").visible, "the thing is fixed: not asked")
            verify(find(form.contentItem, "ruleEvent").visible)
            verify(find(form.contentItem, "ruleAction").visible, "what it does is yours")
            form.setAction("message", "tie-to-project")
            form.setParam("project", "taxes")
            form.save()
            compare(calls("saveRule")[0].rule.when.type, "message")
            form.close()
        }

        // On a phone, the presets are a drop-down, ★ before the name of one that is already yours.
        function test_the_presets_drop_down_on_a_phone() {
            tab.add()
            const form = editor()
            tryVerify(() => form !== null && form.opened)
            find(form.contentItem, "ruleStartPresets").want(true)
            const presets = find(form.contentItem, "rulePresets")
            const choice = find(presets, "rulePresetsChoice")
            verify(choice.visible && !find(presets, "rulePresetsTable").visible)
            compare(choice.displayText, "rules-presets-choose")
            compare(choice.model.map(m => m.text).join("|"), "★ A refused payment to make again|A missed call to return")
            compare(choice.model.map(m => m.section).join("|"), "Mail|Calls", "under the same groups")
            choice.activated(0)
            compare(calls("ruleFromPreset").map(c => c.id).join(","), "payment-refused-task")
            compare(form.step, "rule")
            form.close()
            compare(past(tab, []).join("; "), "", "nothing past 412 points")
        }
            // Rows chosen further down: the bar keeps to the top of the page's view, in reach, and goes
        // back to its place when the page is scrolled up again.
        function test_the_bar_stays_in_reach() {
            mouseClick(find(tab.line("r1"), "ruleChoose"))
            verify(find(tab, "rulesChosenPlace").visible)
            const back = find(tab, "rulesChosenBack")
            flick.contentY = 0
            waitForRendering(tab)
            compare(back.y, 0, "in its place")
            const place = find(tab, "rulesChosenPlace")
            flick.contentY = place.mapToItem(flick.contentItem, 0, 0).y + 120
            waitForRendering(tab)
            tryVerify(() => Math.abs(back.mapToItem(flick, 0, 0).y) < 1, 2000, "at the top of the view: " + back.mapToItem(flick, 0, 0).y)
            flick.contentY = 0
            waitForRendering(tab)
            tryVerify(() => back.y === 0)
            tab.chooseNone()
        }

        // Every control the Rules page shows says what it is to a screen reader (NameCheck.qml;
        // accessibility pass 1, December 2026).
        function test_every_control_named() {
            const page = createTemporaryObject(rulesPageComponent, root)
            verify(page !== null)
            wait(0)
            compare(names.unnamed(page), [])
        }
    }

    NameCheck {
        id: names
    }
}
