// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ AI agents (AgentsTab.qml in ParametersPage.qml; the core's
// `settings::agents_rows`), on a stand-in for Sioul with the words Sioul
// really shows, in English and French, at 1200 points and at a phone's 360:
// every permission the core gives is a word of the page, under what agents do
// with it (read and change, read only, kept), one the page does not know
// among the special permissions; a word pressed says its sentence and its
// choices, a choice made is saved as the core takes it, and the word goes
// under its heading with the keyboard; the lists of projects, people and
// clients, counted in a word, each choice saved by its own key; agents off,
// said; nothing past the page's edge, in larger letters too. Made-up data.
// Run by tools/qml-test.sh. qml-test: styled

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1600
    height: 1400

    // Where the two pictures of the page are saved; "" for none.
    readonly property string pictures: ""

    Theme {
        id: computerTheme
    }
    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    // A catalog's simple messages: `key = value`.
    function catalog(lang) {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + lang + "/sioul.ftl"), false)
        file.send()
        const words = {}
        for (const line of file.responseText.split("\n")) {
            const said = /^([a-z0-9][a-z0-9-]*) = ?(.*)$/.exec(line)
            if (said)
                words[said[1]] = said[2]
        }
        return words
    }
    readonly property var catalogs: ({ en: root.catalog("en"), fr: root.catalog("fr") })

    QtObject {
        id: mock

        property string language: "en"
        readonly property bool telephony: false
        readonly property string deviceKind: "computer"
        property string features: ""
        // What the rows saved: [key, shown, value], as `changeSetting` was asked.
        property var saved: []
        readonly property var types: ["mail", "tasks", "agenda", "contacts", "people", "projects", "notes", "bookmarks", "sites", "time", "money", "invoices", "clients", "papers", "letters", "contracts", "supplies", "texts", "phone", "rules", "settings", "spam"]
        readonly property var written: ["tasks", "notes", "agenda", "bookmarks"]
        readonly property var readOnly: ["mail", "contacts", "projects", "papers", "time", "supplies", "rules"]
        // What is open among the switches, the others closed.
        property var open: ["features.ai", "mcp.outside_projects", "mcp.ring"]
        property bool tied: true
        // A switch of a later core, which this page does not know.
        property bool later: false
        property bool callsChosen: false

        function text(key) {
            return root.catalogs[mock.language][key] || key
        }
        function textArgs(key, args) {
            let said = mock.text(key)
            const given = JSON.parse(args)
            for (const name of Object.keys(given))
                said = said.replace("{ $" + name + " }", given[name])
            return said
        }
        function textWith(key, name, value) {
            return mock.textArgs(key, JSON.stringify({ [name]: value }))
        }
        function textCounted(key, n) {
            return key === "set-ai-special-others" ? (mock.language === "fr" ? n + " autres sont désactivées :" : n + " others are off:") : mock.text(key)
        }
        // The section's rows as the core makes them (`settings::agents_rows`), in their order.
        function settings(view) {
            const has = key => root.catalogs[mock.language][key] !== undefined
            const row = (key, id, kind, value) => ({ key: key, section: "ai", group: "", kind: kind, label: mock.text("set-" + id), help: has("set-" + id + "-help") ? mock.text("set-" + id + "-help") : "", line: has("set-" + id + "-printed") ? mock.text("set-" + id + "-printed") : "", value: value })
            const both = (off, on) => [{ value: false, label: mock.text(off) }, { value: true, label: mock.text(on) }]
            const sw = (key, id, words, choices) => Object.assign(row(key, id, "bool", mock.open.indexOf(key) >= 0), { rows: both(words[0], words[1]), choices: both(choices[0], choices[1]) })
            const kept = ["set-ai-reach-off", "set-ai-open"]
            const thing = ["set-ai-reach-off", "set-ai-reach-write"]
            const special = (key, id) => sw(key, id, ["set-" + id, "set-" + id], ["set-ai-off", "set-ai-on"])
            const list = (key, id, names, states) => Object.assign(row(key, id, "radios", names.map(n => n[0] + ":" + n[2])), { rows: names.map(n => ({ value: n[0], label: n[1] })), choices: states.map(s => ({ value: s[0], label: mock.text(s[1]) })) })
            const open = [["closed", "set-ai-kept"], ["open", "set-ai-open"]]
            const note = id => Object.assign(row("note." + id, id, "note", ""), { help: "" })
            const reach = list("mcp.reach", "ai-reach", mock.types.map(t => [t, has("set-ai-word-" + t) ? mock.text("set-ai-word-" + t) : mock.text("set-ai-type-" + t), mock.written.indexOf(t) >= 0 ? "write" : mock.readOnly.indexOf(t) >= 0 ? "read" : "off"]), [["off", "set-ai-reach-off"], ["read", "set-ai-reach-read"], ["write", "set-ai-reach-write"]])
            const rows = [
                Object.assign(note("ai-agents-note"), { line: mock.text("set-ai-agents-printed") }),
                sw("features.ai", "ai-general", ["set-ai-off", "set-ai-on"], ["set-ai-off", "set-ai-on"]),
                Object.assign(row("connect.claude-code", "ai-connect-code", "copy", "claude mcp add --scope user sioul -- sioul mcp")),
                reach,
                Object.assign(sw("mcp.calls", "ai-calls", ["set-ai-calls", "set-ai-calls"], thing), { line: mock.callsChosen ? "" : mock.text("set-ai-calls-follow") }),
                sw("agents.own_health", "ai-own-health", ["set-ai-word-own-health", "set-ai-word-own-health"], thing),
                list("project", "ai-projects", [["taxes.ai", "Taxes", "open"], ["flat.ai", "The flat, its lease and the long repairs of its roof", "closed"], ["fair.ai", "The craft fair", "open"], ["garden.ai", "Garden", "open"], ["choir.ai", "Choir", "closed"], ["boat.ai", "Boat", "closed"], ["attic.ai", "Attic", "closed"], ["trip.ai", "Trip", "closed"]], open),
                list("person", "ai-people", [["p1", "Iris", "closed"], ["p2", "Tom", "closed"], ["p3", "Noa", "closed"], ["p4", "Sam", "closed"]], open.concat([["health", "set-ai-open-health"]])),
                list("client", "ai-clients", [["c1", "The cooperative", "open"], ["c2", "The workshop", "open"]], open),
                row("clients.protect.keep_tied", "ai-clients-tied", "bool", mock.tied),
                sw("clients.protect.agents_files", "ai-clients-files", ["set-ai-word-files-off", "set-ai-word-files-on"], thing),
                sw("mcp.outside_projects", "mcp-outside-projects", ["set-ai-word-outside-off", "set-ai-word-outside-on"], kept),
                sw("mcp.open_unsaid", "ai-open-unsaid", ["set-ai-word-unsaid-off", "set-ai-word-unsaid-on"], kept),
                special("mcp.rules_on", "ai-rules-on"),
                special("mcp.autoreplies", "ai-autoreplies"),
                special("mcp.unsubscribe", "ai-unsubscribe"),
                special("mcp.ring", "ai-ring"),
                special("mcp.share_availability", "ai-share-availability"),
                special("mcp.purge_trash", "ai-purge-trash"),
                special("mcp.whereabouts", "ai-whereabouts"),
                sw("mcp.show_codes", "ai-codes", ["set-ai-word-codes-off", "set-ai-word-codes-on"], ["set-ai-hidden", "set-ai-shown"]),
                sw("mcp.show_numbers", "ai-numbers", ["set-ai-word-numbers-off", "set-ai-word-numbers-on"], ["set-ai-hidden", "set-ai-shown"]),
                Object.assign(note("ai-limits"), { line: mock.text("set-ai-limits-printed") })
            ]
            if (mock.later)
                rows.push({ key: "mcp.later", section: "ai", group: "", kind: "bool", label: "Something later", help: "", value: false })
            return JSON.stringify(rows)
        }
        function setSetting(key, value) {
            mock.saved = mock.saved.concat([[key, null, JSON.parse(value)]])
            return ""
        }
        function changeSetting(key, shown, value) {
            mock.saved = mock.saved.concat([[key, JSON.parse(shown), JSON.parse(value)]])
            return ""
        }
        function devices() {
            return JSON.stringify({ on: false, why: "", stays: "", rows: [] })
        }
        function copyText(text) {
            return true
        }
    }

    Rectangle {
        id: computer

        width: 1200
        height: root.height
        color: computerTheme.background

        Control {
            id: computerFont

            anchors.fill: parent
            contentItem: ParametersPage {
                id: wide

                sioul: mock
                theme: computerTheme
            }
        }
    }
    Rectangle {
        id: phone

        x: computer.width + 20
        width: 360
        height: root.height
        color: phoneTheme.background

        Control {
            id: phoneFont

            anchors.fill: parent
            contentItem: ParametersPage {
                id: narrow

                sioul: mock
                theme: phoneTheme
            }
        }
    }

    TestCase {
        name: "AgentsPage"
        when: windowShown

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                walk(children[i], test, found)
            return found
        }
        function named(item, name) {
            return walk(item, i => i.objectName === name && i.visible, [])
        }
        function one(item, name) {
            tryVerify(() => named(item, name).length === 1, 3000, name)
            return named(item, name)[0]
        }
        function tabOf(page) {
            tryVerify(() => walk(page, i => i.openWord !== undefined && i.visible, []).length === 1, 3000, "the tab")
            return walk(page, i => i.openWord !== undefined && i.visible, [])[0]
        }
        // The pop-up's own items: it is drawn over the window, one page's at a time.
        function shownPopup() {
            const over = root.Window.window.Overlay.overlay
            return walk(over, i => i.objectName === "agentWordTitle" || i.objectName.startsWith("agentList:"), []).filter(i => i.visible)
        }
        function choice(value) {
            const over = root.Window.window.Overlay.overlay
            return one(over, "agentChoice:" + value)
        }
        // Once it no longer moves, its choices laid out.
        function settle(item) {
            let before = ""
            tryVerify(() => {
                const p = item.mapToItem(root, 0, 0)
                const now = p.x + "," + p.y + "," + item.width
                const still = now === before && item.width > 0
                before = now
                return still
            }, 3000, "laid out")
        }
        // The heading a word stands under: the last one above it in the tab's order.
        function headingOf(page, key) {
            let last = ""
            let found = ""
            walk(tabOf(page), i => {
                if (i.visible && i.Accessible.role === Accessible.Heading)
                    last = i.text
                if (i.visible && i.objectName === "setting:" + key)
                    found = last
                return false
            }, [])
            return found
        }
        function press(page, key) {
            const word = one(page, "setting:" + key)
            settle(word)
            word.click()
            tryVerify(() => shownPopup().length > 0, 3000, "its choices")
        }
        function closePopup() {
            keyClick(Qt.Key_Escape)
            tryVerify(() => shownPopup().length === 0)
        }
        function show(language) {
            mock.language = language
            mock.saved = []
            for (const page of [wide, narrow]) {
                page.pendingSettings.values = ({})
                page.pendingSettings.counts = ({})
                page.pendingSettings.written = []
                page.reload(true)
                page.open("ai")
            }
            const said = mock.text("set-ai-reach-write")
            tryVerify(() => walk(wide, i => i.visible && i.text === said, []).length > 0 && walk(narrow, i => i.visible && i.text === said, []).length > 0, 3000, "in " + language)
        }

        function init() {
            mock.open = ["features.ai", "mcp.outside_projects", "mcp.ring"]
            mock.tied = true
            mock.later = false
            mock.callsChosen = false
            computerFont.font.pixelSize = 14
            phoneFont.font.pixelSize = 14
            show("en")
        }

        // Every permission the core gives is on the page, read where it stands, one unknown to the
        // page too; nothing past the page's edge, in either language, in large letters too.
        function test_every_permission_is_a_word_data() {
            return [{ tag: "en", language: "en", size: 14 }, { tag: "fr", language: "fr", size: 14 }, { tag: "large en", language: "en", size: 24 }, { tag: "large fr", language: "fr", size: 24 }]
        }
        function test_every_permission_is_a_word(data) {
            mock.later = true
            computerFont.font.pixelSize = data.size
            phoneFont.font.pixelSize = data.size
            show(data.language)
            for (const page of [wide, narrow]) {
                for (const row of JSON.parse(mock.settings("parameters"))) {
                    if (row.kind === "note" || row.key === "clients.protect.keep_tied")
                        continue
                    if (row.key === "mcp.reach") {
                        for (const type of row.rows)
                            compare(one(page, "setting:mcp.reach." + type.value).text, type.label)
                        continue
                    }
                    const word = one(page, "setting:" + row.key)
                    verify(row.kind === "copy" || (word.text !== "" && word.text.indexOf("set-") < 0), row.key + ": " + word.text)
                }
                compare(headingOf(page, "mcp.later"), mock.text("set-ai-special-group"), "one this page does not know")
                const edge = page.width
                tryVerify(() => walk(tabOf(page), i => i.visible && i.width > 0 && i.text !== undefined, []).every(i => i.mapToItem(page, i.width, 0).x <= edge + 0.5), 3000, "nothing past " + edge)
                // A word's own line is not cut: its frame holds it.
                verify(walk(tabOf(page), i => i.visible && i.reach !== undefined && i.said !== undefined, []).every(i => i.contentItem.contentHeight <= i.contentItem.height + 0.5 && i.contentItem.contentWidth <= i.contentItem.width + 0.5), "each word whole")
            }
        }

        // Each word under what agents do with it, the headings in their order.
        function test_each_word_under_its_heading() {
            for (const language of ["en", "fr"]) {
                show(language)
                for (const page of [wide, narrow]) {
                    const headings = walk(tabOf(page), i => i.visible && i.Accessible.role === Accessible.Heading, []).map(h => h.text).join(" | ")
                    compare(headings, ["set-ai-reach-group", "set-ai-reach-write", "set-ai-reach-read", "set-ai-reach-off", "set-ai-where-group", "set-ai-special-group", "set-ai-protect-group", "set-ai-connect-group"].map(k => mock.text(k)).join(" | "))
                    for (const t of mock.types)
                        compare(headingOf(page, "mcp.reach." + t), mock.text(mock.written.indexOf(t) >= 0 ? "set-ai-reach-write" : mock.readOnly.indexOf(t) >= 0 ? "set-ai-reach-read" : "set-ai-reach-off"), t)
                    compare(headingOf(page, "mcp.calls"), mock.text("set-ai-reach-off"))
                    compare(headingOf(page, "agents.own_health"), mock.text("set-ai-reach-off"))
                    compare(headingOf(page, "mcp.whereabouts"), mock.text("set-ai-special-group"))
                    compare(headingOf(page, "mcp.show_codes"), mock.text("set-ai-protect-group"))
                }
            }
            show("en")
            compare(one(wide, "setting:project").text, "Projects: 3 open of 8")
            compare(one(wide, "setting:person").text, "Household: 0 open of 4")
            compare(one(wide, "setting:client").text, "Clients: all kept")
            compare(one(wide, "setting:mcp.outside_projects").text, "In no project: open")
            compare(one(wide, "setting:mcp.show_codes").text, "Codes hidden")
            compare(one(wide, "agentsOthers").text, "6 others are off:")
            compare(one(wide, "setting:mcp.reach.tasks").Accessible.name, "Tasks, Read and change")
            compare(one(wide, "setting:mcp.whereabouts").Accessible.name, "Where you are, Off")
            mock.tied = false
            show("en")
            compare(one(wide, "setting:client").text, "Clients: 2 open of 2")
        }

        // A word pressed says its whole name, its sentence and its choices, the one it has ticked;
        // the same again is written too where it followed something else; another is saved as the core takes it, and the word stands
        // under its new heading at once.
        function test_a_word_is_changed_where_it_is_read() {
            for (const page of [wide, narrow]) {
                mock.saved = []
                press(page, "mcp.reach.settings")
                const over = root.Window.window.Overlay.overlay
                compare(one(over, "agentWordTitle").text, mock.text("set-ai-type-settings"))
                compare(one(over, "agentWordHelp").text, mock.text("set-ai-reach-help"))
                verify(walk(over, i => i.visible && i.text === mock.text("set-ai-settings-note"), []).length === 1, "what the settings open besides")
                verify(choice("off").checked && !choice("read").checked && !choice("write").checked)
                choice("off").click()
                tryVerify(() => shownPopup().length === 0)
                compare([mock.saved.length, mock.saved[0][0], mock.saved[0][2]], [1, "mcp.reach.settings", "off"], "chosen by hand, it no longer follows what is not set")
                mock.saved = []
                press(page, "mcp.reach.settings")
                choice("read").click()
                tryVerify(() => shownPopup().length === 0)
                compare(mock.saved.length, 1)
                compare([mock.saved[0][0], mock.saved[0][2]], ["mcp.reach.settings", "read"])
                verify(mock.saved[0][1].indexOf("settings:off") >= 0, "over the grid it showed")
                tryVerify(() => headingOf(page, "mcp.reach.settings") === mock.text("set-ai-reach-read"), 3000, "under Read only now")
                // A switch: what it opens said first, then opened.
                mock.saved = []
                press(page, "mcp.show_codes")
                compare(one(over, "agentWordHelp").text, mock.text("set-ai-codes-help"))
                verify(choice("false").checked)
                choice("false").click()
                tryVerify(() => shownPopup().length === 0)
                compare(mock.saved.length, 0, "the choice it had, which follows nothing")
                press(page, "mcp.show_codes")
                choice("true").click()
                tryVerify(() => one(page, "setting:mcp.show_codes").text === mock.text("set-ai-word-codes-on"))
                compare(mock.saved, [["mcp.show_codes", false, true]])
                mock.saved = []
                press(page, "mcp.whereabouts")
                choice("true").click()
                tryVerify(() => one(page, "agentsOthers").text === "5 others are off:")
                compare(mock.saved, [["mcp.whereabouts", false, true]])
            }
        }

        // What is said before the choices is read with the one that has the keyboard; the texts say
        // that the calls open with them, until the calls are chosen.
        function test_the_sentence_is_read_before_the_choice() {
            const over = root.Window.window.Overlay.overlay
            press(wide, "mcp.show_codes")
            tryVerify(() => choice("false").activeFocus)
            verify(choice("false").Accessible.description.indexOf(mock.text("set-ai-codes-help")) >= 0, choice("false").Accessible.description)
            closePopup()
            press(wide, "mcp.reach.settings")
            verify(choice("off").Accessible.description.indexOf(mock.text("set-ai-settings-note")) >= 0)
            closePopup()
            press(wide, "mcp.reach.texts")
            compare(one(over, "agentWordNote").text, mock.text("set-ai-calls-follow"))
            closePopup()
            mock.callsChosen = true
            show("en")
            press(wide, "mcp.reach.texts")
            compare(named(over, "agentWordNote").length, 0)
            closePopup()
        }

        // In large letters the pop-up is taller than the window: what has the keyboard is in view.
        function test_the_keyboard_is_always_in_view() {
            const over = root.Window.window.Overlay.overlay
            const popup = walk(narrow, i => i.openWord !== undefined, [])[0].popupItem
            const size = popup.font.pixelSize
            popup.font.pixelSize = 60
            press(narrow, "mcp.show_numbers")
            const inView = item => {
                const at = item.mapToItem(popup.contentItem, 0, 0).y
                return item.activeFocus && at >= -0.5 && at + item.height <= popup.contentItem.height + 0.5
            }
            tryVerify(() => popup.contentItem.contentHeight > popup.contentItem.height + 10, 3000, "taller than its room")
            tryVerify(() => inView(choice("false")), 3000, "the choice it has")
            keyClick(Qt.Key_Tab)
            tryVerify(() => inView(choice("true")), 3000, "the next one")
            closePopup()
            popup.font.pixelSize = size
        }

        // A list taller than its room, scrolled: a press that slips by a point is made where it was.
        function test_a_press_in_a_scrolled_list_moves_nothing() {
            const over = root.Window.window.Overlay.overlay
            const popup = walk(narrow, i => i.openWord !== undefined, [])[0].popupItem
            const size = popup.font.pixelSize
            popup.font.pixelSize = 40
            mock.saved = []
            press(narrow, "project")
            const list = popup.contentItem
            tryVerify(() => list.contentHeight > list.height + 60, 3000, "taller than its room")
            compare(list.contentY, 0)
            wait(50)
            list.contentY = Math.min(list.contentHeight - list.height, 200)
            const inside = i => { const y = i.mapToItem(list, 0, 0).y; return y >= 0 && y + i.height <= list.height }
            const row = walk(over, i => i.visible && i.checked === false && i.Accessible.name !== "" && inside(i), [])[0]
            verify(row)
            const was = list.contentY
            mousePress(row, row.width / 2, row.height / 2)
            mouseMove(row, row.width / 2, row.height / 2 + 1)
            compare(list.contentY, was)
            mouseRelease(row, row.width / 2, row.height / 2 + 1)
            compare(mock.saved.length, 1)
            closePopup()
            popup.font.pixelSize = size
        }

        // Its word made again elsewhere by another change: the pop-up is by it still.
        function test_a_word_moved_by_another_change() {
            press(wide, "mcp.ring")
            mock.open = ["features.ai", "mcp.outside_projects"]
            wide.reload(true)
            tryVerify(() => one(wide, "agentsOthers").text === mock.text("set-ai-special-none"))
            const popup = tabOf(wide).popupItem
            tryVerify(() => popup.opener !== null && popup.opener === one(wide, "setting:mcp.ring"), 3000, "by its word")
            verify(popup.opened && choice("false").checked)
            closePopup()
        }

        // The lists: each project, person and client by its own key, where its word is pressed.
        function test_the_lists_are_changed_where_they_are_counted() {
            const over = root.Window.window.Overlay.overlay
            const radio = name => {
                tryVerify(() => walk(over, i => i.visible && i.checked !== undefined && i.Accessible.name === name, []).length === 1, 3000, name)
                return walk(over, i => i.visible && i.checked !== undefined && i.Accessible.name === name, [])[0]
            }
            for (const page of [wide, narrow]) {
                mock.saved = []
                press(page, "project")
                radio("The flat, its lease and the long repairs of its roof, Open").click()
                compare(one(page, "setting:project").text, "Projects: 4 open of 8")
                closePopup()
                press(page, "person")
                radio("Iris, Open, their health too").click()
                compare(one(page, "setting:person").text, "Household: 1 open of 4, 1 with health")
                closePopup()
                press(page, "client")
                one(over, "agentList:clients.protect.keep_tied")
                radio("The workshop, Kept").click()
                closePopup()
                compare(mock.saved.map(s => s[0] + "=" + s[2]), ["project.flat.ai=open", "person.p1=health", "client.c2=closed"])
            }
        }

        // The keyboard alone: Return opens a word, the choice it has under the focus; Escape gives
        // the word back; a choice made, the focus is on the word under its new heading.
        function test_the_keyboard_goes_with_the_word() {
            const word = one(wide, "setting:mcp.reach.tasks")
            settle(word)
            word.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            tryVerify(() => choice("write").activeFocus, 3000, "the choice it has")
            keyClick(Qt.Key_Escape)
            tryVerify(() => shownPopup().length === 0)
            tryVerify(() => one(wide, "setting:mcp.reach.tasks").activeFocus, 3000, "back on the word")
            keyClick(Qt.Key_Space)
            tryVerify(() => choice("write").activeFocus)
            keyClick(Qt.Key_Tab)
            verify(choice("read").activeFocus)
            keyClick(Qt.Key_Space)
            tryVerify(() => shownPopup().length === 0)
            tryVerify(() => one(wide, "setting:mcp.reach.tasks").activeFocus, 3000, "the focus went with it")
            compare(headingOf(wide, "mcp.reach.tasks"), mock.text("set-ai-reach-read"))
            verify(one(wide, "setting:mcp.reach.tasks").visualFocus, "with its ring")
        }

        // Agents off: said, no word tinted as if it were open; turned on and off by its own button.
        function test_agents_off_is_said() {
            one(wide, "setting:features.ai").click()
            compare(mock.saved, [["features.ai", true, false]])
            tryCompare(one(wide, "agentsPress"), "text", mock.text("set-ai-all-off"))
            compare(one(wide, "setting:features.ai").text, "Off")
            verify(walk(tabOf(wide), i => i.visible && i.reach !== undefined && i.said !== undefined, []).every(i => i.reach !== "write" && i.reach !== "read"))
        }

        // A project's or a person's page leads here: their list opens.
        function test_a_link_opens_its_list() {
            for (const asked of [["person", "person"], ["clients.protect.keep_tied", "client"]]) {
                wide.showSetting(asked[0])
                tryVerify(() => shownPopup().some(i => i.objectName === "agentList:" + asked[1]), 3000)
                closePopup()
            }
        }

        function test_pictures() {
            if (root.pictures === "")
                return
            wait(300)
            // Twice as many points each way, as the drawings are.
            let left = 2
            computer.grabToImage(shot => { shot.saveToFile(root.pictures + "/computer.png"); left-- }, Qt.size(2 * computer.width, 2 * computer.height))
            phone.grabToImage(shot => { shot.saveToFile(root.pictures + "/phone.png"); left-- }, Qt.size(2 * phone.width, 2 * phone.height))
            tryVerify(() => left === 0, 5000, "the pictures")
        }
    }
}
