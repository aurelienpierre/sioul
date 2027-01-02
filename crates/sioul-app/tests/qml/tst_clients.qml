// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Clients (docs/clients.md, "The view"): the page (ClientsPage.qml) on a
// stand-in for Sioul, at a phone's width and at a computer's: today's and
// tomorrow's appointments, every client and the archived folded, one search
// that opens the record holding the words; a client's page (ClientFile.qml),
// its one inviting line while nothing is kept, its records, notes and
// attachments; a session written from its appointment, only what was typed
// sent; a refusal that keeps what was typed; what is asked before erasing.
// Every person here is invented. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 1100
    height: 891

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal clientsChanged
        signal settingWritten(string key, string problem)

        property var calls: []
        property string word: ""
        property string refuses: ""
        // What an act that is refused wrote all the same, "" nothing.
        property string wrote: "c-1"
        // What the page's answer says otherwise, and the found note's folder.
        property var pageMore: ({})
        property string freed: ""
        property string noteFolder: ""
        property bool counts: true
        property var kept: []
        property bool used: true
        property string status: ""
        // The templates « Folders and records… » shows, changed by its acts as Sioul changes them.
        property var made: ({})
        // A record's fields, when a test gives its own; what its form and the page of its client say besides.
        property var rowFields: null
        property var rowMore: ({})
        property var fileMore: ({})
        // The version a record has now, when a test changes it while its form is open; "" for any.
        property string rowNow: ""
        // An act answered only when the test says so (`waiting`, each a call).
        property bool slow: false
        property var waiting: []
        // What the files chosen became in the client's file.
        property var attached: []
        property bool noteHealth: false
        property string noteText: "Agreed.\n"
        property string today: "2026-12-30"
        // The settings of the clients, by key, and the ones written.
        property var settingsNow: ({})
        property var written: []

        // What a field of each type can become (`FieldDef::becomes`).
        readonly property var can: ({ line: ["line", "number"], number: ["line", "number"], choice: ["choice", "choices"], choices: ["choice", "choices"] })

        function field(id, name, type, more) {
            const words = { line: "A line", number: "A number", choice: "One choice", choices: "Several choices", supply: "A supply" }
            return Object.assign({ id: id, name: name, type: type, type_words: words[type], unit: "", shown: false, types: mock.can[type] || [type], keeps: [type].concat(type === "choice" ? ["choices"] : []), removed: false, choices: [] }, more)
        }
        function kinds() {
            const skin = mock.field("skin", "How the skin reacted to it", "choices", { choices: [{ id: "oily", name: "Oily", removed: false }, { id: "dry", name: "Dry", removed: true }, { id: "calm", name: "Calm", removed: false }] })
            return [{ id: "treatment", name: "Treatment", removed: false, appointments: true, "default": true, fields: [mock.field("services", "Services", "line"), mock.field("time", "Time spent", "number", { unit: "min", shown: true }), skin, mock.field("used", "Used", "supply")] }, { id: "visit", name: "Visit", removed: false, appointments: true, "default": false, fields: [] }]
        }
        function moved(list, id, up) {
            const at = list.findIndex(one => one.id === id)
            const one = list.splice(at, 1)[0]
            list.splice(up ? at - 1 : at + 1, 0, one)
        }
        function evolve(asked) {
            const kinds = JSON.parse(JSON.stringify(mock.made.kinds))
            const kind = kinds.find(k => k.id === (asked["in"] || asked.id))
            const field = kind && asked["in"] ? kind.fields.find(f => f.id === asked.id) : null
            if (asked.does === "health") {
                const folders = mock.made.folders.map(f => asked.what === "folder" && f.id === asked.id ? Object.assign({}, f, { health: asked.on }) : asked.what === "folder" && f.parent === asked.id ? Object.assign({}, f, { by: asked.on }) : f)
                if (asked.what !== "folder")
                    (field || kind).health = asked.on
                mock.made = Object.assign({}, mock.made, { folders: folders, kinds: kinds })
                return
            }
            if (asked.does === "move")
                mock.moved(field ? kind.fields : kinds, asked.id, asked.up)
            else if (asked.does === "default")
                kinds.forEach(k => k["default"] = k.id === asked.id)
            else if (asked.does === "type")
                Object.assign(field, { type: asked.type, types: mock.can[asked.type], keeps: [asked.type] })
            else if (asked.does === "unit" || asked.does === "shown")
                field[asked.does] = asked.does === "unit" ? asked.unit : asked.on
            else if (asked.what === "choice" && asked.choice)
                Object.assign(field.choices.find(c => c.id === asked.choice), asked.does === "rename" ? { name: asked.name } : { removed: asked.does === "remove" })
            mock.made = Object.assign({}, mock.made, { kinds: kinds })
        }

        function visit(more) {
            return Object.assign({ client: "c-1", name: "Marie Exemple", offered: false, title: "Skin care", time: "14:00", start: 1000, key: "k", uri: "sioul:event/e-1", rid: "20260310T140000", tomorrow: false, row: "" }, more)
        }
        function page() {
            return Object.assign({ state: "open", problem: "", word: mock.word, counts: mock.counts, visits: [mock.visit({}), mock.visit({ client: "c-2", name: "Paul Exemple", offered: true, tomorrow: true, uri: "sioul:event/e-2" })], clients: [{ id: "c-1", name: "Marie Exemple", line: "Last on 3 November" }, { id: "c-2", name: "Paul Exemple", line: "" }, { id: "profile:shop", name: "The Shop", line: "", card: true }], archived: [{ id: "c-3", name: "Old Exemple", line: "" }] }, mock.pageMore)
        }
        function file(id) {
            const blank = { id: id, uri: "sioul:client/" + id, name: id === "c-1" ? "Marie Exemple" : "Paul Exemple", archived: false, line: "Client since March 2025", cards: [{ uid: "u", name: "Marie Exemple", line: "marie@example.org", key: "card" }], billing: ["Marie Exemple", "1 rue Exemple"], session: null, session_kind: "treatment", session_name: "Treatment", freed: mock.freed, tied: [{ title: "Invoice 12", detail: "", date: "3 November", when: 5, kind: "invoice", uri: "sioul:invoice/12", key: "12" }], used: false, elsewhere: false, description: "", description_generation: "", databases: [{ id: "treatment", name: "Treatment", adds: true, rows: [] }], folders: [{ id: "", name: "", parent: "", says: "", notes: [], files: [] }, { id: "consents", name: "Consents", parent: "", says: "", notes: [], files: [] }], history: [], damaged: 0 }
            if (id !== "c-1" || !mock.used)
                return blank
            return Object.assign(blank, mock.fileMore, { used: true, session: mock.visit({}), description: "Prefers mornings.", description_generation: "18446744073709551612", databases: [{ id: "treatment", name: "Treatment", adds: true, rows: [{ id: "r-1", kind: "treatment", day: "3 November", line: "Peeling · 45.00" }] }], folders: mock.fileMore.folders || [{ id: "", name: "", parent: "", says: "", notes: [{ id: "n-1", title: "First visit", day: "3 November", health: false }], files: [] }, { id: "consents", name: "Consents", parent: "", says: "", notes: [], files: [{ id: "f-1", name: "consent.pdf", line: "PDF", health: false }] }], history: [{ when: 5, date: "3 November", kind: "row", title: "Treatment", detail: "Peeling", uri: "", key: "treatment/r-1", coming: false }] })
        }
        function row(asked) {
            const there = asked.id !== ""
            return Object.assign({ client: asked.client, client_name: "Marie Exemple", id: asked.id, kind: "treatment", kind_name: "Treatment", day: asked.id === "r-2" ? "2026-10-06" : there ? "2026-11-03" : mock.today, time: asked.start > 0 ? "14:00" : "", day_words: "", health: false, read_only: asked.id === "r-new", fields: mock.rowFields || [{ id: "services", name: "Services", type: "line", unit: "", value: there ? "Peeling" : null, words: there ? "Peeling" : "", says: "", choices: [] }, { id: "price", name: "Price", type: "amount", unit: "€", value: null, words: "", says: "", choices: [] }, { id: "said", name: "What was said", type: "text", unit: "", value: null, words: "", says: "", choices: [] }, { id: "skin", name: "Skin", type: "choice", unit: "", value: there ? ["dry"] : null, words: "", says: "", choices: [{ id: "dry", name: "Dry" }, { id: "oily", name: "Oily" }] }, { id: "areas", name: "Areas", type: "choices", unit: "", value: null, words: "", says: "", choices: [{ id: "face", name: "Face" }, { id: "hands", name: "Hands" }] }, { id: "photo", name: "Photo", type: "yes-no", unit: "", value: null, words: "", says: "", choices: [] }, { id: "used", name: "Used", type: "supply", unit: "", value: null, words: "2 gloves", says: "", choices: [] }], ties: [] }, mock.rowMore)
        }
        function answerOf(kind, asked) {
            if (kind === "clients-view")
                return mock.page()
            if (kind === "client-file")
                return mock.file(asked.id)
            if (kind === "client-row")
                return mock.row(asked)
            if (kind === "client-note")
                return { client: asked.client, id: asked.id, title: "First visit", text: mock.noteText, folder: mock.noteFolder, health: mock.noteHealth, generation: "7" }
            if (kind === "clients-search")
                return { words: asked.words, found: asked.words === "nothing" ? [] : asked.words === "agreed" ? [{ client: "c-1", name: "Marie Exemple", place: "A note", line: "Agreed.", opens: "note", kind: "", id: "n-1" }] : [{ client: "c-1", name: "Marie Exemple", place: "Treatment of 3 November", line: "Peeling", opens: "row", kind: "treatment", id: "r-1" }], damaged: 0, problem: "" }
            if (kind === "clients-count-form")
                return { kinds: [{ id: "treatment", name: "Treatment", fields: [{ id: "price", name: "Price", type: "amount", unit: "€", choices: [] }, { id: "skin", name: "Skin", type: "choice", unit: "", choices: [{ id: "dry", name: "Dry" }, { id: "calm", name: "Calm" }] }, { id: "photo", name: "Photo", type: "attachment", unit: "", choices: [] }, { id: "used", name: "Used", type: "supply", unit: "", choices: [] }] }, { id: "visit", name: "Visit", fields: [] }], kept: mock.kept, problem: "" }
            if (kind === "clients-count")
                return { lines: asked.question.by === "month" ? [{ key: "2026-11", name: "November 2026", words: "1", part: 0.5 }, { key: "2026-12", name: "December 2026", words: "2", part: 1 }] : [], total: "3", records: 3, unsaid: asked.question.measure === "sum" ? 1 : 0, damaged: 0, problem: "" }
            if (kind === "clients-count-behind")
                return { rows: [{ client: "c-1", name: "Marie Exemple", kind: "treatment", id: "r-1", line: "3 November · " + asked.key }], problem: "" }
            if (kind === "clients-templates")
                return Object.assign({ tied_kept: mock.settingsNow["clients.protect.keep_tied"] === true, stays_here: mock.settingsNow.here === true }, mock.made)
            if (kind === "settings-clients")
                return JSON.parse(mock.settings("clients"))
            return {}
        }
        // As asked.rs: the answer last made for the same question at once, then the new one, said
        // when it changed, or whatever it is.
        property var answers: ({})
        function asked(kind, args, said) {
            const key = kind + " " + args
            const kept = mock.answers[key] || ""
            Qt.callLater(() => {
                const answer = JSON.stringify(mock.answerOf(kind, JSON.parse(args || "{}")))
                if (!said && answer === mock.answers[key])
                    return
                mock.answers[key] = answer
                mock.answered(key, answer)
            })
            return kept
        }
        function ask(kind, args) {
            return mock.asked(kind, args, false)
        }
        function askSaid(kind, args) {
            return mock.asked(kind, args, true)
        }
        function clientAct(token, act, json) {
            mock.calls.push({ act: act, args: JSON.parse(json) })
            if (act === "template" && mock.refuses === "")
                mock.evolve(JSON.parse(json))
            // A record changed meanwhile: a mark goes over the version read alone.
            const stale = act === "row" && mock.rowNow !== "" && mock.calls[mock.calls.length - 1].args.generation !== undefined && mock.calls[mock.calls.length - 1].args.generation !== mock.rowNow
            const answer = { kind: "client-file", act: act, id: stale ? "" : mock.wrote, problem: stale ? "Changed elsewhere." : mock.refuses, changed: stale }
            if (act === "attach")
                answer.files = mock.attached
            if (act === "start")
                answer.proposes = ["keep-tied", "stay-here", "keeping"]
            if (act === "erase-asks")
                Object.assign(answer, { name: "Marie Exemple", says: "What goes.\n\nWhat stays." })
            const say = () => mock.thingWritten(token, JSON.stringify(answer))
            if (mock.slow)
                mock.waiting = mock.waiting.concat([say])
            else
                Qt.callLater(say)
        }
        function text(key) {
            return key === "qt-locale" ? "en_GB" : key
        }
        function descriptionHtml(markdown, tickable) {
            return "<p>" + markdown + "</p>"
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        function textArgs(key, args) {
            return key + " " + args
        }
        function textCounted(key, n) {
            return key + " " + n
        }
        function settings(view) {
            const years = (key, label) => ({ key: key, kind: "choice", label: label, help: "", group: "", value: mock.settingsNow[key] || 0, choices: [0, 10, 20].map(n => ({ value: n, label: String(n) })), places: [] })
            return JSON.stringify(view === "clients" ? [years("clients.word", "word"), years("clients.protect.archive_by_itself", "archive"), years("clients.protect.kept_years", "kept")] : [])
        }
        function setSetting(key, value) {
            mock.written = mock.written.concat([[key, JSON.parse(value)]])
            if (mock.refuses === "")
                mock.settingsNow = Object.assign({}, mock.settingsNow, { [key]: JSON.parse(value) })
            Qt.callLater(() => mock.settingWritten(key, mock.refuses))
            return ""
        }
        function setSharePart(part, on) {
            mock.written = mock.written.concat([[part, on]])
            mock.settingsNow = Object.assign({}, mock.settingsNow, { here: !on })
            return ""
        }
    }

    QtObject {
        id: shell

        property bool compact: false
        property var opened: []
        property var billed: []
        readonly property QtObject cardHost: QtObject {
            function startNew(kind, fill) {}
        }
        function openCard(ref) {
            shell.opened.push(ref)
        }
        function openThing(item) {
            shell.opened.push(item)
        }
        function openContact(key) {
            shell.opened.push({ kind: "contact", key: key })
        }
        function makeInvoiceDraft(making) {
            shell.billed.push(making)
        }
        function showNewMenu(item) {}
    }

    Component {
        id: pageComponent

        ClientsPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        name: "Clients"
        when: windowShown

        function init() {
            mock.calls = []
            mock.word = ""
            mock.refuses = ""
            mock.wrote = "c-1"
            mock.pageMore = {}
            mock.freed = ""
            mock.noteFolder = ""
            mock.used = true
            mock.counts = true
            mock.kept = []
            mock.rowFields = null
            mock.rowMore = {}
            mock.fileMore = {}
            mock.rowNow = ""
            mock.slow = false
            mock.waiting = []
            mock.attached = []
            mock.noteHealth = false
            mock.noteText = "Agreed.\n"
            mock.today = "2026-12-30"
            mock.answers = {}
            mock.settingsNow = {}
            mock.written = []
            mock.made = { folders: [{ id: "consents", name: "Consents", parent: "", removed: false }], kinds: mock.kinds(), starts: [{ id: "beauty", name: "Beauty care", about: "Treatments and consents" }], types: [{ id: "line", name: "A line" }, { id: "number", name: "A number" }, { id: "choice", name: "One choice" }, { id: "choices", name: "Several choices" }] }
            shell.opened = []
            shell.billed = []
            shell.compact = false
            root.width = 1100
        }

        function all(item, name, into) {
            const found = into || []
            if (!item)
                return found
            if (item.objectName === name && item.visible)
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], name, found)
            return found
        }
        function one(item, name) {
            tryVerify(() => all(item, name).length > 0, 3000, name + " shows")
            return all(item, name)[0]
        }
        // Pressed once the layout has placed it (a Flow and a scrolled page settle a frame later).
        function tap(item) {
            wait(60)
            mouseClick(item)
        }
        function made() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page !== null, "the page")
            tryVerify(() => page.shown.clients.length === 3, 3000, "its lists came")
            return page
        }
        // What stands over the page (a dialog) hangs from the window's overlay.
        function overlay() {
            return root.Overlay.overlay
        }
        function fields() {
            tryVerify(() => all(overlay(), "clientField").length === 7, 3000, "the form's fields")
            return all(overlay(), "clientField")
        }
        function pressed(name) {
            const buttons = one(overlay(), name)
            tap(buttons)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientSession"))
            fields()
            // The cursor set in the first field as the form opens.
            wait(50)
            compare(FormWalk.typingLost(this, 5, () => [overlay()]), [])
        }

        // An appointment that is over: its session written from its own row's menu, on its day and its
        // time of a repeating one; one written already is said there, and opened.
        function test_a_session_is_written_on_a_past_appointment() {
            const event = (id, when) => ({ title: "Massage " + id, detail: "", date: when, when: 5, kind: "event", uri: "sioul:event/" + id, key: id })
            const time = more => mock.visit(Object.assign({ uri: "sioul:event/week", day: "Monday 16 November", start: 1600, rid: "20261116T090000Z" }, more))
            mock.fileMore = { tied: [event("week", "2 November"), event("done", "3 November"), event("coming", "1 February")], past: { "sioul:event/week": [time({}), time({ day: "Monday 9 November", start: 900, rid: "20261109T090000Z", row: "treatment/r-2" })], "sioul:event/done": [time({ uri: "sioul:event/done", row: "treatment/r-1" })] } }
            for (const width of [1100, 412]) {
                root.width = width
                shell.compact = width < 600
                const page = made()
                page.open("c-1")
                tryVerify(() => all(page, "clientTied").length === 3)
                const lines = all(page, "clientTied")
                verify(lines[1].says.indexOf("clients-session-written") >= 0, "the one written is said")
                verify(lines[0].says.indexOf("clients-session-written") < 0 && lines[2].says.indexOf("clients-session-written") < 0)
                const menus = all(page, "clientTiedMenu")
                compare(menus.length, 2, "nothing for the one to come")
                verify(menus[0].mapToItem(page, menus[0].width, 0).x <= page.width, "in the page at " + width)
                menus[0].forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Space)
                const items = () => all(overlay(), "clientPastSession")
                tryVerify(() => items().length === 2)
                compare(items().map(i => i.text), ["clients-session-write-of: Monday 16 November", "clients-session-open-of: Monday 9 November"])
                tap(items()[0])
                fields()
                keyClick(Qt.Key_M)
                mock.calls = []
                pressed("dialogMain")
                tryVerify(() => mock.calls.length > 0)
                compare([mock.calls[0].args.event, mock.calls[0].args.start, mock.calls[0].args.rid, mock.calls[0].args.id], ["sioul:event/week", 1600, "20261116T090000Z", ""])
                tryVerify(() => all(overlay(), "clientField").length === 0)
                tap(all(page, "clientTiedMenu")[1])
                tryVerify(() => items().length === 1)
                compare(items()[0].text, "clients-session-open")
                tap(items()[0])
                fields()
                compare(one(overlay(), "clientRowDay").date, "2026-11-03", "the record there")
                keyClick(Qt.Key_Escape)
                tryVerify(() => all(overlay(), "clientField").length === 0)
                page.destroy()
                wait(50)
            }
        }

        // A record says its appointment, which opens its event; one no longer there is said alone;
        // what was typed is never lost by leaving for it.
        function test_a_record_says_its_appointment() {
            const page = made()
            page.open("c-1")
            mock.rowMore = { appointment: mock.visit({ title: "Massage", day: "Tuesday 3 November", time: "14:00", start: 1400, key: "e.ics" }) }
            tap(one(page, "clientRecord"))
            fields()
            const line = one(overlay(), "clientRowAppointment")
            compare(line.text, "Tuesday 3 November  ·  14:00  ·  Massage")
            one(overlay(), "clientRowTime").text = "15:00"
            tap(line)
            compare(shell.opened.length, 0)
            compare(all(overlay(), "clientField").length, 7, "the form stays, with what was typed")
            one(overlay(), "clientRowTime").text = ""
            tap(line)
            compare(shell.opened.map(t => [t.kind, t.key, t.start]), [["event", "e.ics", 1400]])
            tryVerify(() => all(overlay(), "clientField").length === 0)
            mock.rowMore = { appointment: mock.visit({ title: "Massage", day: "Tuesday 3 November", time: "", key: "" }) }
            tap(one(page, "clientRecord"))
            fields()
            verify(!one(overlay(), "clientRowAppointment").enabled, "no longer there: nothing to open")
            keyClick(Qt.Key_Escape)
        }

        function test_today_and_tomorrow_first() {
            const page = made()
            compare(all(page, "clientsVisit").length, 2)
            compare(all(page, "clientsVisitTie").length, 1, "only the one a title names is asked")
            tap(all(page, "clientsVisitTie")[0])
            compare(mock.calls[0].act, "tie")
            compare(mock.calls[0].args.client, "c-2")
            compare(mock.calls[0].args.uri, "sioul:event/e-2")
        }

        function test_every_client_and_the_archived_folded() {
            const page = made()
            page.tab = "all"
            compare(all(page, "clientsRow").length, 3)
            const archived = one(page, "clientsArchived")
            verify(!archived.open)
            // A billing profile alone has no file: its side card.
            tap(all(page, "clientsRow")[2])
            compare(shell.opened[0].itemId, "profile:shop")
            compare(page.openId, "")
        }

        function test_your_word_for_them_names_the_page() {
            mock.word = "Patients"
            const page = made()
            compare(page.called, "Patients")
        }

        function test_one_search_opens_the_record_that_holds_the_words() {
            const page = made()
            page.search("peeling")
            const found = one(page, "clientsFound")
            verify(found.Accessible.name.indexOf("Treatment of 3 November") >= 0)
            tap(found)
            compare(page.openId, "c-1")
            compare(all(fields()[0], "clientFieldLine")[0].text, "Peeling")
            page.search("nothing")
            one(page, "clientsNoneFound")
        }

        // « Compter »: a question built from choices, its lines, the records behind one, kept by a name.
        function choose(box, words) {
            const at = box.model.indexOf(words)
            verify(at >= 0, words + " among " + box.model.join(" / "))
            box.currentIndex = at
            box.activated(at)
        }
        function test_a_question_is_built_answered_and_kept() {
            const page = made()
            page.tab = "count"
            const count = one(page, "clientsCount")
            compare(one(page, "countWhole").words, "3")
            compare(all(page, "countLine").length, 0)
            verify(count.groups.some(g => g.by_field === "used") && !count.groups.some(g => g.by_field === "photo"), "a line for each supply, never for each attachment")
            choose(one(page, "countBy"), "clients-count-month")
            tryVerify(() => all(page, "countLine").length === 2, 2000, "a line for each month")
            compare(all(page, "countLine")[1].words, "2")
            choose(one(page, "countWhat"), "Price: clients-count-sum")
            compare(count.question.of, "price")
            one(page, "countUnsaid")
            verify(one(page, "countWhat").model.length === 7, "records, clients, and five of the one amount")
            tap(one(page, "countWhereAdd"))
            compare(count.question.where.length, 1)
            compare(count.question.where[0].op, "at-least")
            const typed = one(page, "countTyped")
            typed.text = "50"
            typed.editingFinished()
            compare(count.question.where[0].value, "50")
            choose(one(page, "countField"), "Skin")
            compare(JSON.stringify(count.question.where[0]), JSON.stringify({ field: "skin", op: "is", value: "dry" }))
            choose(one(page, "countValue"), "Calm")
            compare(count.question.where[0].value, "calm")
            tap(all(page, "countLine")[0])
            const behind = one(page, "countBehind")
            verify(behind.Accessible.name.indexOf("2026-11") >= 0, "of the line pressed")
            tap(behind)
            fields()
            pressed("dialogCancel")
            const name = one(page, "countName")
            name.text = "Calm by month"
            tap(one(page, "countKeep"))
            const kept = mock.calls[mock.calls.length - 1]
            compare(kept.act, "question-keep")
            compare(kept.args.question.by, "month")
        }
        function test_a_kept_question_is_asked_again_and_let_go() {
            mock.kept = [{ id: "q-1", name: "By month", question: { kind: "treatment", by: "month" } }]
            const page = made()
            page.tab = "count"
            compare(all(page, "countForget").length, 0)
            tap(one(page, "countKeptOne"))
            const count = one(page, "clientsCount")
            compare(count.question.by, "month")
            // Another range taken after days were typed: the fields show the one asked.
            count.take({ kind: "treatment", when: "range", from: "2026-01-01", to: "2026-01-31" })
            const from = one(page, "countFrom")
            const typed = one(from, "dateText")
            typed.text = "2026-05-05"
            typed.textEdited()
            compare(count.question.from, "2026-05-05")
            count.take({ kind: "treatment", when: "range", from: "2026-02-01", to: "2026-02-28" })
            compare([from.date, one(page, "countTo").date], ["2026-02-01", "2026-02-28"])
            count.take({ kind: "treatment", by: "month" })
            tap(one(page, "countForget"))
            compare(mock.calls[0].act, "question-forget")
            compare(mock.calls[0].args.id, "q-1")
        }
        // A condition kept before its field changed type: shown as it was kept, and sent with an
        // operation the field can answer as soon as its value, or the operation, is chosen again.
        function test_a_kept_condition_its_field_cannot_answer_mends() {
            const page = made()
            page.tab = "count"
            const count = one(page, "clientsCount")
            tryVerify(() => count.fields.length > 0, 2000)
            const kept = () => count.take({ kind: "treatment", where: [{ field: "price", op: "holds", value: "sixty" }] })
            kept()
            const op = one(page, "countOp")
            compare([op.currentText, op.count], ["clients-count-holds", 3])
            const typed = one(page, "countTyped")
            typed.text = "60"
            typed.editingFinished()
            compare(JSON.stringify(count.question.where[0]), JSON.stringify({ field: "price", op: "at-least", value: "60" }))
            compare(one(page, "countOp").count, 2)
            kept()
            choose(one(page, "countOp"), "clients-count-at-most")
            compare(count.question.where[0].op, "at-most")
        }
        function test_nothing_to_count_shows_no_tab() {
            mock.counts = false
            const page = made()
            compare(one(page, "clientsTabs").model.length, 2)
            mock.counts = true
            page.reload()
            tryVerify(() => one(page, "clientsTabs").model.length === 3, 2000)
        }
        function test_another_kind_lets_go_of_the_fields_named() {
            const page = made()
            page.tab = "count"
            const count = one(page, "clientsCount")
            tryVerify(() => count.question.kind === "treatment", 2000)
            choose(one(page, "countWhat"), "Price: clients-count-average")
            choose(one(page, "countOver"), "Visit")
            compare(count.question.measure, "")
            compare(count.question.of, "")
        }

        function test_a_client_with_nothing_kept_has_one_inviting_line() {
            mock.used = false
            const page = made()
            page.open("c-1")
            tap(one(page, "clientInvite"))
            const field = one(page, "clientWordsField")
            field.text = "Prefers mornings."
            tap(one(page, "clientWordsSave"))
            compare(mock.calls[0].act, "description")
            compare(mock.calls[0].args.text, "Prefers mornings.")
            tryVerify(() => all(page, "clientWordsField").length === 0, 2000, "written: read again")
        }

        // Changed elsewhere meanwhile: said, and what was typed stays; its generation went whole.
        function test_a_refusal_keeps_what_was_typed() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientDescribe"))
            const field = one(page, "clientWordsField")
            compare(field.text, "Prefers mornings.")
            field.text = "Prefers evenings."
            mock.refuses = "Changed elsewhere."
            tap(one(page, "clientWordsSave"))
            compare(mock.calls[0].args.generation, "18446744073709551612")
            tryCompare(page, "problem", "Changed elsewhere.")
            compare(one(page, "clientWordsField").text, "Prefers evenings.")
            verify(page.keepMade, "the page stays made while it is written")
        }

        // An address opens the client, then its part: a note's form, a record's, an attachment in
        // sight. A part gone is said, the client stays open.
        function test_an_address_opens_its_part() {
            const page = made()
            page.openPart("sioul:client/c-1/note/n-1")
            tryVerify(() => all(overlay(), "clientNoteTitle").length === 1, 2000)
            tryCompare(one(overlay(), "clientNoteTitle"), "text", "First visit")
            page.closeForms()
            tryVerify(() => all(overlay(), "clientNoteTitle").length === 0, 2000)
            page.openPart("sioul:client/c-1/db/treatment/r-1")
            tryVerify(() => all(overlay(), "clientFieldLine").length > 0 && all(overlay(), "clientFieldLine")[0].text === "Peeling", 2000)
            page.closeForms()
            tryVerify(() => all(overlay(), "clientFieldLine").length === 0, 2000)
            page.openPart("sioul:client/c-1/file/f-1")
            tryVerify(() => one(page, "clientAttachment").activeFocus, 2000)
            for (const gone of ["note/n-9", "file/f-9", "db/treatment/r-9"]) {
                page.openPart("sioul:client/c-1/" + gone)
                tryCompare(page, "problem", "clients-part-gone", 2000, gone)
                compare(page.openId, "c-1")
            }
            // Another page shown before the file is read: nothing opens over it.
            page.openPart("sioul:client/c-1/note/n-1")
            page.visible = false
            wait(200)
            compare([page.partAsked, all(overlay(), "clientNoteTitle").length], ["", 0])
            page.visible = true
            page.openPart("sioul:client/c-1")
            compare([page.openId, page.problem, page.partAsked], ["c-1", "", ""])
        }

        // Files past the time set: said once at the head, the archived one press away; seen, the
        // line is above the archived alone.
        function test_files_past_their_time_are_said_once_at_the_head() {
            mock.pageMore = { over: "One archived client is past.", over_word: true }
            const page = made()
            page.tab = "today"
            compare(one(page, "clientsOverSaid").text, "One archived client is past.")
            verify(one(page, "clientsOverWord").visible)
            mock.pageMore = { over: "One archived client is past.", over_word: false }
            tap(one(page, "clientsOverShow"))
            compare([page.tab, page.archivedShown], ["all", true])
            compare(mock.calls[0].act, "over-seen")
            tryVerify(() => all(page, "clientsOverWord").filter(w => w.visible).length === 0, 2000)
            compare(one(page, "clientsOver").text, "One archived client is past.")
        }

        function test_a_file_shows_its_records_notes_and_attachments() {
            const page = made()
            page.open("c-1")
            compare(one(page, "clientRecord").title, "3 November")
            compare(one(page, "clientNote").title, "First visit")
            compare(one(page, "clientAttachment").title, "consent.pdf")
            compare(one(page, "clientWords").markdown, "Prefers mornings.")
            verify(one(page, "clientWords").drawn.indexOf("Prefers mornings.") >= 0, "drawn")
            compare(all(page, "clientMoment").length, 0, "the history is folded")
            tap(one(page, "clientBill"))
            compare(shell.billed[0].client, "sioul:client/c-1")
            one(page, "clientAttachment").clicked()
            compare(mock.calls[0].act, "open")
            compare(mock.calls[0].args.id, "f-1")
        }

        // A session: the appointment's day and hour given, only what was typed sent, tied to it.
        function test_a_session_is_written_from_its_appointment() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientSession"))
            const form = fields()
            compare(one(overlay(), "clientRowTime").text, "14:00")
            const line = all(form[0], "clientFieldLine")[0]
            tryVerify(() => line.activeFocus, 2000, "the cursor in the first field")
            keyClick("P")
            keyClick("e")
            const choice = all(form[3], "clientFieldChoice")[0]
            choice.activated(2)
            const ticks = all(form[4], "clientFieldTick")
            ticks[1].click()
            all(form[5], "clientFieldYesNo")[0].activated(1)
            compare(all(form[6], "clientFieldLine").length, 0, "a supply is shown, not typed")
            pressed("dialogMain")
            compare(mock.calls.length, 1)
            const sent = mock.calls[0].args
            compare(mock.calls[0].act, "row")
            compare(sent.event, "sioul:event/e-1")
            compare(sent.rid, "20260310T140000", "which time of its series it is")
            compare(sent.day, "2026-12-30")
            compare(sent.time, "14:00")
            compare(JSON.stringify(sent.fields), JSON.stringify({ services: "Pe", skin: "oily", areas: ["hands"], photo: true }))
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000, "saved: the form closes")
        }

        // A record's supplies and attachments: `holds`, what each field has; `more`, what the form offers.
        function withLists(used, photos, more) {
            const field = (id, name, type, value, words) => ({ id: id, name: name, type: type, unit: "", value: value, words: words, says: "", choices: [] })
            mock.rowFields = [field("services", "Services", "line", "Peeling", "Peeling"), field("used", "Used", "supply", used, used.map(u => u.name).join(", ")), field("photo", "Photo", "attachment", photos, photos.join(", "))]
            mock.rowMore = Object.assign({ supplies: [{ id: "clay", name: "Clay", unit: "" }, { id: "oil", name: "Jojoba oil", unit: "ml" }], files: [{ id: "f-1", name: "before.jpg" }, { id: "f-2", name: "after.jpg" }] }, more)
        }
        function edges(item, into) {
            for (const child of (item.children || [])) {
                if (!child.visible)
                    continue
                if (child.mapToItem(root, child.width, 0).x > root.width + 0.5)
                    into.push(child.objectName || String(child))
                edges(child, into)
            }
            return into
        }

        // What a record used: a supply of the stock and how many in its own unit, a line each; the
        // last quantity typed is taken by Save. One put away since keeps its name.
        function test_a_record_says_what_it_used() {
            root.width = 412
            withLists([{ id: "old", quantity: 2, name: "Old balm" }], [])
            const page = made()
            page.open("c-1")
            page.openRow("c-1", "treatment", "r-1", null)
            const used = one(overlay(), "clientFieldSupplies")
            compare(one(used, "supplyPick:0").currentText, "Old balm")
            tap(one(used, "supplyAdd"))
            tryVerify(() => all(used, "supplyPick:1").length === 1, 2000)
            const pick = one(used, "supplyPick:1")
            compare([pick.count, pick.currentText, one(used, "supplyPick:0").currentText], [3, "Clay", "Old balm"])
            pick.activated(1)
            tryCompare(one(used, "supplyPick:1"), "currentText", "Jojoba oil")
            waitForRendering(used)
            compare(edges(used, []).join("; "), "", "nothing past a phone's edge")
            const quantity = one(used, "supplyQuantity:1")
            quantity.forceActiveFocus()
            quantity.selectAll()
            for (const key of "30")
                keyClick(key)
            one(overlay(), "dialogMain").clicked()
            compare(JSON.stringify(mock.calls[0].args.fields), JSON.stringify({ used: [{ id: "old", quantity: 2 }, { id: "oil", quantity: 30 }] }))
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000)
        }

        // Who keeps no supplies sees no field of them, but for what a record used already.
        function test_no_supplies_kept_asks_for_none() {
            withLists([], [], { supplies: [] })
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            tryVerify(() => all(overlay(), "clientField").length === 2, 3000)
            compare(all(overlay(), "clientFieldSupplies").length, 0)
            one(overlay(), "dialogCancel").clicked()
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000)
            withLists([{ id: "oil", quantity: 3, name: "Jojoba oil" }], [], { supplies: [] })
            mock.answers = {}
            page.openRow("c-1", "treatment", "r-2", null)
            compare(one(overlay(), "supplyPick:0").currentText, "Jojoba oil")
            compare(all(overlay(), "supplyAdd").length, 0)
        }

        // A field of attachments: opened from the record, taken out of the field alone, chosen among
        // those of the client's file, or added to it from here; one no longer there is said.
        function test_a_record_holds_attachments() {
            root.width = 412
            withLists([], ["f-1", "f-gone"])
            const page = made()
            page.openRow("c-7", "treatment", "r-1", null)
            const photos = one(overlay(), "clientFieldFiles")
            compare([one(photos, "clientFieldFile:0").text, one(photos, "clientFieldFile:1").text, one(photos, "clientFieldFile:1").enabled], ["before.jpg", "clients-file-gone", false])
            tap(one(photos, "clientFieldFile:0"))
            compare([mock.calls[0].act, mock.calls[0].args.client, mock.calls[0].args.id], ["open", "c-7", "f-1"])
            tap(one(photos, "clientFieldFileOut:1"))
            tryVerify(() => all(photos, "clientFieldFile:1").length === 0, 2000)
            const pick = one(photos, "clientFieldFilePick")
            compare([pick.count, pick.textAt(1)], [2, "after.jpg"])
            pick.activated(1)
            tryVerify(() => all(photos, "clientFieldFile:1").length === 1, 2000)
            compare(all(photos, "clientFieldFilePick").length, 0, "none left to choose")
            // Added from this device: to that client's file, then in the field.
            mock.attached = [{ id: "f-9", name: "new.jpg" }]
            one(photos, "clientFieldFileAdd").clicked()
            const picker = Array.from(page.data).find(o => o.objectName === "clientsAttachPicker")
            picker.close()
            // The chooser was a window of its own: the keyboard comes back to this one.
            root.Window.window.requestActivate()
            tryVerify(() => root.Window.active, 3000)
            picker.accepted()
            tryVerify(() => all(photos, "clientFieldFile:2").length === 1, 2000)
            compare(one(photos, "clientFieldFile:2").text, "new.jpg")
            compare(mock.calls[1].args.client, "c-7")
            waitForRendering(photos)
            compare(edges(photos, []).join("; "), "", "nothing past a phone's edge")
            one(overlay(), "dialogMain").clicked()
            compare(JSON.stringify(mock.calls[2].args.fields), JSON.stringify({ photo: ["f-1", "f-2", "f-9"] }))
        }

        function test_a_record_refused_keeps_its_form() {
            const page = made()
            page.open("c-1")
            one(page, "clientRecord").clicked()
            all(fields()[1], "clientFieldLine")[0].text = "x"
            all(fields()[1], "clientFieldLine")[0].textEdited()
            mock.refuses = "Not an amount."
            pressed("dialogMain")
            wait(50)
            compare(all(fields()[1], "clientFieldLine")[0].text, "x")
            compare(mock.calls[0].args.fields.price, "x")
            verify(mock.calls[0].args.fields.services === undefined, "what was not changed is not sent")
        }

        // One form for every record: a day and an hour typed in one are never another's.
        function test_a_record_shows_and_saves_its_own_day() {
            const page = made()
            page.open("c-1")
            one(page, "clientRecord").clicked()
            fields()
            const day = () => one(overlay(), "clientRowDay")
            const text = one(day(), "dateText")
            text.forceActiveFocus()
            text.text = "2026-01-15"
            text.textEdited()
            compare(day().date, "2026-01-15")
            one(overlay(), "clientRowTime").text = "09:15"
            pressed("dialogCancel")
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000)
            page.openRow("c-1", "treatment", "r-2", null)
            const line = all(fields()[0], "clientFieldLine")[0]
            compare(day().date, "2026-10-06")
            compare(one(overlay(), "clientRowTime").text, "")
            line.text = "Mask"
            line.textEdited()
            pressed("dialogMain")
            compare(mock.calls[0].args.id, "r-2")
            compare(JSON.stringify(mock.calls[0].args.fields), JSON.stringify({ services: "Mask" }))
            verify(mock.calls[0].args.day === undefined && mock.calls[0].args.time === undefined, "not changed, not sent")
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000)
            // Changed, both go: the hour alone would have no day.
            page.openRow("c-1", "treatment", "r-2", null)
            fields()
            one(overlay(), "clientRowTime").text = "10:00"
            pressed("dialogMain")
            compare([mock.calls[1].args.day, mock.calls[1].args.time], ["2026-10-06", "10:00"])
        }

        // Written, then its tie refused: said, and Save again goes to the record written, tied then.
        function test_a_record_written_is_never_written_twice() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientSession"))
            fields()
            mock.refuses = "Not tied."
            mock.wrote = "r-9"
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1 && one(overlay(), "dialogMain").enabled, 2000)
            compare(mock.calls[0].args.id, "")
            compare(mock.calls[0].args.start, 1000)
            mock.refuses = ""
            pressed("dialogMain")
            compare(mock.calls[1].args.id, "r-9")
            compare(mock.calls[1].args.event, "sioul:event/e-1")
            verify(mock.calls[1].args.day === undefined)
        }

        // A note opened from the search, its client's page not come yet: its folder is shown, and never written unless chosen.
        function test_a_found_note_keeps_its_folder() {
            mock.noteFolder = "consents"
            const page = made()
            page.search("agreed")
            tap(one(page, "clientsFound"))
            const text = one(overlay(), "clientNoteText")
            tryCompare(text, "text", "Agreed.\n")
            const box = one(overlay(), "clientNoteFolder")
            tryCompare(box, "currentText", "Consents")
            text.text = "Agreed, twice."
            pressed("dialogMain")
            verify(mock.calls[0].args.folder === undefined, "not chosen, not sent")
            tryVerify(() => all(overlay(), "clientNoteText").length === 0, 2000)
            page.openNote("c-1", "n-1", "")
            tryCompare(one(overlay(), "clientNoteText"), "text", "Agreed.\n")
            const again = one(overlay(), "clientNoteFolder")
            compare(again.currentText, "Consents")
            again.currentIndex = 0
            again.activated(0)
            pressed("dialogMain")
            compare(mock.calls[1].args.folder, "", "taken out of it by choice")
        }

        function test_a_note_goes_with_the_generation_read() {
            const page = made()
            page.open("c-1")
            one(page, "clientNote").clicked()
            const text = one(overlay(), "clientNoteText")
            tryCompare(text, "text", "Agreed.\n")
            text.text = "Agreed, twice."
            pressed("dialogMain")
            compare(mock.calls[0].act, "note")
            compare(mock.calls[0].args.generation, "7")
            compare(mock.calls[0].args.text, "Agreed, twice.")
        }

        // A description half written waits while another client is looked at; Cancel lets go of it.
        function test_a_description_half_written_waits() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientDescribe"))
            one(page, "clientWordsField").text = "Half a sentence"
            page.open("c-2")
            tryVerify(() => all(page, "clientName").length === 1 && one(page, "clientName").text === "Paul Exemple", 2000)
            compare(all(page, "clientWordsField").length, 0)
            verify(page.keepMade, "never let go with words in it")
            page.open("c-1")
            compare(one(page, "clientWordsField").text, "Half a sentence")
            tap(one(page, "clientWordsSave"))
            compare(mock.calls[0].args.client, "c-1")
            compare(mock.calls[0].args.text, "Half a sentence")
            compare(mock.calls[0].args.generation, "18446744073709551612")
            tryVerify(() => all(page, "clientWordsField").length === 0, 2000)
            verify(!page.keepMade)
        }

        // It stands again without a part of its file: said until it is read.
        function test_what_a_client_freed_misses_is_said() {
            mock.freed = "2 parts of their file are not here yet."
            const page = made()
            page.open("c-1")
            compare(one(page, "clientFreed").text, mock.freed)
            tap(one(page, "clientFreedRead"))
            compare([mock.calls[0].act, mock.calls[0].args.client], ["freed-read", "c-1"])
        }

        // « No client yet » is never said of lists that could not be read, nor of one that does not open.
        function test_an_unread_list_is_never_an_empty_one() {
            const empty = { visits: [], clients: [], archived: [] }
            const page = made()
            const shows = more => {
                mock.pageMore = Object.assign({}, empty, more)
                page.reload()
                tryVerify(() => page.shown.clients.length === 0 && page.shown.state === (more.state || "open") && (page.shown.problem || "") === (more.problem || "") && (page.shown.unread || "") === (more.unread || ""), 2000)
                page.tab = "today"
                const today = all(page, "clientsNoVisit").length
                page.tab = "all"
                return [today, all(page, "clientsNone").length, all(page, "clientsProblem").length, all(page, "clientsUnread").length]
            }
            compare(shows({}), [1, 1, 0, 0])
            compare(shows({ state: "wait", problem: "Not open yet." }), [0, 0, 1, 0])
            compare(shows({ problem: "It does not read." }), [0, 0, 1, 0])
            compare(shows({ unread: "1 client does not open." }), [0, 0, 0, 1])
            compare(shows({ state: "none" }), [1, 1, 0, 0])
        }

        // Nothing is erased before it is confirmed, by name, with what stays.
        // What two devices changed at once: the other version, whole, and what to do with it.
        function test_the_other_version_is_shown_and_settled() {
            const page = made()
            page.open("c-1")
            tryVerify(() => page.file !== null)
            compare(all(page, "clientOther").length, 0)
            const path = "data/clients/c-1/notes/n1 (conflict 2026-11-05 16.05).md"
            page.file = Object.assign({}, page.file, { others: [{ path: path, part: "note", what: "Note · First visit", when: "Written: 5 November, 16:05", text: "Came <b>on time</b>.", gone: false }, { path: "r", part: "row", what: "Session", when: "", text: "Skin: Redness", gone: true }] })
            tryCompare(all(page, "clientOther"), "length", 2)
            compare(all(page, "clientOtherText")[0].textFormat, Text.PlainText)
            const both = all(page, "clientOtherBoth")
            compare(both.length, 1, "both versions are kept of a note alone")
            compare(all(page, "clientOtherUse").map(b => b.text), ["clients-other-use", "clients-other-put-back"])
            both[0].clicked()
            const call = mock.calls.filter(c => c.act === "other")[0]
            compare(call.args, { client: "c-1", path: path, choice: "both" })
        }
        function test_erasing_asks_first() {
            const page = made()
            page.open("c-1")
            one(page, "clientMenu")
            page.askErase()
            const erase = one(overlay(), "dialogMain")
            compare(mock.calls.map(c => c.act).join(" "), "erase-asks")
            compare(erase.text, "clients-erase-do")
            tap(erase)
            compare(mock.calls[1].act, "erase")
            compare(mock.calls[1].args.client, "c-1")
            tryCompare(page, "openId", "")
        }

        // « Same client as… »: chosen by a part of the name, asked by both names, then the one kept shown.
        function test_two_clients_that_are_one_are_joined() {
            const page = made()
            page.open("c-2")
            one(page, "clientName")
            page.pickSame()
            const names = () => all(overlay(), "clientPick").map(o => o.modelData.id).join(" ")
            tryVerify(() => names() === "c-1 c-3", 3000, "the others with a file, the archived too, never a billing profile: " + names())
            const query = one(overlay(), "clientPickQuery")
            query.text = "marie"
            tryVerify(() => names() === "c-1")
            query.text = "nobody"
            one(overlay(), "clientPickNone")
            query.text = "mar"
            tap(one(overlay(), "clientPick"))
            compare(mock.calls.length, 0, "asked first")
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1)
            compare(mock.calls[0].act, "join")
            compare(JSON.stringify(mock.calls[0].args), JSON.stringify({ client: "c-2", other: "c-1" }))
            tryCompare(page, "openId", "c-1")
        }

        // An attachment goes to another folder from its menu.
        function test_an_attachment_moves_to_another_folder() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientAttachmentMenu"))
            const lines = () => all(overlay(), "clientAttachmentMove")
            tryVerify(() => lines().length === 1, 3000, "its own folder is not offered")
            compare(lines()[0].text, "clients-move-out")
            tap(lines()[0])
            tryVerify(() => mock.calls.length === 1)
            compare(mock.calls[0].act, "move")
            compare(JSON.stringify(mock.calls[0].args), JSON.stringify({ client: "c-1", id: "f-1", folder: "" }))
        }

        function test_the_templates_change_one_thing_at_a_time() {
            const page = made()
            page.openTemplates()
            const names = one(overlay(), "templateKindAdd")
            const typed = all(names, "templateNew")[0]
            typed.text = "Consultation"
            typed.accepted()
            compare(mock.calls[0].act, "template")
            compare(JSON.stringify(mock.calls[0].args), JSON.stringify({ what: "kind", does: "add", name: "Consultation" }))
            compare(typed.text, "")
        }

        // The kinds of « Folders and records… », the first unfolded.
        function templates() {
            const page = made()
            page.openTemplates()
            tryVerify(() => all(overlay(), "templateKind").length === 2, 3000, "its kinds")
            kind(0).forceActiveFocus()
            one(all(overlay(), "templateKind")[0], "templateFields").want(true)
            tryVerify(() => rows().length === 4, 3000, "the first one's fields")
            return page
        }
        function kind(at) {
            return all(overlay(), "templateKind")[at]
        }
        // In their order on the screen: a row moved keeps its place among its parent's children.
        function down(items) {
            return items.sort((a, b) => a.mapToItem(null, 0, 0).y - b.mapToItem(null, 0, 0).y)
        }
        function rows() {
            return down(all(overlay(), "templateField"))
        }
        function named(items) {
            return down(items).map(item => one(item, "templateName").text)
        }
        // The rest of a field, opened under its row.
        function settingsOf(at) {
            reach(one(rows()[at], "templateMore"))
            return one(rows()[at], "templateFieldSettings")
        }
        // Scrolled to where it shows, then pressed.
        function reach(item) {
            let flick = item
            while (flick && flick.contentY === undefined)
                flick = flick.parent
            verify(flick, "in the dialog's page")
            wait(60)
            const y = item.mapToItem(flick.contentItem, 0, 0).y
            flick.contentY = Math.max(0, Math.min(y - flick.height / 2, flick.contentHeight - flick.height))
            tap(item)
        }
        function last() {
            return JSON.stringify(mock.calls[mock.calls.length - 1].args)
        }

        function test_a_field_keeps_its_one_row() {
            templates()
            compare(all(overlay(), "templateFieldSettings").length, 0, "nothing more until it is asked")
            compare(all(overlay(), "templateChoices").map(l => l.text), ["Oily, Calm"], "a list says its choices, not those put away")
            const more = one(rows()[1], "templateMore")
            compare(more.Accessible.name, "clients-field-settings: Time spent")
            more.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            one(rows()[1], "templateFieldSettings")
            keyClick(Qt.Key_Space)
            tryVerify(() => all(overlay(), "templateFieldSettings").length === 0, 2000)
        }

        function test_a_field_s_settings_change() {
            templates()
            const time = settingsOf(1)
            const unit = one(time, "templateUnit")
            compare(unit.text, "min")
            unit.forceActiveFocus()
            unit.selectAll()
            keyClick("h")
            compare(all(time, "templateUnitSays").length, 0)
            keyClick(Qt.Key_Return)
            // What is already written would read in it: said first, and done once confirmed.
            one(time, "templateUnitSays")
            compare(mock.calls.length, 0)
            unit.selectAll()
            for (const letter of "min")
                keyClick(letter)
            keyClick(Qt.Key_Return)
            compare([all(time, "templateUnitSays").length, mock.calls.length], [0, 0], "its own again: nothing to say")
            unit.selectAll()
            keyClick("h")
            keyClick(Qt.Key_Tab)
            reach(one(time, "templateUnitChange"))
            compare(last(), JSON.stringify({ what: "field", does: "unit", "in": "treatment", id: "time", unit: "h" }))
            tryVerify(() => all(time, "templateUnitSays").length === 0, 2000)
            compare(unit.text, "h")
            const shown = one(time, "templateShown")
            verify(shown.checked)
            reach(shown)
            compare(last(), JSON.stringify({ what: "field", does: "shown", "in": "treatment", id: "time", on: false }))
            compare(mock.calls.length, 2, "each once")
            // Refused: the box shows again what is.
            tryVerify(() => !mock.made.kinds[0].fields[1].shown && !shown.checked, 2000)
            mock.refuses = "Not now."
            reach(shown)
            tryCompare(shown, "checked", false)
            compare(all(settingsOf(0), "templateUnit").length, 0, "a unit is a number's")
        }

        // A number that has no unit yet takes one at once: nothing reads otherwise.
        function test_a_first_unit_asks_nothing() {
            mock.made.kinds[0].fields[1].unit = ""
            templates()
            const unit = one(settingsOf(1), "templateUnit")
            unit.forceActiveFocus()
            keyClick("h")
            keyClick(Qt.Key_Return)
            compare([mock.calls.length, mock.calls[0].args.unit], [1, "h"])
        }

        // While no field is chosen for the record's line, the panel says what shows instead.
        function test_a_line_nobody_chose_is_said() {
            mock.made.kinds[0].line_chosen = false
            templates()
            compare(one(settingsOf(1), "templateLineSays").text, "clients-field-none-shown")
            const made = JSON.parse(JSON.stringify(mock.made))
            made.kinds[0].line_chosen = true
            mock.made = made
            mock.clientsChanged()
            tryVerify(() => all(overlay(), "templateLineSays").length === 0, 2000)
        }

        function test_a_type_that_leaves_values_is_said_first() {
            templates()
            const skin = settingsOf(2)
            const box = one(skin, "templateType")
            compare(box.currentText, "Several choices")
            box.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Up)
            compare(box.currentText, "One choice")
            compare(mock.calls.length, 0, "nothing changed yet")
            one(skin, "templateTypeSays")
            // The one it has chosen again: nothing to say, nothing done.
            keyClick(Qt.Key_Down)
            compare([mock.calls.length, all(skin, "templateTypeSays").length], [0, 0])
            keyClick(Qt.Key_Up)
            reach(one(skin, "templateRetype"))
            compare(last(), JSON.stringify({ what: "field", does: "type", "in": "treatment", id: "skin", type: "choice" }))
            tryVerify(() => all(skin, "templateTypeSays").length === 0, 2000)
            compare(box.currentText, "One choice")
            // Undone elsewhere: the box follows.
            mock.made = Object.assign({}, mock.made, { kinds: mock.kinds() })
            mock.clientsChanged()
            tryCompare(box, "currentText", "Several choices")
            compare(all(skin, "templateTypeSays").length, 0)
        }
        // One that keeps every value has nothing to say, and waits to be confirmed all the same: an
        // arrow pressed to look changes nothing. Pressed twice, it is asked once.
        function test_a_type_that_keeps_all_is_confirmed_too() {
            mock.made.kinds[0].fields[2].type = "choice"
            mock.made.kinds[0].fields[2].keeps = ["choice", "choices"]
            templates()
            const skin = settingsOf(2)
            const box = one(skin, "templateType")
            box.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Down)
            compare([box.currentText, mock.calls.length, all(skin, "templateTypeSays").length], ["Several choices", 0, 0])
            const change = one(skin, "templateRetype")
            change.clicked()
            compare(last(), JSON.stringify({ what: "field", does: "type", "in": "treatment", id: "skin", type: "choices" }))
            verify(!change.visible, "gone at its press")
        }
        // The unit's button goes at its press too; refused, it is back.
        function test_a_unit_is_changed_once() {
            templates()
            const time = settingsOf(1)
            const unit = one(time, "templateUnit")
            unit.forceActiveFocus()
            unit.selectAll()
            keyClick("h")
            keyClick(Qt.Key_Return)
            const change = one(time, "templateUnitChange")
            mock.refuses = "Not now."
            change.clicked()
            tryCompare(change, "visible", true)
            compare([mock.calls.length, unit.text], [1, "h"])
            mock.refuses = ""
            change.clicked()
            verify(!change.visible)
            compare(mock.calls.length, 2)
        }
        // A type not offered here is shown as it is; each field is offered only what it can become.
        function test_a_type_not_offered_is_shown() {
            templates()
            const used = one(settingsOf(3), "templateType")
            compare([used.currentText, used.count, used.enabled, mock.calls.length], ["A supply", 1, false, 0], "with nothing it can become")
            // A line can become a number, never a list.
            const line = one(settingsOf(0), "templateType")
            compare([line.count, line.enabled, line.textAt(0), line.textAt(1)], [2, true, "A line", "A number"])
        }

        // By the keyboard alone: moved twice, the button keeps the keyboard, then hands it on at the end.
        function test_a_field_and_a_kind_move() {
            templates()
            compare(named(rows()), ["Services", "Time spent", "How the skin reacted to it", "Used"])
            const skin = settingsOf(2)
            const up = one(skin, "templateUp")
            up.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(last(), JSON.stringify({ what: "field", does: "move", "in": "treatment", id: "skin", up: true }))
            tryVerify(() => named(rows())[1] === "How the skin reacted to it", 2000)
            verify(up.activeFocus, "the keyboard stays where it is")
            keyClick(Qt.Key_Space)
            tryVerify(() => named(rows())[0] === "How the skin reacted to it", 2000)
            verify(!up.enabled)
            tryVerify(() => one(skin, "templateDown").activeFocus, 2000, "at the end, the other one")
            keyClick(Qt.Key_Space)
            compare(mock.calls[2].args.up, false)
            const treatment = one(kind(0), "templateKindSettings")
            reach(one(treatment, "templateDown"))
            compare(last(), JSON.stringify({ what: "kind", does: "move", id: "treatment", up: false }))
            tryVerify(() => named(all(overlay(), "templateKind"))[0] === "Visit", 2000)
        }

        function test_one_kind_is_the_one_an_appointment_opens() {
            templates()
            one(kind(1), "templateFields").want(true)
            const first = one(kind(0), "templateDefault")
            const second = one(kind(1), "templateDefault")
            verify(first.checked && !second.checked)
            reach(first)
            compare([first.checked, mock.calls.length], [true, 0], "never none")
            reach(second)
            compare(last(), JSON.stringify({ what: "kind", does: "default", id: "visit", on: true }))
            tryVerify(() => second.checked && !first.checked, 2000)
        }
        function test_one_kind_alone_offered_asks_nothing() {
            mock.made.kinds[1].appointments = false
            templates()
            compare(all(overlay(), "templateDefault").length, 0)
        }

        function test_a_choice_is_renamed_put_away_and_brought_back() {
            templates()
            const skin = settingsOf(2)
            const choices = () => all(skin, "templateChoice")
            compare(named(choices()), ["Oily", "Dry", "Calm"], "in their order, those put away too")
            const name = one(choices()[0], "templateName")
            reach(name)
            name.selectAll()
            keyClick("M")
            keyClick(Qt.Key_Return)
            compare(last(), JSON.stringify({ what: "choice", does: "rename", "in": "treatment", id: "skin", choice: "oily", name: "M" }))
            reach(one(choices()[2], "templateRemove"))
            compare(last(), JSON.stringify({ what: "choice", does: "remove", "in": "treatment", id: "skin", choice: "calm" }))
            compare(one(choices()[1], "templateRemove").text, "clients-template-back")
            reach(one(choices()[1], "templateRemove"))
            compare(last(), JSON.stringify({ what: "choice", does: "back", "in": "treatment", id: "skin", choice: "dry" }))
            const added = one(one(skin, "templateChoiceAdd"), "templateNew")
            added.text = "Red"
            added.accepted()
            compare(last(), JSON.stringify({ what: "choice", does: "add", "in": "treatment", id: "skin", name: "Red" }))
        }
        // A list with no choice yet shows where they are written.
        function test_a_list_without_a_choice_is_open() {
            mock.made.kinds[0].fields[2].choices = []
            templates()
            one(one(rows()[2], "templateFieldSettings"), "templateChoiceAdd")
        }

        // At a phone's width, every control of a field and of a kind is inside the dialog, and works.
        function test_the_templates_fit_a_phone() {
            root.width = 412
            shell.compact = true
            templates()
            const skin = settingsOf(2)
            settingsOf(1)
            reach(one(skin, "templateType"))
            keyClick(Qt.Key_Escape)
            const box = one(skin, "templateType")
            box.forceActiveFocus()
            keyClick(Qt.Key_Up)
            one(skin, "templateTypeSays")
            const unit = one(rows()[1], "templateUnit")
            unit.forceActiveFocus()
            unit.selectAll()
            keyClick("h")
            keyClick(Qt.Key_Return)
            one(rows()[1], "templateUnitChange")
            wait(60)
            for (const name of ["templateName", "templateRemove", "templateMore", "templateType", "templateUnit", "templateTypeSays", "templateRetype", "templateUnitSays", "templateUnitChange", "templateShown", "templateUp", "templateDown", "templateDefault", "templateAppointments", "templateHealth", "templateAdd"]) {
                for (const item of all(overlay(), name)) {
                    const from = item.mapToItem(null, 0, 0).x
                    verify(from >= 0 && from + item.width <= 412.5, name + " from " + from + " to " + (from + item.width))
                    verify(item.width >= 24, name + " is " + item.width + " wide")
                }
            }
            for (const field of all(overlay(), "templateName"))
                verify(field.width >= 80, field.text + " has " + field.width)
            reach(one(skin, "templateRetype"))
            compare(mock.calls[0].args.type, "choice")
            reach(one(skin, "templateUp"))
            compare(mock.calls[1].args.does, "move")
        }

        // A folder taken out says what the files still hold in it, all moved in one press, by the
        // keyboard too; a list that changes under it keeps the folder chosen; refused, it is said.
        function test_a_folder_taken_out_is_emptied() {
            const folders = [{ id: "plans", name: "Plans", parent: "", removed: false }, { id: "old", name: "Old", parent: "", removed: true, held: "3 in it", moves: true }, { id: "gone", name: "Gone", parent: "", removed: true, held: "", moves: false }, { id: "lost", name: "Lost", parent: "", removed: true, held: "not read", moves: false }]
            mock.made.folders = folders
            templates()
            compare(all(overlay(), "templateHeld").map(l => l.text), ["3 in it", "not read"])
            compare(all(overlay(), "templateUnread").length, 0)
            mock.made.unread = "2 do not open"
            mock.clientsChanged()
            tryVerify(() => one(overlay(), "templateUnread").text === "2 do not open", 2000)
            const to = one(overlay(), "templateMoveTo")
            compare([to.model, to.currentIndex], [["clients-no-folder", "Plans"], 0], "no folder taken out")
            to.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Down)
            tryCompare(to, "currentIndex", 1)
            mock.made.folders = [{ id: "new", name: "New", parent: "", removed: false }].concat(folders)
            mock.clientsChanged()
            tryVerify(() => one(overlay(), "templateMoveTo").model.length === 3, 2000)
            compare(one(overlay(), "templateMoveTo").currentText, "Plans")
            mock.refuses = "One stayed."
            reach(one(overlay(), "templateMoveAll"))
            tryVerify(() => mock.calls.length > 0, 2000)
            compare([mock.calls[mock.calls.length - 1].act, last()], ["folder-empty", JSON.stringify({ id: "old", to: "plans" })])
            tryVerify(() => one(overlay(), "dialogProblem").text === "One stayed.", 2000)
        }

        // A folder, a kind and a field are marked where the rest of each opens, and say it on their row once closed.
        function test_the_templates_mark_health() {
            mock.made.folders = [{ id: "consents", name: "Consents", parent: "", removed: false }, { id: "signed", name: "Signed", parent: "consents", removed: false }]
            templates()
            const folders = () => all(overlay(), "templateFolder")
            const said = line => line.says
            compare(all(overlay(), "templateHealth").length, 1, "the unfolded kind's alone: a row shows none")
            compare(folders().map(said), ["", ""])
            const skin = settingsOf(2)
            reach(one(skin, "templateHealth"))
            compare(last(), JSON.stringify({ what: "field", does: "health", "in": "treatment", id: "skin", on: true }))
            reach(one(one(kind(0), "templateKindSettings"), "templateHealth"))
            compare(last(), JSON.stringify({ what: "kind", does: "health", id: "treatment", on: true }))
            const more = one(folders()[0], "templateMore")
            reach(more)
            const box = one(folders()[0].parent, "templateHealth")
            compare(box.Accessible.name, "clients-health: Consents")
            box.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(last(), JSON.stringify({ what: "folder", does: "health", id: "consents", on: true }))
            tryVerify(() => said(folders()[1]) === "clients-health", 2000, "a folder in it is too")
            reach(more)
            tryVerify(() => said(folders()[0]) === "clients-health", 2000)
            reach(one(folders()[1], "templateMore"))
            one(folders()[1].parent, "templateHealthBy")
            compare(all(folders()[1].parent, "templateHealth").length, 0, "not taken off there")
            compare(mock.calls.length, 3)
        }

        // Taken off: what it changes is said first, in place, and nothing is written until confirmed; ticked again, it is let go of.
        function test_a_mark_of_the_templates_is_taken_off_once_said() {
            mock.made.folders = [{ id: "consents", name: "Consents", parent: "", removed: false, health: true }]
            mock.made.kinds[0].health = true
            mock.made.kinds[0].fields[2].health = true
            templates()
            const folder = () => all(overlay(), "templateFolder")[0]
            reach(one(folder(), "templateMore"))
            for (const [place, asked] of [[() => folder().parent, { what: "folder", does: "health", id: "consents", on: false }], [() => one(kind(0), "templateKindSettings"), { what: "kind", does: "health", id: "treatment", on: false }], [() => settingsOf(2), { what: "field", does: "health", "in": "treatment", id: "skin", on: false }]]) {
                const at = place()
                const box = one(at, "templateHealth")
                const before = mock.calls.length
                verify(box.checked)
                compare(all(at, "templateHealthSays").length, 0)
                reach(box)
                compare(one(at, "templateHealthSays").text, "clients-health-unmark-says")
                verify(!box.checked)
                reach(box)
                tryVerify(() => all(at, "templateHealthSays").length === 0 && box.checked, 2000, "ticked again")
                compare(mock.calls.length, before, "nothing written")
                // By the keyboard, which then stays on the box.
                box.forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Space)
                one(at, "templateUnmark").forceActiveFocus(Qt.TabFocusReason)
                keyClick(Qt.Key_Space)
                compare(last(), JSON.stringify(asked))
                tryVerify(() => all(at, "templateUnmark").length === 0 && !box.checked && box.activeFocus, 2000, asked.what)
            }
        }

        // Put away, a folder, a kind and a field still mark what the files hold of them: the mark is taken off there, and nothing else is offered.
        function test_a_mark_put_away_is_taken_off_where_it_is() {
            mock.made.folders = [{ id: "consents", name: "Consents", parent: "", removed: true, health: true }]
            mock.made.kinds[0].fields[2].removed = true
            mock.made.kinds[0].fields[2].health = true
            mock.made.kinds[1].removed = true
            mock.made.kinds[1].health = true
            mock.made.kinds[1].fields = [mock.field("mood", "Mood", "line", { health: true }), mock.field("place", "Place", "line")]
            templates()
            const off = (at, n) => {
                reach(all(at, "templateHealth")[n])
                reach(one(at, "templateUnmark"))
                return last()
            }
            const folder = all(overlay(), "templateFolder")[0]
            reach(one(folder, "templateMore"))
            compare(off(folder.parent, 0), JSON.stringify({ what: "folder", does: "health", id: "consents", on: false }))
            const skin = rows().find(row => one(row, "templateName").text === "How the skin reacted to it")
            reach(one(skin, "templateMore"))
            tryVerify(() => all(skin, "templateHealth").length === 1, 2000)
            compare([all(skin, "templateFieldSettings").length, all(skin, "templateType").length, all(skin, "templateShown").length], [0, 0, 0])
            compare(off(skin, 0), JSON.stringify({ what: "field", does: "health", "in": "treatment", id: "skin", on: false }))
            reach(one(kind(1), "templateMore"))
            tryVerify(() => all(kind(1), "templateHealth").length === 2, 2000, "its own, and its marked field's")
            compare(all(kind(1), "templateHealth").map(box => box.text), ["clients-health", "clients-health: Mood"])
            compare(off(kind(1), 0), JSON.stringify({ what: "kind", does: "health", id: "visit", on: false }))
            compare(off(kind(1), 1), JSON.stringify({ what: "field", does: "health", "in": "visit", id: "mood", on: false }))
        }

        // A start proposes what protects, each off, set by its own control through the setting it is; nothing set by the start.
        function test_a_start_proposes_and_sets_nothing() {
            mock.made.kinds = []
            mock.made.folders = []
            const page = made()
            page.openTemplates()
            const start = one(overlay(), "templateStart")
            compare(all(overlay(), "clientProtections").length, 0, "nothing before a start")
            tap(start)
            const tied = one(overlay(), "protectTied")
            const here = one(overlay(), "protectHere")
            one(overlay(), "protectKeeping")
            tryVerify(() => all(overlay(), "protectSetting:clients.protect.kept_years").length === 1 && all(overlay(), "protectSetting:clients.protect.archive_by_itself").length === 1, 2000, "the two times, and no other setting")
            compare(all(overlay(), "protectSetting:clients.word").length, 0)
            compare([mock.written.length, tied.checked, here.checked], [0, false, false])
            reach(tied)
            compare(mock.written, [["clients.protect.keep_tied", true]])
            tryVerify(() => tied.checked, 2000)
            reach(here)
            compare(mock.written[1], ["clients", false])
            tryVerify(() => here.checked && here.enabled, 2000)
            // Travelling again: whose version stands is said, and waits for a word.
            reach(here)
            compare(one(overlay(), "protectShareSays").text, "clients-share-again")
            compare([mock.written.length, here.checked], [2, false])
            reach(here)
            tryVerify(() => here.checked && all(overlay(), "protectShareSays").length === 0, 2000, "ticked again")
            compare(mock.written.length, 2)
            reach(here)
            reach(one(overlay(), "protectShare"))
            compare(mock.written[2], ["clients", true])
            tryVerify(() => !here.checked && here.enabled && all(overlay(), "protectShare").length === 0, 2000)
            const kept = one(one(overlay(), "protectSetting:clients.protect.kept_years"), "protectYears")
            compare([kept.currentText, kept.Accessible.name], ["0", "kept"])
            kept.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            compare(mock.written[mock.written.length - 1], ["clients.protect.kept_years", 20])
            tryCompare(kept, "currentText", "20")
            // Refused: said, and shown as it is.
            mock.refuses = "Not now."
            reach(tied)
            tryVerify(() => tied.checked && all(overlay(), "dialogMain").length > 0, 2000)
            mock.refuses = ""
            pressed("dialogMain")
            tryVerify(() => all(overlay(), "clientProtections").length === 0, 2000)
            page.openTemplates()
            wait(100)
            compare(all(overlay(), "clientProtections").length, 0, "proposed once: they are in the settings")
        }

        // What is marked says so on its line; nothing says it is not.
        function test_health_is_said_on_the_lines() {
            const page = made()
            page.open("c-1")
            compare([one(page, "clientNote").says, one(page, "clientAttachment").says], ["3 November", "PDF"])
            page.file = Object.assign({}, page.file, { databases: [{ id: "treatment", name: "Treatment", adds: true, rows: [{ id: "r-1", kind: "treatment", day: "3 November", line: "", health: true }] }], folders: [{ id: "", name: "", notes: [{ id: "n-1", title: "First visit", day: "3 November", health: true }], files: [{ id: "f-1", name: "a.pdf", line: "PDF", health: true }] }] })
            tryVerify(() => one(page, "clientNote").says === "3 November  ·  clients-health", 2000)
            compare([one(page, "clientRecord").says, one(page, "clientAttachment").says], ["clients-health", "PDF  ·  clients-health"])
        }

        // An attachment's mark is in its menu, over what was read of it; its folder's is said, not taken off.
        function test_an_attachment_is_marked_from_its_menu() {
            const files = more => [{ id: "", name: "", parent: "", says: "", notes: [], files: [Object.assign({ id: "f-1", name: "a.pdf", line: "PDF", health: false, marked: false, health_by: "", read: "18446744073709551612" }, more)] }]
            mock.fileMore = { folders: files({}) }
            const page = made()
            page.open("c-1")
            const line = more => {
                mock.fileMore = { folders: files(more) }
                page.reload()
                tryVerify(() => page.file && JSON.stringify(page.file.folders) === JSON.stringify(mock.fileMore.folders), 2000)
                tap(one(page, "clientAttachmentMenu"))
                return one(overlay(), "clientAttachmentHealth")
            }
            let item = line({})
            compare(item.text, "clients-health-mark")
            tap(item)
            tryVerify(() => mock.calls.length === 1)
            compare([mock.calls[0].act, JSON.stringify(mock.calls[0].args)], ["health", JSON.stringify({ client: "c-1", id: "f-1", on: true, generation: "18446744073709551612" })])
            tryVerify(() => all(overlay(), "clientAttachmentHealth").length === 0, 2000)
            item = line({ health: true, marked: true })
            compare(item.text, "clients-health-unmark")
            tap(item)
            tryVerify(() => mock.calls.length === 2)
            compare(mock.calls[1].args.on, false)
            tryVerify(() => all(overlay(), "clientAttachmentHealth").length === 0, 2000)
            item = line({ health: true, marked: true, health_by: "Health, by its folder" })
            compare([item.text, item.enabled], ["Health, by its folder", false])
        }

        // A note of a marked folder filed in another: its box is ticked in sight, and goes with the Save; unticked there,
        // it is not health, and that is said too. Back in the folder, nothing of its own was asked.
        function test_a_note_out_of_an_unknown_folder_ticks_nothing() {
            mock.fileMore = { folders: [{ id: "", name: "", notes: [], files: [] }, { id: "plans", name: "plans", health_by: "Health, while…", health_unknown: true, notes: [{ id: "n-1", title: "First visit", day: "", health: true }], files: [] }, { id: "letters", name: "Letters", notes: [], files: [] }] }
            mock.noteFolder = "plans"
            const page = made()
            page.open("c-1")
            one(page, "clientNote")
            page.openNote("c-1", "n-1", "")
            tryCompare(one(overlay(), "clientNoteText"), "text", "Agreed.\n")
            one(overlay(), "healthBy")
            const folder = one(overlay(), "clientNoteFolder")
            folder.currentIndex = 2
            folder.activated(2)
            verify(!one(overlay(), "healthBox").checked)
        }
        function test_a_note_out_of_a_marked_folder_keeps_the_mark() {
            mock.fileMore = { folders: [{ id: "", name: "", notes: [], files: [] }, { id: "consents", name: "Consents", health_by: "Health, by its folder", notes: [{ id: "n-1", title: "First visit", day: "", health: true }], files: [] }, { id: "letters", name: "Letters", notes: [], files: [] }] }
            mock.noteFolder = "consents"
            const page = made()
            page.open("c-1")
            one(page, "clientNote")
            const open = () => {
                page.openNote("c-1", "n-1", "")
                tryCompare(one(overlay(), "clientNoteText"), "text", "Agreed.\n")
                one(overlay(), "healthBy")
            }
            const choose = at => {
                const folder = one(overlay(), "clientNoteFolder")
                folder.currentIndex = at
                folder.activated(at)
            }
            const saved = () => {
                pressed("dialogMain")
                tryVerify(() => all(overlay(), "clientNoteText").length === 0, 2000)
                return mock.calls[mock.calls.length - 1].args
            }
            open()
            choose(2)
            verify(one(overlay(), "healthBox").checked, "ticked, in sight")
            let sent = saved()
            compare([sent.folder, sent.health], ["letters", true])
            open()
            choose(2)
            tap(one(overlay(), "healthBox"))
            sent = saved()
            compare([sent.folder, sent.health], ["letters", false])
            open()
            choose(2)
            choose(1)
            one(overlay(), "healthBy")
            compare(saved().health, undefined)
            // Ticked by hand, then put in a marked folder: its own mark all the same.
            mock.noteFolder = ""
            page.openNote("c-1", "n-1", "")
            tryCompare(one(overlay(), "clientNoteText"), "text", "Agreed.\n")
            tap(one(overlay(), "healthBox"))
            choose(1)
            one(overlay(), "healthBy")
            sent = saved()
            compare([sent.folder, sent.health], ["consents", true])
        }

        // A note's mark goes with its one Save, and only when it changed; in a marked folder it is said, and nothing is taken off.
        function test_a_note_is_marked_in_its_form() {
            mock.fileMore = { folders: [{ id: "", name: "", notes: [{ id: "n-1", title: "First visit", day: "", health: false }], files: [] }, { id: "consents", name: "Consents", health_by: "Health, by its folder", notes: [], files: [] }] }
            const page = made()
            page.open("c-1")
            one(page, "clientNote")
            const open = () => {
                page.openNote("c-1", "n-1", "")
                tryCompare(one(overlay(), "clientNoteText"), "text", "Agreed.\n")
            }
            const saved = () => {
                pressed("dialogMain")
                tryVerify(() => all(overlay(), "clientNoteText").length === 0, 2000)
                return mock.calls[mock.calls.length - 1].args
            }
            open()
            compare(saved().health, undefined, "not changed, not sent")
            open()
            const box = one(overlay(), "healthBox")
            verify(!box.checked)
            tap(box)
            const sent = saved()
            compare([sent.health, sent.generation], [true, "7"])
            mock.noteHealth = true
            open()
            verify(one(overlay(), "healthBox").checked)
            tap(one(overlay(), "healthBox"))
            compare(saved().health, false)
            open()
            const folder = one(overlay(), "clientNoteFolder")
            folder.currentIndex = 1
            folder.activated(1)
            compare(one(overlay(), "healthBy").text, "Health, by its folder")
            compare(all(overlay(), "healthBox").length, 0)
            compare(saved().health, undefined)
        }

        // A mark taken off a record changed elsewhere meanwhile: refused; what arrived shows where nothing was typed, what was
        // typed stays, and the mark is ticked again, to be taken off over what is now in sight.
        function test_a_record_changed_elsewhere_is_saved_by_a_second_save() {
            const held = (services, said, skin) => [{ id: "services", name: "Services", type: "line", unit: "", value: services, words: services, says: "", choices: [] }, { id: "said", name: "Said", type: "text", unit: "", value: said, words: "", says: "", choices: [] }, { id: "skin", name: "Skin", type: "choice", unit: "", value: [skin], words: "", says: "", choices: [{ id: "dry", name: "Dry" }, { id: "oily", name: "Oily" }] }, { id: "price", name: "Price", type: "line", unit: "", value: said, words: "", says: "", choices: [] }]
            mock.rowMore = { health: true, read: "5" }
            mock.rowFields = held("Peeling", "Calm.", "dry")
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            tryVerify(() => all(overlay(), "clientField").length === 4, 3000)
            const fields = () => all(overlay(), "clientField")
            const services = all(fields()[0], "clientFieldLine")[0]
            services.text = "Peeling, a page of it"
            services.textEdited()
            const box = one(overlay(), "healthBox")
            tap(box)
            mock.rowMore = { health: true, read: "6", day: "2026-11-05" }
            mock.rowFields = held("Mask", "A diagnosis.", "oily")
            mock.rowNow = "6"
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1 && one(overlay(), "dialogMain").enabled, 2000)
            compare([mock.calls[0].args.health, mock.calls[0].args.generation], [false, "5"])
            wait(60)
            compare([services.text, box.checked], ["Peeling, a page of it", true], "what was typed stays, the mark is back")
            compare([one(fields()[1], "clientFieldText").written(), one(fields()[2], "clientFieldChoice").currentText, one(fields()[3], "clientFieldLine").text], ["A diagnosis.", "Oily", "A diagnosis."], "what arrived shows")
            compare(one(overlay(), "clientRowDay").date, "2026-11-05")
            compare(all(overlay(), "clientFieldNow").map(l => l.text), ["clients-field-now: Mask"], "what it holds now is said under what was typed there")
            tap(box)
            pressed("dialogMain")
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000, "written")
            compare([mock.calls[1].args.health, mock.calls[1].args.generation, mock.calls[1].args.fields.services], [false, "6", "Peeling, a page of it"])
            compare([Object.keys(mock.calls[1].args.fields), mock.calls[1].args.day], [["services"], undefined], "nothing that arrived is sent back")
        }
        // The day and the hour typed here and changed elsewhere too are said, as a field is; one the
        // other device left alone is not.
        function test_a_day_changed_on_both_is_said() {
            mock.rowMore = { health: true, read: "5", day: "2026-11-03", time: "10:00" }
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            fields()
            const day = one(overlay(), "clientRowDay")
            const time = one(overlay(), "clientRowTime")
            day.date = "2026-11-04"
            time.text = "11:00"
            tap(one(overlay(), "healthBox"))
            const arrives = more => {
                mock.rowMore = Object.assign({}, mock.rowMore, more)
                mock.rowNow = more.read
                const before = mock.calls.length
                pressed("dialogMain")
                tryVerify(() => mock.calls.length === before + 1 && one(overlay(), "healthBox").checked, 2000)
                wait(60)
            }
            arrives({ read: "6", day: "2026-11-05" })
            compare([day.date, time.text, one(overlay(), "clientRowWhenNow").text], ["2026-11-04", "11:00", "clients-field-now: 2026-11-05"])
            // Refused once more for something else of the record: still said.
            tap(one(overlay(), "healthBox"))
            arrives({ read: "7", time: "12:00" })
            compare([day.date, time.text, one(overlay(), "clientRowWhenNow").text], ["2026-11-04", "11:00", "clients-field-now: 2026-11-05  ·  12:00"])
            tap(one(overlay(), "healthBox"))
            pressed("dialogMain")
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000, "written")
            compare([mock.calls[2].args.day, mock.calls[2].args.time], ["2026-11-04", "11:00"])
        }
        // A form left while it is written, another one opened: the answer, a refusal or not, is the
        // page's to say and leaves the second form as it is.
        function test_a_late_answer_leaves_the_form_now_open() {
            const page = made()
            const cases = [["row", () => page.openRow("c-1", "treatment", "r-1", null), () => page.openRow("c-1", "treatment", "r-2", null), "clientFieldLine"], ["note", () => page.openNote("c-1", "n-1", ""), () => page.openNote("c-1", "n-2", ""), "clientNoteText"]]
            for (const [what, first, second, field] of cases) {
                for (const refusal of ["No room left.", ""]) {
                    first()
                    one(overlay(), field)
                    tryVerify(() => one(overlay(), "dialogMain").enabled)
                    mock.slow = true
                    mock.refuses = refusal
                    mock.wrote = ""
                    pressed("dialogMain")
                    tryVerify(() => mock.waiting.length === 1)
                    pressed("dialogCancel")
                    tryVerify(() => all(overlay(), field).length === 0, 2000)
                    second()
                    tryVerify(() => all(overlay(), field).length > 0 && one(overlay(), "dialogMain").enabled, 2000)
                    const typed = one(overlay(), field)
                    typed.text = "Typed in the second"
                    mock.waiting[0]()
                    wait(60)
                    const dialog = what + ", " + (refusal || "written")
                    verify(all(overlay(), field).length > 0, dialog + ": still open")
                    compare([one(overlay(), field).text, all(overlay(), "dialogProblem").length, one(overlay(), "dialogMain").enabled, page.problem], ["Typed in the second", 0, true, refusal], dialog)
                    mock.slow = false
                    mock.waiting = []
                    pressed("dialogCancel")
                    tryVerify(() => all(overlay(), field).length === 0, 2000)
                }
            }
        }
        // What arrived can only be read here: what was typed stays in sight, to be copied.
        function test_what_was_typed_stays_in_a_record_read_only_now() {
            const held = (services, skin) => [{ id: "services", name: "Services", type: "line", unit: "", value: services, words: services, says: "", choices: [] }, { id: "skin", name: "Skin", type: "choice", unit: "", value: [skin], words: skin, says: "", choices: [{ id: "dry", name: "Dry" }, { id: "oily", name: "Oily" }] }, { id: "said", name: "Said", type: "text", unit: "", value: "Calm.", words: "Calm.", says: "", choices: [] }]
            mock.rowMore = { health: true, read: "5" }
            mock.rowFields = held("Peeling", "dry")
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            tryVerify(() => all(overlay(), "clientField").length === 3, 3000)
            const services = one(overlay(), "clientFieldLine")
            services.text = "Peeling, a page of it"
            services.textEdited()
            const skin = one(overlay(), "clientFieldChoice")
            skin.activated(2)
            tap(one(overlay(), "healthBox"))
            mock.rowMore = { health: true, read: "6", read_only: true }
            mock.rowFields = held("Mask", "dry")
            mock.rowNow = "6"
            pressed("dialogMain")
            tryVerify(() => all(overlay(), "clientFieldFixed").length === 3, 2000)
            compare(all(overlay(), "clientFieldFixed").map(f => f.text), ["Peeling, a page of it", "Oily", "Calm."])
            verify(all(overlay(), "clientFieldFixed").every(f => f.selectByMouse))
            compare(all(overlay(), "clientFieldNow").map(l => l.text), ["clients-field-now: Mask", "clients-field-now: dry"])
            verify(!one(overlay(), "dialogMain").enabled)
            compare(all(overlay(), "dialogProblem").length, 0, "nothing says that Save writes it")
        }
        // Opened again, a record and a note show what they hold now, and a new record begins today,
        // whatever this device last showed of them.
        function test_a_form_opened_again_shows_what_is_kept_now() {
            const held = services => [{ id: "services", name: "Services", type: "line", unit: "", value: services, words: "", says: "", choices: [] }]
            const opened = (show, name, wanted, read) => {
                show()
                tryVerify(() => all(overlay(), name).length === 1, 3000)
                wait(60)
                compare(read(one(overlay(), name)), wanted)
                pressed("dialogCancel")
                tryVerify(() => all(overlay(), name).length === 0, 2000)
            }
            const page = made()
            // Each round after the other forms: the answer last made for a question is not that of the last one asked.
            for (const [services, day, text] of [["Peeling", "2026-12-30", "Agreed."], ["Mask", "2026-12-31", "Agreed.\n\nTwice."]]) {
                mock.rowFields = held(services)
                mock.today = day
                mock.noteText = text + "\n"
                opened(() => page.openRow("c-1", "treatment", "r-1", null), "clientFieldLine", services, f => f.text)
                opened(() => page.openRow("c-1", "treatment", "", null), "clientRowDay", day, f => f.date)
                opened(() => page.openNote("c-1", "n-1", ""), "clientNoteText", text, f => f.written().trim())
                opened(() => page.openNote("c-1", "n-2", ""), "clientNoteText", text, f => f.written().trim())
            }
        }
        // Refused for something else while the record moves: the version read stays the one in sight.
        function test_another_refusal_reads_no_newer_version() {
            mock.rowMore = { health: true, read: "5" }
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            fields()
            tap(one(overlay(), "healthBox"))
            mock.rowMore = { health: true, read: "6" }
            mock.refuses = "Not an amount."
            mock.wrote = ""
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1 && one(overlay(), "dialogMain").enabled, 2000)
            wait(60)
            verify(!one(overlay(), "healthBox").checked)
            mock.refuses = ""
            mock.rowNow = "6"
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 2, 2000)
            compare(mock.calls[1].args.generation, "5")
            tryVerify(() => one(overlay(), "healthBox").checked, 2000, "changed elsewhere: asked again")
        }

        // Ticked, then hidden by a marked field once filled: what was ticked goes with the Save.
        function test_a_mark_ticked_under_another_is_sent() {
            mock.rowMore = { read: "5" }
            mock.rowFields = [{ id: "skin", name: "Skin", type: "line", unit: "", value: null, words: "", says: "", choices: [], health_by: "Health, by “Skin”" }]
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            tap(one(overlay(), "healthBox"))
            const skin = one(overlay(), "clientFieldLine")
            skin.text = "Dry"
            skin.textEdited()
            one(overlay(), "healthBy")
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1)
            compare([mock.calls[0].args.health, mock.calls[0].args.fields.skin], [true, "Dry"])
        }

        // A record's; a marked field once filled, or its kind, says it in its place.
        function test_a_record_is_marked_in_its_form() {
            mock.rowMore = { read: "18446744073709551612" }
            mock.rowFields = [{ id: "what", name: "What", type: "line", unit: "", value: "Peeling", words: "Peeling", says: "", choices: [] }, { id: "skin", name: "Skin", type: "line", unit: "", value: null, words: "", says: "", choices: [], health_by: "Health, by “Skin”" }]
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            const box = one(overlay(), "healthBox")
            tap(box)
            mock.refuses = "Changed elsewhere."
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1 && one(overlay(), "dialogMain").enabled, 2000)
            compare([mock.calls[0].args.health, mock.calls[0].args.generation], [true, undefined], "set on over whatever is there")
            verify(box.checked, "refused: kept in the form")
            const skin = all(all(overlay(), "clientField")[1], "clientFieldLine")[0]
            skin.text = "Dry"
            skin.textEdited()
            compare(one(overlay(), "healthBy").text, "Health, by “Skin”")
            skin.text = " "
            skin.textEdited()
            tryVerify(() => all(overlay(), "healthBox").length === 1, 2000, "emptied, no longer")
            pressed("dialogCancel")
            tryVerify(() => all(overlay(), "clientField").length === 0, 2000)
            mock.refuses = ""
            mock.rowMore = { health: true, health_by: "Health, as every “Treatment”", read: "9" }
            page.openRow("c-1", "treatment", "r-1", null)
            tryVerify(() => all(overlay(), "healthBy").length === 1 && one(overlay(), "healthBy").text === "Health, as every “Treatment”", 2000)
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 2)
            verify(mock.calls[1].args.health === undefined && mock.calls[1].args.generation === undefined)
        }
        // Written, its tie refused: the mark is not sent a second time over a version of before.
        function test_a_mark_written_is_not_sent_again() {
            const page = made()
            page.open("c-1")
            tap(one(page, "clientSession"))
            fields()
            tap(one(overlay(), "healthBox"))
            mock.refuses = "Not tied."
            mock.wrote = "r-9"
            pressed("dialogMain")
            tryVerify(() => mock.calls.length === 1 && one(overlay(), "dialogMain").enabled, 2000)
            compare(mock.calls[0].args.health, true)
            mock.refuses = ""
            pressed("dialogMain")
            compare([mock.calls[1].args.id, mock.calls[1].args.health], ["r-9", undefined])
        }

        // What a file holding a health mark asks: the question in the page's settings, then the day agreed on their card; else nothing.
        function test_the_question_has_its_way_in() {
            const page = made()
            page.open("c-1")
            one(page, "clientRecord")
            compare(all(page, "clientHealthAsks").length, 0)
            page.file = Object.assign({}, page.file, { asks: "agreed" })
            const asks = one(page, "clientHealthAsks")
            compare(asks.text, "clients-agreed-note")
            tap(asks)
            compare([shell.opened[0].kind, shell.opened[0].itemId], ["client", "c-1"])
            page.file = Object.assign({}, page.file, { asks: "profession" })
            compare(asks.text, "clients-health-profession")
            tap(asks)
            compare(shell.opened.length, 1, "no card: the page's settings")
            // Noted first, so that the question has its place there.
            compare(mock.calls.map(c => c.act), ["health-asked"])
            // What the answer opens is done before the page goes.
            wait(50)
        }

        // Whether something of a client's file is in sight, which keeps Sioul's picture out of a phone's Recents.
        function test_a_file_in_sight_is_known() {
            const page = made()
            verify(!page.fileShown, "the appointments of today")
            page.tab = "all"
            verify(!page.fileShown, "the clients' names")
            page.open("c-1")
            verify(page.fileShown, "a client's page, before it came")
            page.back()
            verify(!page.fileShown)
            page.search("peeling")
            one(page, "clientsFound")
            verify(page.fileShown, "what a search found")
            page.search("")
            verify(!page.fileShown)
            page.tab = "count"
            tryVerify(() => page.fileShown, 2000, "the answer of Count")
            page.tab = "today"
            verify(!page.fileShown)
            page.openNote("c-1", "n-1", "")
            verify(page.fileShown, "a note's form")
            page.visible = false
            verify(page.fileShown, "over another page too")
            pressed("dialogCancel")
            tryVerify(() => !page.fileShown, 2000)
            page.visible = true
            page.openRow("c-1", "treatment", "r-1", null)
            verify(page.fileShown, "a record's form")
            pressed("dialogCancel")
            tryVerify(() => !page.fileShown, 2000)
            page.open("c-1")
            page.visible = false
            verify(!page.fileShown, "left open on another page's turn")
        }

        // A value its field no longer takes is shown where its editor can't, and not sent untouched.
        function test_a_value_written_before_shows_under_its_field() {
            const before = (id, type, more) => Object.assign({ id: id, name: id, type: type, unit: "", value: "Rough", words: "Rough", says: "as written before", choices: [{ id: "dry", name: "Dry" }] }, more)
            mock.rowFields = [before("a", "line"), before("b", "choice"), before("c", "choices"), before("d", "yes-no"), before("e", "day"), before("f", "text"), before("g", "choice", { value: ["dry"], words: "Dry", says: "" })]
            const page = made()
            page.openRow("c-1", "treatment", "r-1", null)
            const form = fields()
            compare(form.map(f => all(f, "clientFieldSays").map(l => l.text).join()), ["as written before", "Rough  ·  as written before", "Rough  ·  as written before", "Rough  ·  as written before", "Rough  ·  as written before", "as written before", ""])
            compare(all(form[0], "clientFieldLine")[0].text, "Rough")
            compare(all(form[6], "clientFieldChoice")[0].currentText, "Dry")
            all(form[0], "clientFieldLine")[0].text = "Soft"
            all(form[0], "clientFieldLine")[0].textEdited()
            pressed("dialogMain")
            compare(JSON.stringify(mock.calls[0].args.fields), JSON.stringify({ a: "Soft" }))
        }

        // On a phone, the client open takes the page; Back gives the list again; nothing past the edge.
        function test_a_phone_shows_one_at_a_time() {
            root.width = 412
            shell.compact = true
            const page = made()
            verify(all(page, "clientsHead").length === 1)
            page.open("c-1")
            one(page, "clientName")
            compare(all(page, "clientsHead").length, 0)
            verify(page.canGoBack)
            for (const name of ["clientName", "clientRecord", "clientNote", "clientAttachmentMenu", "clientMenu", "clientAttach", "clientTemplates"]) {
                const item = one(page, name)
                const right = item.mapToItem(page, item.width, 0).x
                verify(right <= page.width + 0.5, name + " ends at " + right)
            }
            // What is refused is said there too: the lists, which say it on a computer, are not shown.
            mock.refuses = "Kept until 2030."
            page.askErase()
            compare(one(page, "clientProblem").text, "Kept until 2030.")
            compare(all(page, "clientsProblem").length, 0)
            page.back()
            compare(all(page, "clientsHead").length, 1)
        }

        // Let go and made again (PageKeeper.qml): the client open, the tab and the words given back.
        // Alone, the head stands over its list, in the page's column; beside a client open, it takes its side.
        function test_the_head_lines_up_with_its_list() {
            const page = made()
            page.tab = "all"
            const left = item => item.mapToItem(page, 0, 0).x
            tryVerify(() => Math.abs(left(one(page, "clientsHead")) - left(all(page, "clientsRow")[0])) <= 1, 2000, "the head over the list")
            verify(one(page, "clientsHead").width <= 720)
            page.open("c-1")
            tryVerify(() => left(one(page, "clientsHead")) < 40, 2000, "at the left, the client beside it")
        }
        function test_the_page_comes_back_as_it_was() {
            const page = made()
            page.tab = "all"
            page.open("c-1")
            const state = page.keptState()
            const again = made()
            again.restoreState(state)
            compare(again.tab, "all")
            compare(again.openId, "c-1")
            tryVerify(() => again.file !== null, 2000)
        }
    }
}
