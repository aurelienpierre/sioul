// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// No control flicks back after a change, wherever settings' rows live outside
// Settings and a page's ⚙ (PendingSettings.qml): Accounts' shared rows, the
// vault's card, a row on its own, Time for you's list, the rows Settings gives
// to its tabs (`pending`). A change is written later by the settings' writer;
// meanwhile another key's write makes the page read its rows again, and that
// reading still holds the old value: the switch must stay as pressed. A
// refusal puts the old value back. On a stand-in that answers its readings
// later (`ask`/`answered`), as the backend does, each reading made from the
// files as they were when it was asked, and said only when it changed unless
// asked to be said (`askSaid`), as asked.rs does. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 1600

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        readonly property string accounts: "[]"
        readonly property string found: ""
        readonly property string scouted: ""
        readonly property bool scouting: false
        readonly property bool formBusy: false
        readonly property string formError: ""
        property string status: ""
        // What the files hold: changed only once written (`writeNext`).
        property var stored: ({ "shared.one": false, "shared.two": false, "bitwarden.one": false, "bitwarden.two": false })
        // The changes asked, not written yet: [key, value].
        property var waiting: []
        // Readings asked, not answered yet: [key, answer made when asked, said even unchanged].
        property var readings: []
        // Key → the answer last said (asked.rs `kept`): an unchanged one is not said again to `ask`.
        property var kept: ({})
        // Key → what the writer writes instead of the value asked (a value normalised, or refused
        // in part: the files then hold something else than what was asked).
        property var normalised: ({})

        signal bitwardenAnswered(int ticket, string answer)
        signal bitwardenLocked
        signal keysChanged
        signal securityKeyChanged(string context, string state)
        signal accountAdded
        signal phoneAccountChosen(string name, string kind)
        signal accountPasswordDone(string id, string problem)
        signal settingWritten(string key, string problem)
        signal answered(string key, string answer)

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function viewFlag(name) {
            return false
        }
        function googleBuiltIn() {
            return false
        }
        function phoneAccounts() {
            return false
        }
        function historyWeeks() {
            return 2
        }
        function appPasswordFor(host) {
            return "{}"
        }
        function bitwardenState() {
            return "locked"
        }
        function row(key) {
            return { key: key, kind: "bool", label: key, help: "", value: mock.stored[key], choices: [], group: "", section: "", min: 0, max: 0, step: 1, unit: "" }
        }
        function settings(view) {
            if (view === "accounts")
                return JSON.stringify([mock.row("shared.one"), mock.row("shared.two")])
            if (view === "bitwarden")
                return JSON.stringify([mock.row("bitwarden.one"), mock.row("bitwarden.two")])
            return "[]"
        }
        // As asked.rs: "" at once, the answer later; made from the files as they are when asked.
        function ask(kind, args) {
            return mock.asking(kind, args, false)
        }
        function askSaid(kind, args) {
            return mock.asking(kind, args, true)
        }
        function asking(kind, args, said) {
            const answer = kind === "settings-accounts" ? mock.settings("accounts") : kind === "settings-bitwarden" ? mock.settings("bitwarden") : kind === "accounts" ? "[]" : kind === "refused-counts" ? "{}" : ""
            if (answer !== "")
                mock.readings = mock.readings.concat([[kind + " " + args, answer, said]])
            return ""
        }
        // A reading made: said when it changed, or when asked to be said.
        function say(key, answer, said) {
            if (!said && mock.kept[key] === answer)
                return
            mock.kept = Object.assign({}, mock.kept, { [key]: answer })
            mock.answered(key, answer)
        }
        // The oldest reading asked, answered now.
        function answerOne() {
            const [key, answer, said] = mock.readings[0]
            mock.readings = mock.readings.slice(1)
            mock.say(key, answer, said)
        }
        // The readings asked so far, answered now.
        function answerAll() {
            const all = mock.readings
            mock.readings = []
            for (const [key, answer, said] of all)
                mock.say(key, answer, said)
        }
        function setSetting(key, value) {
            mock.waiting = mock.waiting.concat([[key, JSON.parse(value)]])
            return ""
        }
        function changeSetting(key, shown, value) {
            return mock.setSetting(key, value)
        }
        // The writer writes the oldest change waiting, then tells it.
        function writeNext() {
            const [key, value] = mock.waiting[0]
            mock.waiting = mock.waiting.slice(1)
            const held = Object.prototype.hasOwnProperty.call(mock.normalised, key) ? mock.normalised[key] : value
            mock.stored = Object.assign({}, mock.stored, { [key]: held })
            mock.settingWritten(key, "")
        }
        // The writer refuses the oldest change waiting.
        function refuseNext() {
            const [key] = mock.waiting[0]
            mock.waiting = mock.waiting.slice(1)
            mock.settingWritten(key, key + ": refused")
        }
    }

    Component {
        id: accountsKind

        AccountsPage {
            width: 900
            height: 1600
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: vaultKind

        VaultCard {
            width: 600
            sioul: mock
            theme: testTheme
        }
    }

    // A row on its own, its host reading it again from the files (`setting`), as the rows
    // outside a page with a `pending` of its own (Accounts' own pages, a card).
    Component {
        id: loneKind

        Item {
            id: lone

            property var setting: mock.row("shared.one")
            width: 600
            height: 80

            SettingRow {
                objectName: "lone"
                width: 600
                setting: lone.setting
                sioul: mock
                theme: testTheme
                onSave: (key, value, shown) => mock.changeSetting(key, JSON.stringify(shown), JSON.stringify(value))
            }
        }
    }

    Component {
        id: pendingKind

        PendingSettings {}
    }

    Component {
        id: givenKind

        SettingRow {
            width: 600
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "SettingsNoFlick"
        when: windowShown

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                walk(children[i], test, found)
            if (item.contentItem && item.contentItem !== item && children.indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, found)
            return found
        }
        // The switch of the row of `key` within `item`.
        function switchOf(item, key) {
            const rows = walk(item, i => i.setting !== undefined && i.setting !== null && i.setting.key === key && i.ownPending !== undefined, [])
            for (const row of rows) {
                const found = walk(row, i => i.objectName === "settingSwitch", [])
                if (found.length > 0)
                    return found[0]
            }
            return null
        }

        function init() {
            mock.stored = { "shared.one": false, "shared.two": false, "bitwarden.one": false, "bitwarden.two": false }
            mock.waiting = []
            mock.readings = []
            mock.kept = {}
            mock.normalised = {}
        }

        // Two switches pressed; the second written first is impossible (the writer keeps the
        // order), so another key of the page is written first: a reading made then holds the
        // first switch's old value. It stays on; once its own write is read, still on.
        function pressBothThenWrite(host, one, two) {
            tryVerify(() => switchOf(host, one) !== null && switchOf(host, two) !== null, 2000)
            // Laid out before it is pressed.
            wait(100)
            mouseClick(switchOf(host, two))
            verify(switchOf(host, two).checked, "on at once")
            mock.writeNext()
            // Past a double click's time: two presses, not one double press.
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(switchOf(host, one))
            verify(switchOf(host, one).checked, "the other on at once")
            // The reading made for the first write, asked before the second is written.
            mock.answerAll()
            wait(20)
            verify(switchOf(host, one).checked, "a reading made before its write never turns it back")
            verify(switchOf(host, two).checked, "the first, read back on")
            mock.writeNext()
            wait(20)
            verify(switchOf(host, one).checked, "written, still on before it is read")
            mock.answerAll()
            wait(20)
            verify(switchOf(host, one).checked && switchOf(host, two).checked, "read back on")
            // Refused once written: back to what the files hold.
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(switchOf(host, one))
            verify(!switchOf(host, one).checked, "off at once")
            mock.refuseNext()
            mock.answerAll()
            tryVerify(() => switchOf(host, one).checked, 2000, "refused: the files' value again")
        }

        function test_accounts_shared_rows_never_flick_back() {
            const page = createTemporaryObject(accountsKind, root)
            mock.answerAll()
            pressBothThenWrite(page, "shared.one", "shared.two")
        }

        function test_the_vault_s_rows_never_flick_back() {
            const card = createTemporaryObject(vaultKind, root)
            card.reload()
            mock.answerAll()
            pressBothThenWrite(card, "bitwarden.one", "bitwarden.two")
        }

        // A row with no page overlay keeps what it asked across a reading of its setting made
        // before its write (its host read again for another key), lets it go once written and
        // read, and shows the files' value again when refused.
        function test_a_lone_row_keeps_its_press_until_written_and_read() {
            const host = createTemporaryObject(loneKind, root)
            const toggle = switchOf(host, "shared.one")
            verify(toggle !== null && !toggle.checked)
            mouseClick(toggle)
            verify(toggle.checked, "on at once")
            host.setting = mock.row("shared.one")
            verify(toggle.checked, "read again before written: still on")
            mock.writeNext()
            verify(toggle.checked, "written, not read yet: still on")
            host.setting = mock.row("shared.one")
            verify(toggle.checked, "read back on")
            const row = walk(host, i => i.objectName === "lone", [])[0]
            compare(Object.keys(row.ownPending).length, 0, "let go once written and read")
            mouseClick(toggle)
            verify(!toggle.checked, "off at once")
            host.setting = mock.row("shared.one")
            verify(!toggle.checked, "read again before written: still off")
            mock.refuseNext()
            verify(toggle.checked, "refused: the files' value again")
            // A host that writes at once and gives the row what holds (a phone's own switches):
            // the next reading shows it, whatever was asked.
            row.heldUntilWritten = false
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(toggle)
            compare(Object.keys(row.ownPending).length, 0, "nothing held over what the host gives")
            host.setting = mock.row("shared.one")
            verify(toggle.checked, "what the host read back holds")
            mock.waiting = []
        }

        // A row given its page's pending value shows it.
        function test_a_value_asked_is_what_a_given_row_shows() {
            const row = createTemporaryObject(givenKind, root, { setting: mock.row("shared.one"), pending: { "shared.one": true } })
            verify(walk(row, i => i.objectName === "settingSwitch", [])[0].checked, "the page's pending value shown")
        }

        // Time for you's list (ForYouSettings, inside its row) shows the list asked, not the files'.
        function test_time_for_you_shows_the_list_asked() {
            const setting = { key: "for_you", kind: "foryou", label: "", help: "", value: [], choices: [] }
            const row = createTemporaryObject(givenKind, root, { setting: setting, pending: { "for_you": [{ name: "Piano", days: [true, false, false, false, false, false, false] }] } })
            const inner = walk(row, i => i instanceof ForYouSettings, [])[0]
            verify(inner !== undefined)
            compare(inner.setting.value.length, 1, "the list as asked")
            row.pending = null
            compare(inner.setting.value.length, 0, "let go: the files' list")
        }

        // An attention row's radio: its cell asked ("key.row") shows at once, never its old cell
        // (review 11 R11-8).
        function test_a_radio_shows_its_cell_asked() {
            const setting = { key: "attention", kind: "radios", label: "", help: "", value: ["mail:awake", "calls:never"], choices: [{ value: "awake", label: "Awake" }, { value: "never", label: "Never" }], rows: [{ value: "mail", label: "Mail" }, { value: "calls", label: "Calls" }] }
            const row = createTemporaryObject(givenKind, root, { setting: setting })
            const radios = () => walk(row, i => i instanceof RadioButton && i.visible, [])
            tryVerify(() => radios().length === 4)
            const neverForMail = radios().find(r => r.cell === "mail:never")
            mouseClick(neverForMail)
            verify(neverForMail.checked, "the new cell at once")
            verify(!radios().find(r => r.cell === "mail:awake").checked, "the old cell off")
            row.setting = Object.assign({}, setting)
            verify(neverForMail.checked, "read again before written: still the new cell")
        }

        // A refusal while a later change of the same key is on its way: the later change stays
        // shown, and is read back once written (review 11 R11-7).
        function test_a_refusal_with_a_later_change_on_its_way() {
            const card = createTemporaryObject(vaultKind, root)
            card.reload()
            mock.answerAll()
            tryVerify(() => switchOf(card, "bitwarden.one") !== null)
            // Laid out before it is pressed.
            wait(100)
            mouseClick(switchOf(card, "bitwarden.one"))
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(switchOf(card, "bitwarden.one"))
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(switchOf(card, "bitwarden.one"))
            verify(switchOf(card, "bitwarden.one").checked, "on, the third press")
            mock.refuseNext()
            mock.answerAll()
            verify(switchOf(card, "bitwarden.one").checked, "the first refused: the last press still shown")
            mock.writeNext()
            mock.answerAll()
            verify(switchOf(card, "bitwarden.one").checked, "the second written, the third on its way: as pressed")
            mock.writeNext()
            mock.answerAll()
            tryVerify(() => switchOf(card, "bitwarden.one").checked, 2000, "read back on")
            compare(card.pendingSettings.values["bitwarden.one"], undefined, "let go")
        }

        // Rows read before a write but answered after it (asked.rs gives an answer already made)
        // never let the key go: kept until rows that hold it come (review 11 R11-6).
        function test_rows_read_before_the_write_never_let_it_go() {
            const card = createTemporaryObject(vaultKind, root)
            card.reload()
            mock.answerAll()
            tryVerify(() => switchOf(card, "bitwarden.two") !== null)
            wait(100)
            mouseClick(switchOf(card, "bitwarden.one"))
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(switchOf(card, "bitwarden.two"))
            mock.writeNext()
            // The reading asked for the first write, made now: the second still off in it.
            compare(mock.readings.length, 1)
            mock.writeNext()
            compare(mock.readings.length, 2, "read again for the second")
            mock.answerOne()
            verify(switchOf(card, "bitwarden.two").checked, "the answer read before its write keeps it on")
            mock.answerOne()
            verify(switchOf(card, "bitwarden.one").checked && switchOf(card, "bitwarden.two").checked, "read back on")
            compare(Object.keys(card.pendingSettings.values).length, 0, "both let go")
        }
    
        // A write whose files hold another value than the one asked (normalised, or refused in
        // part), read once: the reading after it is said even though the rows did not change, a
        // second reading is asked at once, and the row then shows what holds; the next press is
        // set over that (review 12 R12-5).
        function test_a_reading_holding_another_value_asks_one_more_and_shows_it() {
            const card = createTemporaryObject(vaultKind, root)
            card.reload()
            mock.answerAll()
            tryVerify(() => switchOf(card, "bitwarden.one") !== null)
            wait(100)
            // The writer keeps it off whatever is asked: the files never change.
            mock.normalised = { "bitwarden.one": false }
            mouseClick(switchOf(card, "bitwarden.one"))
            verify(switchOf(card, "bitwarden.one").checked, "on at once")
            mock.writeNext()
            compare(mock.readings.length, 1, "read again after the write")
            verify(mock.readings[0][2], "a reading asked after a write is said even unchanged")
            mock.answerOne()
            compare(mock.readings.length, 1, "a reading that holds another value asks one more, at once")
            verify(mock.readings[0][2], "said too")
            verify(switchOf(card, "bitwarden.one").checked, "kept for that one (it may have been read before the write)")
            mock.answerOne()
            tryVerify(() => !switchOf(card, "bitwarden.one").checked, 2000, "the second reading: what the files hold")
            compare(Object.keys(card.pendingSettings.values).length, 0, "let go")
            const row = walk(card, i => i.setting !== undefined && i.setting !== null && i.setting.key === "bitwarden.one" && i.ownPending !== undefined, [])[0]
            compare(Object.keys(row.ownPending).length, 0, "the row holds nothing of its own over its page's")
            compare(mock.readings.length, 0, "no reading more")
        }

        // The pages' rule itself: one "other" reading keeps the key and asks for one more; the
        // second lets it go whatever it holds; a reading that holds it lets it go at once.
        function test_pending_asks_one_more_reading_then_lets_go() {
            const pending = createTemporaryObject(pendingKind, root)
            pending.asked("senders.safe", ["06 12 34 56 78"])
            verify(pending.heard("senders.safe", ""), "written: read again")
            verify(pending.arrived([{ key: "senders.safe", value: ["+33612345678"] }]), "another value: one more reading")
            verify(pending.holds("senders.safe"))
            verify(!pending.arrived([{ key: "senders.safe", value: ["+33612345678"] }]), "the second: nothing more asked")
            verify(!pending.holds("senders.safe"), "let go: the files' value shows, and the next change is set over it")
            pending.asked("window", { from: "09:00", to: "17:00" })
            pending.heard("window", "")
            verify(!pending.arrived([{ key: "window", value: { to: "17:00", from: "09:00" } }]), "held whatever the keys' order")
            verify(!pending.holds("window"))
        }

        // A row's own value asked, an object read back with its keys in another order: held at
        // the first reading, never left waiting for a second (review 12 R12-5).
        function test_a_lone_row_holds_an_object_whatever_its_keys_order() {
            const host = createTemporaryObject(loneKind, root)
            const row = walk(host, i => i.objectName === "lone", [])[0]
            host.setting = { key: "shared.one", kind: "note", label: "", help: "", value: null, choices: [] }
            row.save("shared.one", { from: "09:00", to: "17:00" }, null)
            verify(Object.prototype.hasOwnProperty.call(row.ownPending, "shared.one"))
            mock.settingWritten("shared.one", "")
            host.setting = { key: "shared.one", kind: "note", label: "", help: "", value: { to: "17:00", from: "09:00" }, choices: [] }
            compare(Object.keys(row.ownPending).length, 0, "held at the first reading")
            mock.waiting = []
        }
    }
}
