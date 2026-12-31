// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Porch's sections and rows (PorchSection.qml, NoticeRow.qml, in
// PorchPage.qml), on a stand-in for Sioul and its window: a section folds
// and unfolds by its title, its folding kept on this device and read again;
// a folded-by-default one opens by hand; a section with nothing new is not
// there; a row's Dismiss and Mark read hand its notices to Rust's words at
// once, the row gone at once, ten seconds to undo, Undo taking the word back
// and the row back; a row dismissed on another device (the view read again)
// is gone; a message's row menu offering each act once, every act it offered
// before 13 December 2026 still there. What the words are and how they
// travel is tested in sioul-core (notices.rs). Fiction only. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1100
    height: 900

    Theme {
        id: testTheme
    }

    // Made up: no real address, no real message.
    function message(n, subject, state) {
        return { key: "/stand-in/mail/alice/cur/17770000" + n + ".U1-" + n + ".sioul:2,", uri: "mid:m" + n + "@example.org", account: "alice", sender: "Ana " + n, address: "ana@example.org",
                 trust: "", trust_level: "verified", subject: subject, date: "", preview: "", reasons: [], attachments: [], screener: false, summary: "", checks: "",
                 notice: { id: "mail:alice:000000000000000" + n, kind: "mail", who: "Ana " + n, what: subject, when: "Wed 4 Nov 09:1" + n, readable: true, state: { mark: state || "new", at: 0, device: "" } } }
    }
    // A row of From your phone from a phone's history (`calls::history_lines`): a missed call, or a call of yours that did not reach them.
    function call(kind, who) {
        return { ids: ["1793000000000-+33199001234-" + who], kind: kind, text: "", number: "01 99 00 12 34", dial: "+33199001234", known: true, hidden: false,
                 doubt: "", message: null, why: "", again: "", targets: [],
                 notice: { id: "call:phone-1:" + who, kind: "call", who: who, what: kind === "missed" ? "Missed call at 09:30" : "Your call at 14:10 was not answered",
                           when: "Wed 4 Nov 14:10", readable: false, state: { mark: "new", at: 0, device: "" } } }
    }
    function porchWith(people, filed) {
        return JSON.stringify({
            open: true, closed: null, summary: "", status: "", all: false, right_now: [],
            lanes: [{ key: "people", title: "From people you know", folded: false, counted: true, about: "From people you know.", rules: ["Anyone in your address books comes here."], settings: "", items: people },
                    { key: "filed", title: "Filed", folded: true, counted: true, about: "Newsletters.", rules: [], settings: "", items: filed }]
        })
    }

    QtObject {
        id: mock

        // The acts asked on a message ([key, action, target]), newest last.
        property var actsDone: []
        function act(key, action, target) {
            mock.actsDone = mock.actsDone.concat([[key, action, target]])
        }

        property string porch: root.porchWith([root.message(1, "The plan"), root.message(2, "Lunch")], [root.message(3, "A newsletter")])
        property string status: ""
        property string overlaps: "[]"
        property string missedView: "[]"
        // The calls' rows `calls::view` gives.
        property var callLines: []
        // The agenda's conflicts as rows (`notices::agenda_rows`), and the answers given.
        property var agendaRows: []
        property var conflictAnswers: []
        // The conflicts' rows asked of a slow worker, by key (`agendaSlow`).
        property bool agendaSlow: false
        property var agendaLater: []
        // What the window asked of the notices, in order: [verb, args].
        property var asked: []
        // A Done that the store does not write (review 100 R100-9).
        property bool doneFails: false
        property var flags: ({})
        // This device's training on the Porch (`spam::card`), and the card put away: [turn_on].
        property string invite: ""
        property var settingsSet: []
        property string learn: ""
        property var learnAway: []

        signal shareWithheldBack(string problem)
        signal sitesChanged()
        signal lettersChanged()
        signal messageRead(string key, string reading, string invitation)

        function text(key) {
            return ({ "notice-dismiss": "Dismiss", "notice-read": "Mark read", "ui-undo": "Undo" })[key] || key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textArgs(key, args) {
            return key
        }
        function settings() {
            return "[]"
        }
        function spamCard() {
            return mock.learn
        }
        function githubInvite() {
            return mock.invite
        }
        function setSetting(key, value) {
            mock.settingsSet = mock.settingsSet.concat([key + "=" + value])
            return ""
        }
        function spamCardAway(again) {
            mock.learnAway = mock.learnAway.concat([again])
            mock.learn = ""
            return ""
        }
        function viewFlag(name) {
            return mock.flags[name] === true
        }
        function setViewFlag(name, value) {
            const next = Object.assign({}, mock.flags)
            next[name] = value
            mock.flags = next
        }
        function uriOf(kind, key) {
            return ""
        }
        // Add…'s entries for a message (`work::add_offers`), as sioul_core::adding gives
        // them for a sender not in your contacts with an attachment; the words made up.
        readonly property var mailOffers: ["task", "event", "letter", "note", "contact", "person", "client", "project", "paper", "contract", "movement", "budget", "invoice", "supply", "bookmark", "site"]
        function addOffers(source) {
            return JSON.parse(source).kind === "mail" ? JSON.stringify(mock.mailOffers.map(k => ({ kind: k, uses: "title", words: "add-" + k }))) : "[]"
        }
        function shareWithheld() {
            return "[]"
        }
        // The sharing's acts asked off the window's thread (`shareAct`, answered by `shareActed`):
        // null, the old door at once; a test sets a function that holds them. The answers the
        // Porch heard (`shareHeard`): Rust says those nowhere else.
        property var shareAct: null
        signal shareActed(string token, string problem)
        property var heardTokens: []
        function shareHeard(token) {
            mock.heardTokens = mock.heardTokens.concat([token])
        }
        function shareTakeOutWithheld(store) {
            return ""
        }
        function refreshHealth() {
        }
        function readMessage(key) {
        }
        // Acts made off the window's thread (`actOff`, answered by `actedOff`): null, the old
        // doors at once; a test sets a function that holds them.
        property var actOff: null
        signal actedOff(string token, string answer)
        function answerConflict(key, answer) {
            mock.conflictAnswers = mock.conflictAnswers.concat([[key, answer]])
            return JSON.stringify({ problem: "", open: answer === "move" ? "/cal/home/a.ics" : "" })
        }
        function setOverlapAside(keys) {
            return ""
        }
        function callsView() {
            return JSON.stringify({ lines: mock.callLines, phone: false, links: { tel: true, sms: true } })
        }
        // Answers made off the window's thread (`ask`, `answered`): given at once here.
        signal answered(string key, string answer)
        signal thingWritten(string token, string json)
        // As Rust's `ask_said`: the answer said again a moment later, even when unchanged.
        function askSaid(kind, json) {
            const answer = mock.ask(kind, json)
            Qt.callLater(() => mock.answered(kind + " " + json, answer))
            return answer
        }
        function ask(kind, json) {
            if (kind === "calls-view")
                return callsView()
            if (kind === "phone-messages-view")
                return phoneMessages("view", "{}")
            if (kind === "notices-view")
                return notices("view", "{}")
            // The agenda's conflicts as rows, by the overlaps: said again a moment later, as
            // asked.rs says an answer that changed.
            if (kind === "notices-agenda") {
                const rows = notices("agenda", json)
                // A worker slow to answer: nothing kept for a new key, its answer said by the test.
                if (mock.agendaSlow) {
                    mock.agendaLater = mock.agendaLater.concat([kind + " " + json])
                    return ""
                }
                Qt.callLater(() => mock.answered(kind + " " + json, rows))
                return rows
            }
            // The Porch's cards, asked off the window's thread (implementer 97).
            if (kind === "github-invite")
                return JSON.stringify({ text: githubInvite() })
            if (kind === "topics-card")
                return JSON.stringify({ text: typeof mock.topicsCard === "function" ? mock.topicsCard() : "" })
            if (kind === "spam-card")
                return JSON.stringify({ said: spamCard() })
            if (kind === "share-withheld")
                return shareWithheld()
            if (kind === "persons-made") {
                mock.madeAsks += 1
                return mock.made
            }
            return ""
        }
        // The Porch's card of the persons made (`persons-made`), asked; the old synchronous reader
        // counted, never to be called (review 63 R63-10).
        property string made: "[]"
        property int madeAsks: 0
        property int madeReadHere: 0
        function personsMade() {
            mock.madeReadHere += 1
            return mock.made
        }
        function phoneMessages(verb, json) {
            return JSON.stringify({ lines: [], notices: [] })
        }
        function lettersFolder() {
            return ""
        }
        // `notices::call`: the word said answers its time, to take it back.
        function notices(verb, json) {
            const args = JSON.parse(json)
            if (verb === "view")
                return JSON.stringify({ sites: [], money: [], letters: [] })
            if (verb === "agenda")
                return JSON.stringify(mock.agendaRows)
            mock.asked = mock.asked.concat([[verb, args]])
            if (verb === "undo")
                return JSON.stringify({ said: "", at: 0 })
            if (verb === "done" && mock.doneFails)
                return JSON.stringify({ said: "The notices could not be written.", at: 0 })
            return JSON.stringify({ said: verb === "read" ? "Marked read on each of your devices." : "Dismissed on each of your devices.", at: 1793000000000 + mock.asked.length, mark: verb === "read" ? "read" : "dismissed" })
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property int page: 0
        property var moment: ({ sleep: false })

        function openMail(ref) {
        }
        // What the Porch opened, in order.
        property var openedThings: []

        function openThing(item) {
            fakeWindow.openedThings = fakeWindow.openedThings.concat([item])
        }
        function copy(text) {
        }
        // What "Link to…" was asked for, newest last.
        property var linked: []
        function linkFrom(source) {
            fakeWindow.linked = fakeWindow.linked.concat([source])
        }
        // What "For future mail like this one…" asked: the message's file.
        property var rules: []
        function ruleFromMail(key) {
            fakeWindow.rules = fakeWindow.rules.concat([key])
        }
        function openSite(site) {
        }
        function askDose(dose) {
        }
        function joinDevices() {
        }
        function showParameters() {
        }
    }

    PorchPage {
        id: porch

        anchors.fill: parent
        sioul: mock
        theme: testTheme
        window: fakeWindow
    }

    // A Porch of its own, made in a test: what its first layout says is heard there.
    Component {
        id: porchComponent

        PorchPage {
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    TestCase {
        name: "PorchSections"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item) && found.indexOf(item) < 0)
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, found)
            if (item.contentItem && item.contentItem !== item)
                all(item.contentItem, test, found)
            return found
        }
        function section(key) {
            return all(porch, i => i.key === key && typeof i.toggle === "function" && typeof i.unfold === "function")[0] || null
        }
        // The rows shown, by who.
        function rows(under) {
            return all(under, i => i.visible && i.notice !== undefined && i.notice !== null && typeof i.dismissPressed === "function").map(r => r.notice.who)
        }
        function named(under, name) {
            return all(under, i => i.visible && i.objectName === name)
        }

        function init() {
            mock.actOff = null
            mock.agendaSlow = false
            mock.agendaLater = []
            mock.asked = []
            mock.doneFails = false
            mock.flags = {}
            mock.callLines = []
            mock.agendaRows = []
            mock.conflictAnswers = []
            fakeWindow.openedThings = []
            mock.porch = root.porchWith([root.message(1, "The plan"), root.message(2, "Lunch")], [root.message(3, "A newsletter")])
            porch.gone = {}
            porch.lastSaid = null
            porch.porchText = mock.porch
            const people = section("people")
            if (people !== null)
                people.turned = false
            const filed = section("filed")
            if (filed !== null)
                filed.turned = false
            wait(50)
        }

        // A message's row menu (⋮, a right click, a long press) offers each act once (13
        // December 2026): Mark read, Dismiss, "For future mail like this one…" where a rule
        // sees the message, Add ▸, which makes something new and no rule any more, and Link
        // to…; every act it offered before is still there. A message no rule sees (held,
        // or a row that does not say) offers no rule.
        function rowMenuActs(who) {
            const row = all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.showMenu === "function")[0]
            verify(row !== undefined, who + "'s row")
            row.showMenu(null)
            let first = null
            tryVerify(() => (first = all(porch.Overlay.overlay, i => i.objectName === "act:dismiss" && i.visible && i.triggered !== undefined)[0] || null) !== null)
            const menu = first.menu
            const out = { acts: [], made: [], menu: menu }
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (!item || !item.visible || item.triggered === undefined)
                    continue
                if (item.subMenu) {
                    for (let j = 0; j < item.subMenu.count; ++j)
                        out.made.push(item.subMenu.itemAt(j).objectName)
                } else {
                    out.acts.push(item.objectName)
                }
            }
            return out
        }
        // The persons made from older texts are asked off the window's thread (`persons-made`,
        // review 63 R63-10): the card shows their answer; nothing is read on the window's thread.
        function test_the_persons_made_are_asked_off_the_window_s_thread() {
            mock.made = JSON.stringify([{ id: "p-lea", name: "Léa", from: "the agenda “Léa”" }])
            mock.madeAsks = 0
            mock.madeReadHere = 0
            const page = createTemporaryObject(porchComponent, root, { width: 600, height: 800 })
            verify(mock.madeAsks > 0, "asked as the Porch opens")
            tryVerify(() => page.personsMade.length === 1, 2000)
            compare(page.personsMade[0].name, "Léa")
            compare(mock.madeReadHere, 0, "nothing read on the window's thread")
            mock.made = "[]"
        }

        // The state a row shows, chosen again from its menu: Legitimate, or Spam your filter already
        // moved into Junk, asks nothing; Spam on a message it only flagged (struck on the Porch, still
        // in the inbox) moves it into Junk, and Usurped on one in the Forged lane into its folder, as
        // the card does (`standing::act`). Before, the row did nothing (found 27 Dec 2026).
        function test_the_state_shown_chosen_again_moves_what_does_not_lie_there() {
            mock.actsDone = []
            const flagged = Object.assign(root.message(4, "Win a cruise"), { standing: "spam", moved: false })
            porch.setStanding(flagged, "spam")
            compare(JSON.stringify(mock.actsDone), JSON.stringify([[flagged.key, "spam", ""]]), "flagged only: into Junk")
            const moved = Object.assign(root.message(5, "Cheap watches"), { standing: "spam", moved: true })
            porch.setStanding(moved, "spam")
            compare(mock.actsDone.length, 1, "moved into Junk already: nothing more")
            const kept = Object.assign(root.message(6, "The plan"), { standing: "legitimate" })
            porch.setStanding(kept, "legitimate")
            compare(mock.actsDone.length, 1, "legitimate shown, legitimate chosen: nothing")
            const forged = Object.assign(root.message(7, "Your bank"), { standing: "usurped" })
            porch.setStanding(forged, "usurped")
            compare(JSON.stringify(mock.actsDone[1]), JSON.stringify([forged.key, "forged", ""]), "usurped, still in its lane: into its folder")
            porch.setStanding(moved, "legitimate")
            compare(JSON.stringify(mock.actsDone[2]), JSON.stringify([moved.key, "not-spam", ""]), "another state: its act, as before")
            mock.actsDone = []
        }

        // The row's ⋮ ticks the state the row shows, as the card and the Mail rows tick it (15cg,
        // 27 Dec 2026): before, Legitimate, Usurped and Spam came unticked. A press of the one
        // ticked that changes nothing leaves it ticked; another state's press leaves the tick
        // where the row says until the row changes.
        function test_a_message_s_row_menu_ticks_the_state_shown() {
            mock.actsDone = []
            const plain = root.message(1, "The plan")
            const spam = Object.assign(root.message(2, "Win a cruise"), { standing: "spam", moved: true })
            const forged = Object.assign(root.message(3, "Your bank"), { standing: "usurped" })
            mock.porch = root.porchWith([plain, spam, forged], [])
            porch.porchText = mock.porch
            wait(50)
            const ticks = who => {
                const got = rowMenuActs(who)
                const out = {}
                for (let i = 0; i < got.menu.count; ++i) {
                    const item = got.menu.itemAt(i)
                    if (item && /^act:state:/.test(item.objectName)) {
                        verify(item.checkable, item.objectName + " can be ticked")
                        out[item.objectName.slice("act:state:".length)] = item.checked
                    }
                }
                return { ticks: out, menu: got.menu }
            }
            const shut = menu => {
                if (menu.visible)
                    menu.close()
                tryVerify(() => !menu.visible)
            }
            let seen = ticks("Ana 1")
            compare(JSON.stringify(seen.ticks), JSON.stringify({ legitimate: true, usurped: false, spam: false }), "no state said: legitimate")
            // Legitimate again: nothing to do, still ticked.
            all(seen.menu, i => i.objectName === "act:state:legitimate")[0].triggered()
            compare(mock.actsDone.length, 0, "the state shown, chosen again: nothing")
            shut(seen.menu)
            seen = ticks("Ana 1")
            compare(seen.ticks.legitimate, true, "still ticked after a press that changed nothing")
            shut(seen.menu)
            seen = ticks("Ana 2")
            compare(JSON.stringify(seen.ticks), JSON.stringify({ legitimate: false, usurped: false, spam: true }))
            shut(seen.menu)
            seen = ticks("Ana 3")
            compare(JSON.stringify(seen.ticks), JSON.stringify({ legitimate: false, usurped: true, spam: false }))
            // Another state: its act; the tick stays with what the row says until the row is read again.
            all(seen.menu, i => i.objectName === "act:state:spam")[0].triggered()
            compare(JSON.stringify(mock.actsDone), JSON.stringify([[forged.key, "spam", ""]]))
            shut(seen.menu)
            seen = ticks("Ana 3")
            compare(JSON.stringify(seen.ticks), JSON.stringify({ legitimate: false, usurped: true, spam: false }), "the row not read again yet")
            shut(seen.menu)
            // The row read again, now spam: the tick follows.
            forged.standing = "spam"
            mock.porch = root.porchWith([plain, spam, forged], [])
            porch.porchText = mock.porch
            wait(50)
            seen = ticks("Ana 3")
            compare(JSON.stringify(seen.ticks), JSON.stringify({ legitimate: false, usurped: false, spam: true }), "read again: ticked as it says")
            shut(seen.menu)
            mock.actsDone = []
        }

        function test_a_message_s_row_offers_each_act_once() {
            const seen = root.message(1, "The plan")
            seen.held = false
            mock.porch = root.porchWith([seen, root.message(2, "Lunch")], [root.message(3, "A newsletter")])
            porch.porchText = mock.porch
            fakeWindow.rules = []
            wait(50)
            const got = rowMenuActs("Ana 1")
            for (const name of got.acts)
                verify(["act:state:legitimate", "act:state:usurped", "act:state:spam", "act:read", "act:dismiss", "act:rule", "act:link"].indexOf(name) >= 0, "the menu holds " + name + ": " + JSON.stringify(got.acts))
            // What the message is comes first (the mail rows' design, 16 December 2026): no button on the row.
            compare(got.acts.slice(0, 3), ["act:state:legitimate", "act:state:usurped", "act:state:spam"])
            for (const name of got.made)
                verify(/^add:/.test(name), "Add ▸ holds " + name)
            const every = got.acts.concat(got.made)
            const once = {}
            for (const name of every) {
                verify(once[name] === undefined, name + " twice: " + JSON.stringify(every))
                once[name] = true
            }
            // Every act of the row's menu at 3ffa0737, by its words then, and the act that does it now.
            for (const was of [["Mark read", "act:read"], ["Dismiss", "act:dismiss"], ["Make a rule from this…", "act:rule"],
                               ["Add ▸ A rule for mail like this one", "act:rule"], ["Add ▸ A task", "add:task"], ["Add ▸ A payment", "add:movement"], ["Link to…", "act:link"]])
                verify(every.indexOf(was[1]) >= 0, was[0] + " is still there, as " + was[1])
            const rule = all(porch.Overlay.overlay, i => i.objectName === "act:rule" && i.visible)[0]
            compare(rule.text, "mail-rule-like-this")
            rule.triggered()
            compare(fakeWindow.rules, [seen.key])
            if (got.menu.visible)
                got.menu.close()
            tryVerify(() => !got.menu.visible)
            // A message whose row does not say a rule sees it: no rule.
            const held = rowMenuActs("Ana 2")
            verify(held.acts.indexOf("act:rule") < 0 && held.made.indexOf("add:rule") < 0, "no rule: " + JSON.stringify({ acts: held.acts, made: held.made }))
            held.menu.close()
            tryVerify(() => !held.menu.visible)
        }

        // A message citing a project's conversation without being its: the project said on its
        // row, in words, and its row's Link to… carries the project to open the picker on.
        function test_a_message_citing_a_project_says_it_on_its_row() {
            const citing = Object.assign(root.message(1, "Re: Quote"), { cites_project: "lumen", cites_title: "Studio Lumen" })
            mock.porch = root.porchWith([citing, root.message(2, "Lunch")], [])
            porch.porchText = mock.porch
            wait(50)
            tryVerify(() => all(porch, i => i.visible && i.text === "reason-cites-project:Studio Lumen").length === 1, 2000, "said once, on its own row")
            fakeWindow.linked = []
            const got = rowMenuActs("Ana 1")
            const link = all(porch.Overlay.overlay, i => i.objectName === "act:link" && i.visible)[0]
            verify(link !== undefined, JSON.stringify(got.acts))
            link.triggered()
            compare(fakeWindow.linked.length, 1)
            compare(fakeWindow.linked[0].cites, "Studio Lumen", "opened on the project it cites")
            if (got.menu.visible)
                got.menu.close()
            tryVerify(() => !got.menu.visible)
            const other = rowMenuActs("Ana 2")
            all(porch.Overlay.overlay, i => i.objectName === "act:link" && i.visible)[0].triggered()
            compare(fakeWindow.linked[1].cites, "", "another message: every kind")
            if (other.menu.visible)
                other.menu.close()
            tryVerify(() => !other.menu.visible)
        }

        // Where the Porch stands (« Open until 17:00. ») is no row of its own: its ⚙ says it, beside
        // « Show all mail here, now », a rounded button, never a link (the owner's rules of 16 and 22
        // December 2026; the real profile's review of 24 December 2026).
        function test_where_the_porch_stands_is_said_by_its_settings_button() {
            const view = JSON.parse(root.porchWith([root.message(1, "The plan")], []))
            view.status = "Open until 17:00."
            porch.porchText = JSON.stringify(view)
            wait(50)
            const head = all(porch, i => i.objectName === "porchHead")[0]
            verify(head !== undefined && head.visible)
            // Review 40 R40-7: said in the head row's room, seen without a pointer; no line of its own.
            const said = all(porch, i => i.visible && i.text === "Open until 17:00.")
            compare(said.map(i => i.objectName), ["porchUntil"], "said once, in the head row")
            verify(said[0].parent === head, "in the row of ⚙, not a row of its own")
            const gear = all(head, i => i instanceof SettingsButton)[0]
            verify(gear !== undefined && gear.Accessible.description === "Open until 17:00." && gear.ToolTip.text.indexOf("Open until 17:00.") === 0, "its ⚙ says it")
            const showAll = all(head, i => i.objectName === "show-all-mail")[0]
            verify(showAll instanceof Button && showAll.visible, "an action: a button")
            porch.porchText = mock.porch
            wait(50)
        }

        // A section folds and unfolds by its title, and this device keeps it.
        function test_a_section_folds_and_keeps_it() {
            const people = section("people")
            verify(people !== null && people.visible)
            compare(rows(people), ["Ana 1", "Ana 2"])
            mouseClick(named(people, "sectionHeader")[0])
            verify(people.folded, "folded by its title")
            compare(rows(people), [], "its rows hidden")
            verify(mock.viewFlag("porch-folded.people"), "kept on this device")
            // Read again (the Porch made anew): still folded.
            people.turned = mock.viewFlag(people.flag)
            verify(people.folded)
            mouseClick(named(people, "sectionHeader")[0])
            verify(!people.folded)
            compare(rows(people), ["Ana 1", "Ana 2"])
        }

        // The headings stand out from their rows (the redesign of « now », choice 23): the
        // rulebook's look, larger and in the accent, a heading to screen readers, space above
        // them, the arrow before the words and the "?" right after them; the rows on one surface;
        // the rest of the line folds the section too.
        function test_the_headings_stand_out_from_their_rows() {
            const people = section("people")
            const heading = named(people, "sectionHeading")[0]
            const title = named(people, "sectionTitle")[0]
            compare(title.Accessible.role, Accessible.Heading)
            compare(title.font.pixelSize, 17)
            compare(title.font.weight, Font.DemiBold)
            compare(String(title.color), String(testTheme.accent))
            const surface = named(people, "sectionSurface")[0]
            compare(heading.y, 24, "24 points above the heading")
            compare(surface.y - (heading.y + heading.height), 6, "6 under it")
            const header = named(people, "sectionHeader")[0]
            const help = named(people, "sectionHelp")[0]
            const caret = all(header, i => i.iconName !== undefined && (i.text === "▾" || i.text === "▸"))[0]
            verify(caret.mapToItem(header, 0, 0).x < title.mapToItem(header, 0, 0).x, "the arrow before the words")
            const titleEnd = title.mapToItem(heading, title.implicitWidth, 0).x
            const helpAt = help.mapToItem(heading, 0, 0).x
            verify(helpAt >= titleEnd && helpAt - titleEnd < 40, "the \"?\" right after the words: " + titleEnd + " then " + helpAt)
            verify(surface.visible, "the rows on one surface")
            // A click past the "?" folds it too.
            const past = help.mapToItem(heading, help.width + 30, 0).x
            mouseClick(heading, past, heading.height / 2)
            verify(people.folded, "folded by a click at " + past + " of " + heading.width)
            verify(!surface.visible)
            mouseClick(heading, past, heading.height / 2)
            verify(!people.folded)
        }

        // Filed starts folded; opened by hand, it stays opened.
        function test_a_folded_section_opens_by_hand() {
            const filed = section("filed")
            verify(filed.folded)
            compare(rows(filed), [])
            mouseClick(named(filed, "sectionHeader")[0])
            verify(!filed.folded)
            verify(mock.viewFlag("porch-unfolded.filed"))
            compare(rows(filed), ["Ana 3"])
        }

        // Dismiss: the notice handed to Rust, the row gone at once; Undo takes the word back, the row back.
        function test_dismiss_then_undo() {
            const people = section("people")
            mouseClick(named(people, "dismissButton")[0])
            compare(mock.asked.length, 1)
            compare(mock.asked[0][0], "dismiss")
            compare(JSON.stringify(mock.asked[0][1]), JSON.stringify({ kind: "mail", ids: ["mail:alice:0000000000000001"], targets: [root.message(1, "The plan").key] }))
            wait(50)
            compare(rows(people), ["Ana 2"], "gone at once")
            const undo = named(porch, "noticeUndoButton")
            compare(undo.length, 1, "ten seconds to undo")
            mouseClick(undo[0])
            compare(mock.asked[1][0], "undo")
            compare([mock.asked[1][1].mark, mock.asked[1][1].at, mock.asked[1][1].ids[0]], ["dismissed", 1793000000001, "mail:alice:0000000000000001"])
            wait(50)
            compare(rows(people), ["Ana 1", "Ana 2"], "back")
            compare(named(porch, "noticeUndoButton").length, 0, "Undo gone with it")
        }

        // The words said of a row are written off the window's thread (`actOff` "notices"): the
        // row gone at once, nothing written before the answer, Undo once it comes; a word not
        // said brings the row back with why; Undo goes the same way.
        function test_a_word_is_said_off_the_window_s_thread() {
            const held = []
            mock.actOff = (token, act, json) => held.push({ token: token, act: act, args: JSON.parse(json) })
            const people = section("people")
            mouseClick(named(people, "dismissButton")[0])
            compare(held.map(h => h.act + " " + h.args.verb), ["notices dismiss"])
            compare(held[0].args.asked.ids, ["mail:alice:0000000000000001"])
            compare(mock.asked.length, 0, "the old door never called")
            wait(50)
            compare(rows(people), ["Ana 2"], "gone at once")
            compare(named(porch, "noticeUndoButton").length, 0, "Undo once it is said")
            mock.actedOff(held[0].token, JSON.stringify({ said: "Dismissed on each of your devices.", at: 1793000000009, mark: "dismissed" }))
            wait(50)
            const undo = named(porch, "noticeUndoButton")
            compare(undo.length, 1, "said: ten seconds to undo")
            mouseClick(undo[0])
            compare(held[1].act + " " + held[1].args.verb, "notices undo")
            compare([held[1].args.asked.mark, held[1].args.asked.at], ["dismissed", 1793000000009])
            wait(50)
            compare(rows(people), ["Ana 1", "Ana 2"], "back at once")
            // Not said: the row back, why in the status line.
            mock.status = ""
            mouseClick(named(people, "dismissButton")[1])
            wait(50)
            compare(rows(people), ["Ana 1"])
            mock.actedOff(held[2].token, JSON.stringify({ said: "The notices could not be written.", at: 0 }))
            wait(50)
            compare(rows(people), ["Ana 1", "Ana 2"], "not said: back")
            compare(mock.status, "The notices could not be written.")
            mock.status = ""
            mock.actOff = null
        }

        // Mark read: its message read too (its file handed as the item to read), the row gone; Undo unreads.
        function test_mark_read_then_undo() {
            const people = section("people")
            mouseClick(named(people, "readButton")[1])
            compare(mock.asked[0][0], "read")
            compare(mock.asked[0][1].targets, [root.message(2, "Lunch").key])
            wait(50)
            compare(rows(people), ["Ana 1"])
            mouseClick(named(porch, "noticeUndoButton")[0])
            compare(mock.asked[1][1].mark, "read")
            wait(50)
            compare(rows(people), ["Ana 1", "Ana 2"])
        }

        // The Undo line goes by itself after its ten seconds.
        function test_undo_goes_after_ten_seconds() {
            mouseClick(named(section("people"), "dismissButton")[0])
            wait(50)
            compare(named(porch, "noticeUndoButton").length, 1)
            tryCompare(porch, "lastSaid", null, 11000)
            compare(named(porch, "noticeUndoButton").length, 0)
            compare(rows(section("people")), ["Ana 2"], "still dismissed")
        }

        // Dismissed or read on another device: gone once the Porch is read again; a section with nothing new is not there.
        function test_a_word_said_elsewhere_and_an_empty_section() {
            mock.porch = root.porchWith([root.message(1, "The plan", "dismissed"), root.message(2, "Lunch", "read")], [root.message(3, "A newsletter")])
            porch.porchText = mock.porch
            wait(50)
            const people = section("people")
            verify(people === null || !people.visible, "no section with nothing new, no line saying so")
            verify(section("filed").visible)
        }

        // From a phone's history: a missed call says Text back, a call of yours that did not
        // reach them Text them, each with its call in the menu; no "Why?" without a reason.
        function test_calls_missed_or_not_reached_are_worded_by_their_kind() {
            mock.callLines = [root.call("missed", "Noa Linden"), root.call("unreached", "Ada")]
            mock.porch = root.porchWith([root.message(1, "The plan")], [])
            porch.porchText = mock.porch
            wait(50)
            const rowOf = who => all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.dismissPressed === "function")[0] || null
            const missed = rowOf("Noa Linden")
            const unreached = rowOf("Ada")
            verify(missed !== null && unreached !== null, "both rows in From your phone")
            compare(missed.mainText, "calls-text-back")
            compare(unreached.mainText, "calls-text-them")
            compare(missed.more.map(m => m.text).indexOf("calls-call-back") >= 0, true)
            compare(unreached.more.map(m => m.text).indexOf("calls-call-again") >= 0, true)
            compare(unreached.more.filter(m => m.id === "why").length, 0, "no reason to give")
        }

        // Two phones share their calls: each call's row says the phone it came to, by its number
        // ("on 01 99 00 12 34") or by its name (`calls::phone_words`, as `calls::view` gives the
        // row); a phone's name is outside words, drawn as plain text, its markup shown as written.
        function test_a_call_s_row_says_the_phone_it_came_to_in_plain_text() {
            const on = (row, what) => Object.assign({}, row, { notice: Object.assign({}, row.notice, { what: what }) })
            mock.callLines = [on(root.call("missed", "Noa Linden"), "Missed call at 09:30, on 01 99 00 12 34"), on(root.call("missed", "Ada"), "Missed call at 09:40, on your phone (<b>B7</b>)")]
            mock.porch = root.porchWith([root.message(1, "The plan")], [])
            porch.porchText = mock.porch
            wait(50)
            for (const what of ["Missed call at 09:30, on 01 99 00 12 34", "Missed call at 09:40, on your phone (<b>B7</b>)"]) {
                const labels = all(porch, i => i.visible && i.text === what && i.textFormat !== undefined)
                verify(labels.length > 0, "said in its row: " + what)
                verify(labels.every(l => l.textFormat === Text.PlainText), "drawn as plain text: " + what)
            }
        }

        // The agenda's conflict waiting for an answer: Move mine answers it and opens your own event at
        // that time; the row goes at once, said Done on every device; Keep both is in its menu.
        function test_a_conflict_is_answered_from_its_row() {
            const key = "/cal/home/a.ics@1794000000|/cal/home/b.ics@1794001800"
            mock.agendaRows = [{ ids: ["agenda:0123456789abcdef"], targets: [], notice: { id: "agenda:0123456789abcdef", kind: "agenda", who: "Dentist", what: "14:00 – 15:00 · At the same time as “Swimming”", when: "Thu 12 Nov", readable: false, state: { mark: "new", at: 0, device: "" } },
                                 conflict: { key: key, answers: ["move", "keep"], first: { key: "/cal/home/a.ics", start: 1794000000, title: "Dentist" }, second: { key: "/cal/home/b.ics", start: 1794001800, title: "Swimming" } } }]
            porch.agendaStamp += 1
            wait(50)
            const rowOf = who => all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.dismissPressed === "function")[0] || null
            const row = rowOf("Dentist")
            verify(row !== null, "the conflict is a row")
            compare(row.mainText, "conflict-move-mine")
            compare(row.more[0].text, "conflict-keep-both")
            row.mainPressed()
            compare(mock.conflictAnswers, [[key, "move"]])
            compare(fakeWindow.openedThings.length, 1)
            compare(fakeWindow.openedThings[0].key, "/cal/home/a.ics")
            compare(fakeWindow.openedThings[0].start, 1794000000, "that time of it")
            const done = mock.asked.filter(a => a[0] === "done")
            compare(done.length, 1)
            compare(done[0][1].ids, ["agenda:0123456789abcdef"])
            wait(50)
            verify(rowOf("Dentist") === null, "gone at once")
        }

        // Review 98 R98-5: while a conflict's answer is being made, Move mine and Keep both wait,
        // and a second press makes nothing (one act, one Done, one event opened). A problem
        // gives the buttons back, the row kept; the answer then settles it once.
        function test_a_conflict_s_buttons_wait_for_their_answer() {
            const key = "/cal/home/a.ics@1794000000|/cal/home/b.ics@1794001800"
            const held = []
            mock.actOff = (token, act, json) => held.push({ token: token, act: act, args: JSON.parse(json) })
            mock.agendaRows = [{ ids: ["agenda:0123456789abcdef"], targets: [], notice: { id: "agenda:0123456789abcdef", kind: "agenda", who: "Dentist", what: "14:00 – 15:00 · At the same time as “Swimming”", when: "Thu 12 Nov", readable: false, state: { mark: "new", at: 0, device: "" } },
                                 conflict: { key: key, answers: ["move", "keep"], first: { key: "/cal/home/a.ics", start: 1794000000, title: "Dentist" }, second: { key: "/cal/home/b.ics", start: 1794001800, title: "Swimming" } } }]
            porch.agendaStamp += 1
            wait(50)
            const rowOf = who => all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.dismissPressed === "function")[0] || null
            const mainOf = row => all(row, i => i.visible && i.text === "conflict-move-mine" && i.clicked !== undefined)[0]
            let row = rowOf("Dentist")
            verify(!row.acting && mainOf(row).enabled && row.more[0].enabled !== false, "nothing asked: free")
            row.mainPressed()
            row.mainPressed()
            row.chosen("keep")
            compare(held.map(h => h.act + " " + h.args.answer), ["conflict move"], "asked once")
            const dones = () => held.filter(h => h.act === "notices" && h.args.verb === "done")
            verify(row.acting && !mainOf(row).enabled, "Move mine waits")
            compare(row.more[0].enabled, false, "Keep both waits")
            compare(fakeWindow.openedThings.length, 0, "nothing opened before the answer")
            // Refused: the row stays, its buttons free again, said.
            mock.actedOff(held[0].token, JSON.stringify({ problem: "conflict-refused", open: "" }))
            wait(50)
            row = rowOf("Dentist")
            verify(row !== null && !row.acting && mainOf(row).enabled, "a problem gives the buttons back")
            compare(mock.status, "conflict-refused")
            compare(dones().length, 0, "no Done for a refusal")
            // Asked again, answered: one Done, one event opened, the row gone.
            row.mainPressed()
            row.mainPressed()
            compare(held.length, 2, "asked once more")
            mock.actedOff(held[1].token, JSON.stringify({ problem: "", open: "/cal/home/a.ics" }))
            mock.actedOff(held[1].token, JSON.stringify({ problem: "", open: "/cal/home/a.ics" }))
            compare(fakeWindow.openedThings.length, 1, "opened once")
            compare(dones().length, 1, "one Done, off the window's thread")
            compare(dones()[0].args.asked.ids, ["agenda:0123456789abcdef"])
            wait(50)
            verify(rowOf("Dentist") === null, "gone once answered")
            compare(porch.conflictsAsked, ({}), "nothing left waiting")
            // Review 100 R100-3: its Done not written: the row back, why said, no Undo.
            porch.lastSaid = null
            mock.actedOff(dones()[0].token, JSON.stringify({ said: "The notices could not be written.", at: 0 }))
            wait(50)
            verify(rowOf("Dentist") !== null, "a Done not written: the row back")
            compare(mock.status, "The notices could not be written.")
            compare(porch.lastSaid, null, "no Undo for it")
            mock.actOff = null
            mock.status = ""
        }

        // Review 100 R100-2: when the agenda's overlaps change, the conflicts' rows shown stay
        // until the new answer comes (asked of a new key, nothing kept for it): the section never
        // empties meanwhile, and the mail lanes below it never jump.
        function test_the_agenda_s_rows_stay_until_the_new_answer() {
            const key = "/cal/home/a.ics@1794000000|/cal/home/b.ics@1794001800"
            mock.agendaRows = [{ ids: ["agenda:0123456789abcdef"], targets: [], notice: { id: "agenda:0123456789abcdef", kind: "agenda", who: "Dentist", what: "14:00 – 15:00 · At the same time as “Swimming”", when: "Thu 12 Nov", readable: false, state: { mark: "new", at: 0, device: "" } },
                                 conflict: { key: key, answers: ["move", "keep"], first: { key: "/cal/home/a.ics", start: 1794000000, title: "Dentist" }, second: { key: "/cal/home/b.ics", start: 1794001800, title: "Swimming" } } }]
            porch.agendaStamp += 1
            wait(50)
            const rowOf = who => all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.dismissPressed === "function")[0] || null
            verify(rowOf("Dentist") !== null, "the conflict shown")
            const before = mock.overlaps
            mock.agendaSlow = true
            mock.overlaps = JSON.stringify([{ key: key, kind: "pair" }])
            wait(50)
            compare(mock.agendaLater.length, 1, "asked again for the new overlaps")
            verify(rowOf("Dentist") !== null, "kept until the new answer")
            mock.agendaRows = []
            mock.answered(mock.agendaLater[0], "[]")
            wait(50)
            verify(rowOf("Dentist") === null, "the new answer shown")
            mock.agendaSlow = false
            mock.overlaps = before
            mock.agendaRows = []
            wait(50)
        }

        // Review 100 R100-7: a conflict dismissed, the minute's read saying it dismissed, then
        // Undo: the conflicts are read again at once (said even when unchanged), so the row
        // comes back now, not at the next minute's read.
        function test_undo_of_a_conflict_s_word_brings_its_row_back_at_once() {
            const key = "/cal/home/a.ics@1794000000|/cal/home/b.ics@1794001800"
            const rowFor = mark => ({ ids: ["agenda:0123456789abcdef"], targets: [], notice: { id: "agenda:0123456789abcdef", kind: "agenda", who: "Dentist", what: "14:00 – 15:00 · At the same time as “Swimming”", when: "Thu 12 Nov", readable: false, state: { mark: mark, at: 0, device: "" } },
                                      conflict: { key: key, answers: ["move", "keep"], first: { key: "/cal/home/a.ics", start: 1794000000, title: "Dentist" }, second: { key: "/cal/home/b.ics", start: 1794001800, title: "Swimming" } } })
            const rowOf = who => all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.dismissPressed === "function")[0] || null
            mock.agendaRows = [rowFor("new")]
            porch.agendaStamp += 1
            wait(50)
            const row = rowOf("Dentist")
            verify(row !== null, "the conflict shown")
            row.dismissPressed()
            wait(50)
            verify(rowOf("Dentist") === null, "dismissed: gone at once")
            verify(porch.lastSaid !== null, "Undo offered")
            compare(porch.lastSaid.asked.kind, "agenda")
            // The minute's read comes before Undo: the conflict said dismissed.
            mock.agendaRows = [rowFor("dismissed")]
            porch.agendaStamp += 1
            wait(50)
            verify(rowOf("Dentist") === null, "read dismissed")
            // Undo takes the word back: the store reads the conflict new again.
            mock.agendaRows = [rowFor("new")]
            porch.undo()
            compare(mock.asked.filter(a => a[0] === "undo").length, 1, "the word taken back")
            wait(50)
            verify(rowOf("Dentist") !== null, "the row back at once")
            mock.agendaRows = []
            porch.agendaStamp += 1
            wait(50)
        }

        // Review 100 R100-9: a conflict's Done answered at once (a stand-in without `actOff`)
        // and not written brings its row back: the row is gone before the Done is asked.
        function test_a_conflict_s_done_not_written_at_once_brings_its_row_back() {
            const key = "/cal/home/a.ics@1794000000|/cal/home/b.ics@1794001800"
            mock.agendaRows = [{ ids: ["agenda:0123456789abcdef"], targets: [], notice: { id: "agenda:0123456789abcdef", kind: "agenda", who: "Dentist", what: "14:00 – 15:00 · At the same time as “Swimming”", when: "Thu 12 Nov", readable: false, state: { mark: "new", at: 0, device: "" } },
                                 conflict: { key: key, answers: ["move", "keep"], first: { key: "/cal/home/a.ics", start: 1794000000, title: "Dentist" }, second: { key: "/cal/home/b.ics", start: 1794001800, title: "Swimming" } } }]
            porch.agendaStamp += 1
            wait(50)
            const rowOf = who => all(porch, i => i.visible && i.notice !== undefined && i.notice !== null && i.notice.who === who && typeof i.dismissPressed === "function")[0] || null
            verify(rowOf("Dentist") !== null, "the conflict shown")
            mock.doneFails = true
            rowOf("Dentist").mainPressed()
            compare(mock.asked.filter(a => a[0] === "done").length, 1, "its Done asked")
            wait(50)
            verify(rowOf("Dentist") !== null, "a Done not written: the row back")
            compare(mock.status, "The notices could not be written.")
            compare(porch.lastSaid, null, "no Undo for it")
            mock.doneFails = false
            mock.status = ""
            mock.agendaRows = []
            porch.agendaStamp += 1
            wait(50)
        }

        // Review 100 R100-1: the withheld card's « Take them out now » is said under its own
        // button, heard (the status line says nothing); « Leave » waits with it, so the card
        // never goes before its answer.
        function test_a_withheld_card_s_refusal_is_said_under_its_button() {
            const held = []
            mock.shareAct = (token, name, json) => held.push({ token: token, name: name, args: JSON.parse(json) })
            mock.heardTokens = []
            porch.withheldProblem = ""
            porch.withheld = [{ store: "files/notes/", key: "porch-withheld-said:files/notes/:1790000000000", text: "23 files went from your notes here at once.", leaves: "They leave your other devices by themselves in 14 days.", size: "" }]
            wait(50)
            const take = all(porch, i => i.visible && i.text === "porch-withheld-take-out" && i.clicked !== undefined)[0]
            const leave = named(porch, "withheldLeave")[0]
            const putBack = named(porch, "withheldPutBack")[0]
            verify(take.enabled && leave.enabled && putBack.enabled, "nothing asked: free")
            take.clicked()
            compare(held.map(h => h.name + " " + h.args.store), ["withheld-out files/notes/"])
            verify(!take.enabled && !leave.enabled, "both wait for its answer")
            // Review 100 R100-8: « Put them back » waits too, so the card never goes before the answer.
            verify(!putBack.enabled, "Put them back waits for its answer")
            mock.shareActed(held[0].token, "share-withheld-refused")
            compare(mock.heardTokens, [held[0].token], "heard: the status line leaves it to the card")
            compare(porch.withheldProblem, "share-withheld-refused", "said under its button")
            verify(take.enabled && leave.enabled && putBack.enabled, "answered: free again")
            verify(porch.withheld.length === 1, "the card stays")
            porch.withheld = []
            porch.withheldProblem = ""
            mock.shareAct = null
        }

        // This device's training, said once (docs/spam-filter.md, "Every device trains its
        // own"): the guard that stopped one too long, with "Try again"; the first
        // training's time, with "Leave as is" alone; nothing when there is nothing to say.
        function test_the_training_is_said_once_with_its_switch() {
            const card = all(porch, i => i.objectName === "learnCard")[0]
            verify(card !== undefined && !card.visible, "nothing to say: no card")
            mock.learnAway = []
            mock.learn = JSON.stringify({ text: "Training on this device stopped: it ran past 30 minutes. It tries again once your mail has changed a lot, or when you ask.", guarded: true })
            card.look()
            wait(50)
            verify(card.visible)
            const on = named(card, "learnCardAgain")
            compare(on.length, 1, "Try again")
            mouseClick(on[0])
            wait(50)
            compare(mock.learnAway, [true])
            verify(!card.visible, "said once")
            mock.learn = JSON.stringify({ text: "Sioul learned from your mail on this device in 5 min.", guarded: false })
            card.look()
            wait(50)
            verify(card.visible && named(card, "learnCardAgain").length === 0, "no Try again after a first training")
            card.said = null
            mock.learn = ""
        }

        // Sioul's own GitHub connector was on: the invitation, its Enable asks the move, and
        // it is said again at the next look until the move was made.
        function test_github_s_invitation_is_said_once_and_enable_asks_the_move() {
            const card = all(porch, i => i.objectName === "githubInvite")[0]
            verify(card !== undefined && !card.visible, "nothing to say: no card")
            mock.invite = "GitHub now comes as an extension."
            card.look()
            wait(50)
            verify(card.visible)
            const enable = named(card, "githubInviteEnable")
            compare(enable.length, 1)
            mouseClick(enable[0])
            wait(50)
            compare(mock.settingsSet, ["github.move=true"], "Enable asks the move")
            verify(!card.visible, "gone for now")
            verify(!mock.viewFlag("github-invite-left"), "not put away for good: it comes back if the move did not happen")
            card.look()
            wait(50)
            verify(card.visible, "the move not made: said again at the next look")
            mock.invite = ""
            card.look()
            wait(50)
            verify(!card.visible, "the move made: nothing to say")
            mock.settingsSet = []
        }

        // PorchPage.qml's sections, from 22 December 2026 (61 times in a log): « Qt Quick
        // Layouts: Detected recursive rearrange » at every section. Made at a phone's width
        // and a computer's, widened and narrowed, its rows changed and a folded section
        // opened: never a section rearranged by what it holds.
        function test_a_section_is_laid_out_without_a_loop() {
            failOnWarning(/recursive rearrange|polish loop/)
            mock.porch = root.porchWith([root.message(1, "A subject long enough to wrap on a phone's narrow row, and longer still"), root.message(2, "Lunch")], [root.message(3, "A newsletter")])
            for (const width of [412, 1100]) {
                const page = createTemporaryObject(porchComponent, root, { width: width, height: 800 })
                page.porchText = mock.porch
                waitForRendering(page)
                const people = all(page, i => i.key === "people" && typeof i.toggle === "function")[0]
                verify(people !== undefined && people.visible, "its section")
                for (const w of [700, 412, 1100, width]) {
                    page.width = w
                    wait(30)
                }
                page.porchText = root.porchWith([root.message(1, "The plan"), root.message(2, "Lunch"), root.message(4, "Tea at four, and the rest of the afternoon")], [root.message(3, "A newsletter")])
                wait(30)
                const filed = all(page, i => i.key === "filed" && typeof i.toggle === "function")[0]
                filed.unfold()
                wait(30)
                filed.toggle()
                wait(30)
                filed.turned = false
                // The lanes made again with the new rows: the section is there, laid out.
                const again = all(page, i => i.key === "people" && typeof i.toggle === "function")[0]
                verify(again !== undefined && again.visible && again.height > 0)
            }
        }

        // The "?": its help once, in a tooltip; pressed, in its popup.
        function test_the_help_is_said_once() {
            const help = named(section("people"), "sectionHelp")
            compare(help.length, 1)
            verify(help[0].Accessible.description.indexOf("From people you know.") === 0, "what it holds, then how mail lands there")
            mouseClick(help[0])
            wait(100)
            verify(porch.helpItem() !== null && porch.helpItem().opened, "pressed: its popup")
            porch.closeHelp()
        }
    }
}
