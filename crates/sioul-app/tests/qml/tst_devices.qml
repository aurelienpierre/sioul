// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Devices (DevicesTab.qml), on a stand-in for Sioul: this device
// first, each device's fields as the core words them. A card shows four
// things and nothing else (its name, what it is, how it is now or when it was
// last opened, what it is for), short at both widths; its Details, opened,
// show the rest, kept open across a reload and in a tab made anew, as this
// device's window keeps them (`viewFlag`). What a device is for as three
// switches, nothing ticked being everything; a name given, and taken back;
// a phone's number, Android's or yours, given, refused in words, taken back;
// Count it again, Forget, Forget it now, and "Forget it and remove its
// files…" with what goes said first; this device's own kind and its parts'
// link; sharing off, this device alone. In a wide window the four line up
// as a table under their titles; at a phone's width (412 points) each field
// is under its name and nothing runs past the edge. Under the
// devices, what comes forward on each at each time (DeviceGrid.qml, tested
// by itself in tst_devicegrid.qml): one matrix in a wide window, each card's
// own lines on a phone; a cell ticked is said as `at.<time>`; then now on
// this device, the areas no device is for, and what is never kept back. The
// rows themselves are tested in sioul-sync (device_table.rs, device_grid.rs). Run by
// tools/qml-test.sh. To see the tab, set `pictures` below to a folder (a
// change of your own, not to commit).

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk
import "manualnotes.js" as ManualNotes

Item {
    id: root

    // Where the pictures go; none when empty.
    readonly property string pictures: ""

    width: 1100
    height: 1500

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // Sharing on, why not when a folder is set all the same, and what was asked of Sioul, in order.
        property bool on: true
        property string why: ""
        // The sentence said while the part "settings" does not travel from here.
        property string stays: ""
        property string twice: ""
        property var asked: []
        // What you said of each device, as the settings hold it: id → { name, area, number }.
        property var said: ({ "desk": { name: "Work desk", area: "work" } })
        // The number the phone's entry says Android gives (a fiction number); "" none.
        property string android: "+33639981234"
        // A number as Sioul keys it, as the core does for France (`phones::key`): none for words.
        function key(number) {
            const digits = number.replace(/[\s.]/g, "")
            if (!/^\+?[0-9]{7,}$/.test(digits))
                return ""
            return digits.startsWith("0") && digits.length === 10 ? "+33" + digits.slice(1) : digits
        }
        // A key as the region writes it ("01 99 00 12 34"), as `calls::shown_number` does.
        function shown(key) {
            return key.startsWith("+33") && key.length === 12 ? ("0" + key.slice(3)).match(/../g).join(" ") : key
        }
        // How the window left its pages, on this device (`viewFlag`): unsaid, false.
        property var flags: ({})
        // Made up: no real device.
        readonly property var known: [
            { id: "desk", here: true, system: "desk-host", form: "computer", form_words: "A computer", code: "in-use", state: "In use now.", notes: [], opened: "09:12", shared: "10:41", version: "0.0.3 (eff8661abcde)", older: false, build: "Sioul 0.0.3 (eff8661abcde).", parts: ["settings", "health"], parts_words: "Settings and accounts, Health", sealed_words: "Sealed on that device: its session opens them.", off: false, forget: false, forget_now: false },
            { id: "laptop", here: false, system: "laptop-host", form: "computer", form_words: "A computer", code: "off", state: "Counted as off, as you said, until it shares again.", notes: ["It does not share its doses."], opened: "Fri 2 Oct 08:00", shared: "Fri 2 Oct 08:30", version: "0.0.3 (eff8661abcde)", older: false, build: "Sioul 0.0.3 (eff8661abcde).", parts: [], parts_words: "Its Sioul does not say what it shares.", off: true, forget: true, forget_now: false },
            { id: "phone", here: false, system: "The phone (Moss)", form: "phone", form_words: "A phone", code: "closed", state: "Closed since Sat 10 Oct 21:40.", notes: [], opened: "Sat 10 Oct 21:00", shared: "Read the others Sat 10 Oct 21:39; wrote its own Sat 10 Oct 21:40.", version: "0.0.2 (0123456789ab)", older: true, build: "Sioul 0.0.2 (0123456789ab), older than this device's (0.0.3 (eff8661abcde)): updating it there, when you can, keeps both alike.", parts: ["settings"], parts_words: "Settings and accounts", sealed_words: "In clear on that device: not sealed.", off: false, forget: false, forget_now: true }
        ]

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textArgs(key, args) {
            const given = JSON.parse(args)
            return key + ":" + Object.keys(given).map(k => given[k]).join("|")
        }
        function textCounted(key, n) {
            return key + ":" + n
        }
        function viewFlag(name) {
            return mock.flags[name] === true
        }
        function setViewFlag(name, on) {
            const flags = Object.assign({}, mock.flags)
            flags[name] = on
            mock.flags = flags
        }
        // Each device's cells as its areas say, here made up: the desk for work,
        // the phone for the rest; the laptop's Sioul is older. A cell said
        // (`at.<time>`) takes its place: "none" nothing, "" as its areas say.
        readonly property var times: ["Work", "Admin", "Leisure", "Meals", "Sleep"]
        readonly property var usual: ({ "desk": ["work", "", "", "", ""], "phone": ["", "admin", "leisure", "leisure", "leisure"] })
        function cells(id, name, word) {
            const ids = ["work", "admin", "leisure", "meals", "sleep"]
            const words = { work: "Work", admin: "Admin", leisure: "Leisure" }
            return ids.map((time, i) => {
                const said = word["at." + time]
                const own = said !== undefined && said !== ""
                const areas = own ? (said === "none" ? "" : said) : mock.usual[id][i]
                const on = areas === "" ? [] : areas.split("+")
                const label = on.length === 0 ? "Nothing" : on.map(a => words[a]).join(" · ")
                return { time: time, title: mock.times[i], work: on.indexOf("work") >= 0, admin: on.indexOf("admin") >= 0, leisure: on.indexOf("leisure") >= 0, areas: areas, label: label, own: own, name: name + ", " + mock.times[i] + ": " + label, line: mock.times[i] + ": " + label }
            })
        }
        function devices() {
            const rows = (mock.on ? mock.known : mock.known.slice(0, 1)).map(row => {
                const word = mock.said[row.id] || {}
                const name = word.name || row.system
                const follows = mock.usual[row.id] !== undefined
                const android = row.id === "phone" ? mock.android : ""
                const given = word.number || ""
                const number = given || android
                return Object.assign({}, row, { given: word.name || "", name: name, number: number, number_given: given, number_android: android, number_words: mock.shown(number), number_android_words: mock.shown(android), area: word.area || "", area_words: word.area || "Everything comes here", follows: follows, cells: follows ? mock.cells(row.id, name, word) : [], cells_older: follows ? "" : "Its Sioul is older: everything still comes there." })
            })
            const grid = { times: mock.times, now: "Now, leisure until 22:00: nothing comes here.", unheld: mock.on ? "" : "No device is for your admin and leisure: until one is, that comes on every device, as the hours say.", twice: mock.twice, never: "Whatever a device is for, these always come: doses and everything of Health." }
            return JSON.stringify({ on: mock.on, why: mock.why, stays: mock.stays, rows: rows, grid: grid })
        }
        function deviceSay(id, field, value) {
            mock.asked = mock.asked.concat([["say", id, field, value].join(" ").trim()])
            // A number that is no whole one: refused in words, nothing written, as the core does.
            if (field === "number" && value.trim() !== "" && mock.key(value) === "")
                return "devices-number-refused:" + value.trim()
            const said = Object.assign({}, mock.said)
            said[id] = Object.assign({}, said[id] || {})
            said[id][field] = field === "number" ? mock.key(value) : value
            mock.said = said
            return ""
        }
        function deviceOff(id, off) {
            mock.asked = mock.asked.concat(["off " + id + " " + off])
            return ""
        }
        function deviceForget(id) {
            mock.asked = mock.asked.concat(["forget " + id])
            return ""
        }
        function deviceFiles(id) {
            mock.asked = mock.asked.concat(["files " + id])
            return JSON.stringify({ text: "What goes: its records (17 files), 16.1 MB. What stays: everything your devices already read of it.", live: true })
        }
        function deviceRemoveFiles(id) {
            mock.asked = mock.asked.concat(["remove " + id])
            return ""
        }
    }

    property var saved: []
    // The setting of what this device is, as the settings' rows give it.
    readonly property var kind: ({ key: "device_kind", kind: "choice", label: "What this device is", help: "A phone is carried.", value: "", choices: [{ value: "", label: "Found by itself (a computer)" }, { value: "phone", label: "A phone" }, { value: "tablet", label: "A tablet" }, { value: "computer", label: "A computer" }] })

    Flickable {
        id: flick

        anchors.fill: parent
        contentHeight: tab.implicitHeight

        DevicesTab {
            id: tab

            width: flick.width - 32
            x: 16
            sioul: mock
            theme: testTheme
            kindRow: root.kind
            onSave: (key, value, shown) => root.saved = root.saved.concat([[key, value]])
        }
    }

    SignalSpy {
        id: storeSpy

        target: tab
        signalName: "storeAsked"
    }
    SignalSpy {
        id: sharingSpy

        target: tab
        signalName: "sharingAsked"
    }

    // The tab made anew (Settings left and come back to, the window started again), on the same Sioul.
    Loader {
        id: again

        active: false
        width: 1068
        y: 2000

        sourceComponent: Component {
            DevicesTab {
                sioul: mock
                theme: testTheme
                kindRow: root.kind
            }
        }
    }

    TestCase {
        name: "DevicesTab"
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
        // Whether an item shows: itself and everything it is in.
        function showing(item) {
            for (let i = item; i; i = i.parent) {
                if (i.visible === false)
                    return false
                if (i === tab)
                    return true
            }
            return true
        }
        function card(id) {
            return walk(tab, i => i.objectName === "device-" + id, [])[0] || null
        }
        function shown(within, text) {
            return walk(within, i => showing(i) && i.text !== undefined && i.text === text && i.clicked === undefined, [])[0] || null
        }
        function button(within, text) {
            return walk(within, i => showing(i) && i.text === text && i.clicked !== undefined, [])[0] || null
        }
        function named(within, name) {
            return walk(within, i => i.objectName === name, [])[0] || null
        }
        function boxes(within) {
            return walk(named(within, "deviceFor"), i => i.checkable === true && i.toggled !== undefined, [])
        }
        // A card's Details, and their line, pressed as a person does.
        function details(id) {
            return named(card(id), "deviceDetails")
        }
        function openDetails(id) {
            const fold = details(id)
            if (!fold.open)
                walk(fold, i => i.objectName === "foldLine", [])[0].clicked()
            verify(fold.open, id + ": Details open")
        }
        // Every word that shows on a card, once each, sorted.
        function words(within) {
            const all = walk(within, i => showing(i) && typeof i.text === "string" && i.text !== "", []).map(i => i.text)
            return all.filter((t, i) => all.indexOf(t) === i).sort()
        }
        function save(name) {
            if (root.pictures === "")
                return
            wait(100)
            grabImage(root).save(root.pictures + "/" + name + ".png")
        }

        function init() {
            root.width = 1100
            mock.on = true
            mock.why = ""
            mock.stays = ""
            mock.twice = ""
            mock.asked = []
            mock.said = { "desk": { name: "Work desk", area: "work" } }
            mock.android = "+33639981234"
            root.saved = []
            tab.renaming = ""
            tab.nameDraft = ""
            tab.numbering = ""
            tab.numberDraft = ""
            tab.removing = ""
            tab.kindOpen = false
            tab.problem = ""
            tab.reload()
            wait(20)
            // Every card closed, as a window opened for the first time leaves them.
            for (const fold of walk(tab, i => i.objectName === "deviceDetails", []))
                fold.open = false
            mock.flags = {}
            sharingSpy.clear()
            storeSpy.clear()
            wait(50)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            openDetails("phone")
            named(card("phone"), "deviceRename").clicked()
            compare(FormWalk.typingLost(this, 1, () => [tab]), [])
        }

        // This device first, then the others; four columns in a wide window,
        // a table under its titles; the rest of each device in its Details.
        function test_each_device_with_its_fields_this_one_first() {
            verify(tab.wide, "a wide window: the table")
            compare(tab.rows.map(r => r.id), ["desk", "laptop", "phone"])
            const cards = walk(tab, i => (i.objectName || "").startsWith("device-"), [])
            compare(cards.map(c => c.objectName), ["device-desk", "device-laptop", "device-phone"])
            verify(cards[0].y < cards[1].y && cards[1].y < cards[2].y, "this device first")
            // Four titles, once, above the devices; none repeated in the rows.
            compare(tab.titles, ["devices-col-name", "devices-col-form", "devices-col-now", "devices-col-for"])
            for (const title of tab.titles)
                compare(walk(tab, i => showing(i) && i.text === title, []).length, 1, title)
            const desk = card("desk")
            compare(named(desk, "deviceName").text, "Work desk")
            verify(shown(desk, "devices-this") !== null, "marked as this device")
            verify(shown(desk, "A computer") !== null && shown(desk, "In use now.") !== null)
            const phone = card("phone")
            compare(named(phone, "deviceName").text, "The phone (Moss)")
            verify(shown(phone, "devices-this") === null)
            verify(shown(phone, "Closed since Sat 10 Oct 21:40.") !== null)
            verify(shown(phone, "devices-plain-line:devices-col-opened|Sat 10 Oct 21:00") !== null, "not in use: when it was last opened, under how it is")
            const laptop = card("laptop")
            verify(shown(laptop, "Counted as off, as you said, until it shares again. It does not share its doses.") !== null, "its notes with how it is")
            // The fields line up: each device's cell starts where its title does.
            const title = walk(tab, i => showing(i) && i.text === "devices-col-now", [])[0]
            for (const id of ["desk", "phone"]) {
                const cell = shown(card(id), id === "desk" ? "In use now." : "Closed since Sat 10 Oct 21:40.")
                compare(Math.round(cell.mapToItem(tab, 0, 0).x), Math.round(title.mapToItem(tab, 0, 0).x), "under its title: " + id)
            }
            save("devices-table")
            // The rest, in Details: what its system calls it, when it opened (in use), last shared, its Sioul, its parts.
            openDetails("desk")
            verify(shown(desk, "devices-system-name:desk-host") !== null, "what its system calls it, under the name given")
            verify(shown(desk, "devices-col-opened") !== null && shown(desk, "09:12") !== null, "in use: when it opened, in Details")
            verify(shown(desk, "devices-col-shared") !== null && shown(desk, "10:41") !== null)
            verify(shown(desk, "devices-col-sioul") !== null && shown(desk, "0.0.3 (eff8661abcde)") !== null)
            verify(shown(desk, "devices-col-parts") !== null && shown(desk, "Settings and accounts, Health") !== null)
            // Whether what Sioul keeps there is sealed, on every device's card.
            verify(shown(desk, "devices-col-sealed") !== null && shown(desk, "Sealed on that device: its session opens them.") !== null)
            verify(shown(desk, "devices-parts-elsewhere") === null, "this device's parts are changed from here")
            openDetails("phone")
            verify(shown(phone, "devices-system-name:The phone (Moss)") === null, "no name given: its system's alone")
            verify(shown(phone, "devices-col-opened") === null, "said once: in sight, not in its Details")
            verify(shown(phone, "Read the others Sat 10 Oct 21:39; wrote its own Sat 10 Oct 21:40.") !== null)
            verify(shown(phone, "Sioul 0.0.2 (0123456789ab), older than this device's (0.0.3 (eff8661abcde)): updating it there, when you can, keeps both alike.") !== null, "an older Sioul, said calmly")
            openDetails("laptop")
            verify(shown(laptop, "Its Sioul does not say what it shares.") !== null)
            verify(shown(laptop, "devices-parts-elsewhere") !== null, "why another device's parts are read only")
            save("devices-table-details")
        }

        // Closed, a card shows four things and nothing else: its name (and This
        // device), what it is, how it is now (or when it was last opened), what
        // it is for, and its Details' line. Short: each card of the tab as it
        // was before 20 November 2026 was 190 to 262 points high in a wide
        // window, 569 to 817 in a narrow one.
        function test_a_closed_card_shows_four_things_and_nothing_else() {
            // The fold's line (Fold.qml): the button's words, drawn as its arrow and its title.
            const fold = ["▸  devices-details", "▸", "devices-details"]
            const boxes = ["area-admin", "area-household", "area-leisure", "area-work"]
            compare(words(card("desk")), ["A computer", "In use now.", "Work desk", "devices-this"].concat(fold, boxes).sort())
            compare(words(card("laptop")), ["A computer", "Counted as off, as you said, until it shares again. It does not share its doses.", "devices-for-all", "devices-plain-line:devices-col-opened|Fri 2 Oct 08:00", "laptop-host"].concat(fold, boxes).sort())
            compare(words(card("phone")), ["A phone", "Closed since Sat 10 Oct 21:40.", "The phone (Moss)", "devices-for-all", "devices-plain-line:devices-col-opened|Sat 10 Oct 21:00"].concat(fold, boxes).sort())
            // Nothing of the Details made yet: made once opened.
            for (const id of ["desk", "laptop", "phone"]) {
                verify(named(card(id), "deviceDetailsBody") === null, id + ": Details made once opened")
                verify(card(id).height < 185, id + ": " + card(id).height + " points high")
            }
            root.width = 412
            tryVerify(() => !tab.wide, 2000)
            wait(100)
            for (const id of ["desk", "laptop", "phone"])
                verify(card(id).height < 400, id + ": " + card(id).height + " points high at a phone's width")
            // Its Details' line: a button with its arrow, named for a screen reader with the device.
            const line = walk(details("phone"), i => i.objectName === "foldLine", [])[0]
            compare(line.Accessible.name, "devices-details-of:The phone (Moss)")
            compare(line.Accessible.role, Accessible.Button)
            line.clicked()
            compare(line.text, "▾  devices-details")
            verify(named(card("phone"), "deviceDetailsBody").item !== null, "made once opened")
            tryVerify(() => card("phone").height > 400, 2000, "the full ledger, one step away")
            line.clicked()
            tryVerify(() => card("phone").height < 400, 2000, "folded again")
        }

        // Each card's Details stay as they were left: through a reload of the
        // devices (every 20 seconds, after each change), and in the tab made
        // anew, as this device's window keeps them (`viewFlag`, never shared).
        // What was made stays made, folded or not.
        function test_details_stay_as_they_were_left() {
            openDetails("phone")
            compare(mock.flags["devices-details.phone"], true, "kept by this device's window")
            const body = named(card("phone"), "deviceDetailsBody").item
            const before = card("phone")
            tab.reload()
            wait(50)
            verify(card("phone") === before && details("phone").open, "kept through a reload")
            // Folded again: what was made is kept, hidden.
            walk(details("phone"), i => i.objectName === "foldLine", [])[0].clicked()
            compare(mock.flags["devices-details.phone"], false)
            verify(named(card("phone"), "deviceDetailsBody").item === body && !showing(body), "made once, kept folded")
            openDetails("phone")
            // The tab made anew: the phone's Details open, made at once; the others closed.
            again.active = true
            tryVerify(() => again.item !== null && walk(again.item, i => i.objectName === "device-phone", []).length === 1, 2000)
            const made = n => walk(again.item, i => i.objectName === "device-" + n, [])[0]
            verify(named(made("phone"), "deviceDetails").open, "the phone's Details open, as left")
            verify(named(made("phone"), "deviceDetailsBody").item !== null)
            verify(!named(made("desk"), "deviceDetails").open && named(made("desk"), "deviceDetailsBody") === null, "the desk's closed, as left")
            again.active = false
        }

        // What a device is for: four switches (« Ménage » the third, journeys-chores M4), written
        // at once for any device; nothing ticked says that everything comes there.
        function test_what_a_device_is_for_is_four_switches() {
            const desk = boxes(card("desk"))
            compare(desk.map(b => b.text), ["area-work", "area-admin", "area-household", "area-leisure"])
            compare(desk.map(b => b.checked), [true, false, false, false])
            verify(!showing(named(card("desk"), "deviceForAll")), "something ticked: not everything")
            const phone = card("phone")
            compare(boxes(phone).map(b => b.checked), [false, false, false, false])
            verify(showing(named(phone, "deviceForAll")), "nothing ticked: everything comes here")
            compare(named(phone, "deviceForAll").text, "devices-for-all")
            // Another device's line, set from this one.
            boxes(phone)[3].toggle()
            boxes(phone)[3].toggled()
            compare(mock.asked, ["say phone area leisure"])
            tryVerify(() => boxes(card("phone")).map(b => b.checked).join() === "false,false,false,true", 2000)
            verify(!showing(named(card("phone"), "deviceForAll")))
            boxes(card("phone"))[1].toggle()
            boxes(card("phone"))[1].toggled()
            compare(mock.asked[1], "say phone area admin+leisure")
            // This device's own, the last one unticked: unsaid again.
            boxes(card("desk"))[0].toggle()
            boxes(card("desk"))[0].toggled()
            compare(mock.asked[2], "say desk area")
            tryVerify(() => showing(named(card("desk"), "deviceForAll")), 2000, "everything comes here again")
        }

        // "Rename…": the name you give, shown at once; empty, its system's name comes back.
        function test_a_device_is_renamed_and_takes_its_system_s_name_back() {
            const phone = card("phone")
            verify(named(phone, "deviceRename") === null || !showing(named(phone, "deviceRename")), "Rename… is in Details")
            openDetails("phone")
            verify(!showing(named(phone, "deviceNameField")), "no field before the press")
            named(phone, "deviceRename").clicked()
            const field = named(phone, "deviceNameField")
            verify(showing(field))
            compare(field.text, "", "no name given yet")
            compare(field.placeholderText, "The phone (Moss)")
            verify(shown(phone, "devices-rename-help-short") !== null && ManualNotes.says(phone, "devices-rename-help"))
            field.text = "Pocket"
            button(phone, "ui-save").clicked()
            compare(mock.asked, ["say phone name Pocket"])
            tryVerify(() => named(card("phone"), "deviceName").text === "Pocket", 2000)
            verify(shown(card("phone"), "devices-system-name:The phone (Moss)") !== null, "its system's name under yours")
            verify(!showing(named(card("phone"), "deviceNameField")), "the field gone once saved")
            // Cancel writes nothing; the field opens on the name given.
            named(card("phone"), "deviceRename").clicked()
            compare(named(card("phone"), "deviceNameField").text, "Pocket")
            button(card("phone"), "ui-cancel").clicked()
            compare(mock.asked.length, 1)
            // Emptied: its system's name again.
            named(card("phone"), "deviceRename").clicked()
            named(card("phone"), "deviceNameField").text = ""
            button(card("phone"), "ui-save").clicked()
            compare(mock.asked[1], "say phone name")
            tryVerify(() => named(card("phone"), "deviceName").text === "The phone (Moss)", 2000)
        }

        // A phone's number: the one Android gives, said so; yours given from any device, shown
        // at once as the region writes it, Android's said under it; words that are no number
        // refused in words, nothing written; emptied, Android's again; none at all, said so.
        // A computer has none.
        function test_a_phone_s_number_is_given_and_taken_back() {
            openDetails("desk")
            openDetails("laptop")
            openDetails("phone")
            verify(!showing(named(card("desk"), "deviceNumber")) && !showing(named(card("desk"), "deviceNumberChange")), "a computer: no number")
            verify(!showing(named(card("laptop"), "deviceNumber")))
            const phone = card("phone")
            verify(showing(named(phone, "deviceNumber")) && shown(phone, "devices-number") !== null)
            compare(named(phone, "deviceNumberValue").text, "06 39 98 12 34")
            compare(named(phone, "deviceNumberFrom").text, "devices-number-android")
            compare(named(phone, "deviceNumberChange").text, "devices-number-change")
            verify(!showing(named(phone, "deviceNumberField")), "no field before the press")
            named(phone, "deviceNumberChange").clicked()
            const field = named(phone, "deviceNumberField")
            verify(showing(field) && shown(phone, "devices-number-help-short") !== null && ManualNotes.says(phone, "devices-number-help"))
            compare(field.text, "", "none of yours yet: Android's is the placeholder")
            compare(field.placeholderText, "06 39 98 12 34")
            field.text = "01 99 00 12 34"
            button(phone, "ui-save").clicked()
            compare(mock.asked, ["say phone number 01 99 00 12 34"])
            tryVerify(() => named(card("phone"), "deviceNumberValue").text === "01 99 00 12 34", 2000)
            compare(named(card("phone"), "deviceNumberFrom").text, "devices-number-given-android:06 39 98 12 34")
            verify(!showing(named(card("phone"), "deviceNumberField")), "the field gone once saved")
            // Opened again: on the number you gave; Cancel writes nothing.
            named(card("phone"), "deviceNumberChange").clicked()
            compare(named(card("phone"), "deviceNumberField").text, "01 99 00 12 34")
            button(card("phone"), "ui-cancel").clicked()
            compare(mock.asked.length, 1)
            // Words that are no number: said, nothing written.
            named(card("phone"), "deviceNumberChange").clicked()
            named(card("phone"), "deviceNumberField").text = "1-555-SIOUL"
            button(card("phone"), "ui-save").clicked()
            compare(tab.problem, "devices-number-refused:1-555-SIOUL")
            compare(named(card("phone"), "deviceNumberValue").text, "01 99 00 12 34")
            // Emptied: the one Android gives again.
            named(card("phone"), "deviceNumberChange").clicked()
            named(card("phone"), "deviceNumberField").text = ""
            button(card("phone"), "ui-save").clicked()
            compare(mock.asked[mock.asked.length - 1], "say phone number")
            tryVerify(() => named(card("phone"), "deviceNumberValue").text === "06 39 98 12 34", 2000)
            compare(named(card("phone"), "deviceNumberFrom").text, "devices-number-android")
            // Android gives none, none of yours: not known, said so; the button offers to give one.
            mock.android = ""
            tab.reload()
            tryVerify(() => named(card("phone"), "deviceNumberValue").text === "devices-number-unknown", 2000)
            verify(!showing(named(card("phone"), "deviceNumberFrom")))
            compare(named(card("phone"), "deviceNumberChange").text, "devices-number-give")
        }

        // A number being typed survives a reload, as a name does; its card's value reads the
        // row anew: a number said on another device shows at the next reading.
        function test_a_number_being_typed_survives_a_reload_and_the_value_follows_the_backend() {
            openDetails("phone")
            named(card("phone"), "deviceNumberChange").clicked()
            named(card("phone"), "deviceNumberField").text = "01 99 00"
            named(card("phone"), "deviceNumberField").textEdited()
            boxes(card("desk"))[1].toggle()
            boxes(card("desk"))[1].toggled()
            tab.reload()
            wait(50)
            compare(named(card("phone"), "deviceNumberField").text, "01 99 00", "what was typed, kept")
            button(card("phone"), "ui-cancel").clicked()
            // Said on another device: the backend's row changes, the card follows.
            mock.said = Object.assign({}, mock.said, { "phone": { number: "+33199005678" } })
            tab.reload()
            tryVerify(() => named(card("phone"), "deviceNumberValue").text === "01 99 00 56 78", 2000)
        }

        // A name being typed survives anything else pressed in the tab, which
        // reads the devices again; each card is kept while the devices are the
        // same, and the draft is the tab's in any case; saving then
        // writes what was typed, never an emptied field (the review of phase 1, R5).
        function test_a_name_being_typed_survives_a_reload() {
            openDetails("laptop")
            openDetails("desk")
            named(card("laptop"), "deviceRename").clicked()
            const field = named(card("laptop"), "deviceNameField")
            compare(field.text, "", "no name given yet")
            field.text = "Attic laptop"
            field.textEdited()
            // Something else pressed meanwhile: the phone's Leisure, then this device's kind.
            const before = card("laptop")
            boxes(card("phone"))[3].toggle()
            boxes(card("phone"))[3].toggled()
            wait(50)
            // The devices are the same: each card kept, its own draft with it.
            verify(card("laptop") === before, "the card kept")
            const again = named(card("laptop"), "deviceNameField")
            verify(showing(again), "still renaming")
            compare(again.text, "Attic laptop", "what was typed, kept")
            named(card("desk"), "deviceKind").clicked()
            tab.reload()
            wait(50)
            compare(named(card("laptop"), "deviceNameField").text, "Attic laptop")
            button(card("laptop"), "ui-save").clicked()
            compare(mock.asked, ["say phone area leisure", "say laptop name Attic laptop"])
            tryVerify(() => named(card("laptop"), "deviceName").text === "Attic laptop", 2000)
            // Cancel forgets the draft: the next Rename… starts from the name given.
            named(card("laptop"), "deviceRename").clicked()
            named(card("laptop"), "deviceNameField").text = "Nope"
            named(card("laptop"), "deviceNameField").textEdited()
            button(card("laptop"), "ui-cancel").clicked()
            named(card("laptop"), "deviceRename").clicked()
            compare(named(card("laptop"), "deviceNameField").text, "Attic laptop")
            compare(mock.asked.length, 2)
        }

        // While the part "settings" does not travel from here, the tab says
        // that what is said in it stays here (the review of phase 1, R7).
        function test_what_is_said_here_stays_here_while_settings_do_not_travel() {
            verify(!showing(named(tab, "devicesStay")), "said only while settings do not travel")
            mock.stays = "Settings and accounts do not travel from this device: a name or what a device is for, said here, stays here."
            tab.reload()
            wait(50)
            verify(showing(named(tab, "devicesStay")))
            compare(named(tab, "devicesStay").text, mock.stays)
            // Under the grid, that this device may tell again what another told (review of phase 2, N2).
            verify(!showing(named(tab, "devicesTwice")))
            mock.twice = "This device does not share your settings: it reads the others by its own hours and does not hear what they told, so it may tell again something another device already told."
            tab.reload()
            wait(50)
            verify(showing(named(tab, "devicesTwice")))
            compare(named(tab, "devicesTwice").text, mock.twice)
            mock.stays = ""
            mock.twice = ""
        }

        // What can be done about another device: count it again, forget it,
        // forget a silent phone now (said first what it changes), and remove its
        // files, what goes and what stays said before the press. None of it
        // for this device.
        function test_another_device_is_counted_forgotten_and_its_files_removed() {
            const laptop = card("laptop")
            verify(button(laptop, "share-device-count-again") === null, "in Details, last")
            openDetails("laptop")
            openDetails("phone")
            openDetails("desk")
            button(laptop, "share-device-count-again").clicked()
            compare(mock.asked, ["off laptop false"])
            button(card("laptop"), "share-device-forget").clicked()
            compare(mock.asked[1], "forget laptop")
            const phone = card("phone")
            verify(shown(phone, "share-device-forget-now-help-short") !== null && ManualNotes.says(phone, "share-device-forget-now-help"), "said first what forgetting it now changes")
            verify(button(phone, "share-device-forget") === null, "not silent a week")
            button(phone, "share-device-forget-now").clicked()
            compare(mock.asked[2], "forget phone")
            // Its files: asked first.
            mock.asked = []
            const what = "What goes: its records (17 files), 16.1 MB. What stays: everything your devices already read of it."
            verify(shown(tab, what) === null, "nothing said before the press")
            button(card("phone"), "share-device-remove-live").clicked()
            tryVerify(() => shown(card("phone"), what) !== null, 2000, "what goes and what stays, said first")
            verify(shown(card("laptop"), what) === null, "asked on its own card alone")
            compare(mock.asked, ["files phone"])
            button(card("phone"), "ui-cancel").clicked()
            tryVerify(() => shown(tab, what) === null, 2000, "Cancel: nothing removed")
            compare(mock.asked, ["files phone"])
            button(card("phone"), "share-device-remove-live").clicked()
            tryVerify(() => button(card("phone"), "share-device-remove-confirm") !== null, 2000)
            button(card("phone"), "share-device-remove-confirm").clicked()
            compare(mock.asked, ["files phone", "files phone", "remove phone"])
            // This device: nothing to forget, nothing to remove.
            const desk = card("desk")
            for (const text of ["share-device-count-again", "share-device-forget", "share-device-forget-now", "share-device-remove-live"])
                verify(button(desk, text) === null, text)
        }

        // This device's own: what it is, changed here as in Settings ▸ This
        // device, and its parts, switched in Your folder and sharing.
        function test_this_device_s_kind_and_parts() {
            const desk = card("desk")
            openDetails("desk")
            openDetails("phone")
            verify(!showing(named(card("phone"), "deviceKind")), "another device's kind is its own to say")
            verify(walk(desk, i => showing(i) && i.text === "A phone", []).length === 0, "no choice before the press")
            named(desk, "deviceKind").clicked()
            tryVerify(() => shown(desk, "A phone is carried.") !== null, 2000, "the setting, with its sentence")
            const choices = walk(desk, i => showing(i) && i.model !== undefined && i.activated !== undefined, [])
            compare(choices.length, 1, "the choice of what this device is")
            choices[0].currentIndex = 2
            choices[0].activated(2)
            compare(root.saved, [["device_kind", "tablet"]])
            named(card("desk"), "deviceKind").clicked()
            tryVerify(() => shown(card("desk"), "A phone is carried.") === null, 2000, "closed again")
            // Its parts are switched where the sharing is set up.
            const change = named(card("desk"), "devicePartsChange")
            verify(showing(change))
            verify(!showing(named(card("phone"), "devicePartsChange")), "another device's parts are read only")
            change.clicked()
            compare(sharingSpy.count, 1)
        }

        // What Sioul keeps here has its own page (Settings ▸ Sealing, StorePage.qml, since
        // 9 December 2026): this device's card holds one flat link to it, another device's none.
        function test_what_sioul_keeps_here_is_one_link_on_this_device_s_card() {
            openDetails("phone")
            openDetails("desk")
            verify(!showing(named(card("phone"), "deviceStoreLink")), "never on another device's card")
            const link = named(card("desk"), "deviceStoreLink")
            verify(showing(link), "on this device's card")
            verify(named(tab, "storeCard") === null, "the page itself is no longer here")
            link.clicked()
            compare(storeSpy.count, 1, "the link asks for the page")
        }

        // Under the devices, in a wide window: one matrix, devices by times, each
        // cell in words; a cell ticked is said for its device and its time; a
        // changed cell is framed and goes back with "As its areas say"; a
        // device on an older Sioul says one sentence; then now on this device
        // and what is never kept back.
        function test_the_grid_says_what_comes_forward_on_each_device() {
            verify(tab.wide)
            const matrix = named(tab, "deviceMatrix")
            verify(matrix !== null && showing(matrix), "one matrix under the devices")
            verify(walk(tab, i => i.objectName === "deviceCells", []).length === 0, "no lines in the cards of a wide window")
            verify(shown(tab, "devices-grid-title") !== null && ManualNotes.says(tab, "devices-grid-help"))
            const cell = (id, time) => walk(matrix, i => i.objectName === "cell-" + id + "-" + time && showing(i), [])[0] || null
            const face = c => walk(c, i => i.objectName === "areaFilter", [])[0]
            compare(["work", "admin", "leisure", "meals", "sleep"].map(t => face(cell("desk", t)).text), ["Work", "Nothing", "Nothing", "Nothing", "Nothing"])
            compare(face(cell("phone", "leisure")).text, "Leisure")
            compare(face(cell("desk", "work")).Accessible.name, "Work desk, Work: Work")
            // The laptop's Sioul is older: no cell, one sentence.
            verify(cell("laptop", "work") === null)
            verify(shown(matrix, "Its Sioul is older: everything still comes there.") !== null)
            // Friends reach the phone during work: its Work cell, ticked from this device.
            mouseClick(face(cell("phone", "work")))
            const box = name => walk(matrix.Overlay.overlay, i => i.objectName === name && i.visible, [])[0] || null
            tryVerify(() => box("area:leisure") !== null, 2000)
            mouseClick(box("area:leisure"))
            compare(mock.asked, ["say phone at.work leisure"])
            tryVerify(() => cell("phone", "work") !== null && face(cell("phone", "work")).text === "Leisure", 2000)
            compare(cell("phone", "work").border.width, 1, "a cell you changed is framed")
            compare(cell("phone", "admin").border.width, 0)
            // Nothing at all there: the last box unticked is "none", your word for nothing.
            mouseClick(face(cell("phone", "work")))
            tryVerify(() => box("area:leisure") !== null && box("area:leisure").checked === true, 2000)
            mouseClick(box("area:leisure"))
            compare(mock.asked[1], "say phone at.work none")
            tryVerify(() => face(cell("phone", "work")).text === "Nothing", 2000)
            // "As its areas say": the cell as it was.
            mouseClick(face(cell("phone", "work")))
            tryVerify(() => box("areaFilterAsHours") !== null, 2000)
            compare(box("areaFilterAsHours").text, "devices-cell-as-areas")
            mouseClick(box("areaFilterAsHours"))
            compare(mock.asked[2], "say phone at.work")
            tryVerify(() => cell("phone", "work").border.width === 0, 2000)
            // Now on this device; every area has its device: nothing more to say; what is never kept back.
            compare(named(tab, "devicesNow").text, "Now, leisure until 22:00: nothing comes here.")
            verify(showing(named(tab, "devicesNow")) && !showing(named(tab, "devicesUnheld")) && showing(named(tab, "devicesNever")))
            save("devices-grid")
        }

        // An area no device is for is said in one sentence under the grid (here,
        // this device alone, for work).
        function test_an_area_no_device_is_for_is_said_under_the_grid() {
            mock.on = false
            tab.reload()
            wait(50)
            const unheld = named(tab, "devicesUnheld")
            verify(showing(unheld))
            compare(unheld.text, "No device is for your admin and leisure: until one is, that comes on every device, as the hours say.")
        }

        // At a phone's width: cards, each field under its name, nothing past the
        // edge, Details open or not; each card's cells by time in its Details.
        function test_cards_on_a_narrow_window() {
            root.width = 412
            tryVerify(() => !tab.wide, 2000)
            wait(100)
            compare(tab.width, 380)
            const phone = card("phone")
            // No row of titles; each field carries its name.
            for (const title of tab.titles.slice(1))
                compare(walk(tab, i => showing(i) && i.text === title, []).length, 3, title + ": once a card")
            verify(named(phone, "deviceCells") === null || !showing(named(phone, "deviceCells")), "its cells by time in its Details")
            for (const id of ["desk", "laptop", "phone"])
                openDetails(id)
            wait(50)
            compare(walk(tab, i => showing(i) && i.text === "devices-col-shared", []).length, 3, "each Details' fields under their names")
            verify(shown(phone, "Closed since Sat 10 Oct 21:40.") !== null)
            const now = shown(phone, "devices-col-now")
            const state = shown(phone, "Closed since Sat 10 Oct 21:40.")
            verify(now.mapToItem(tab, 0, 0).y < state.mapToItem(tab, 0, 0).y, "its name above it")
            // Nothing runs past the card: every item that shows ends within the tab.
            const past = walk(tab, i => showing(i) && i.width > 0 && i.mapToItem(tab, 0, 0).x + i.width > tab.width + 0.5, [])
            compare(past.map(i => i.objectName || i.text || String(i)), [], "nothing past the edge")
            const cards = walk(tab, i => (i.objectName || "").startsWith("device-"), [])
            verify(cards[0].y + cards[0].height <= cards[1].y && cards[1].y + cards[1].height <= cards[2].y, "one card under the other")
            // No matrix there: each card says its cells in words, a line per time; an older Sioul, its sentence.
            verify(named(tab, "deviceMatrix") === null, "no wall of marks")
            const lines = named(phone, "deviceCells")
            verify(lines !== null && showing(lines))
            const said = walk(lines, i => (i.objectName || "").startsWith("cell-phone-") && showing(i), [])
            compare(said.length, 5, "a line per time")
            for (let i = 1; i < said.length; ++i)
                verify(said[i].mapToItem(tab, 0, 0).y > said[i - 1].mapToItem(tab, 0, 0).y, "one line under the other")
            for (const time of mock.times)
                verify(shown(lines, time) !== null, time)
            verify(shown(card("laptop"), "Its Sioul is older: everything still comes there.") !== null)
            // The switches still work there.
            boxes(card("laptop"))[0].toggle()
            boxes(card("laptop"))[0].toggled()
            compare(mock.asked, ["say laptop area work"])
            save("devices-cards")
        }

        // Sharing off: this device alone, why, and where sharing is set up;
        // its name and what it is for can still be said.
        function test_sharing_off_lists_this_device_alone() {
            mock.on = false
            tab.reload()
            wait(50)
            compare(tab.rows.map(r => r.id), ["desk"])
            openDetails("desk")
            verify(shown(tab, "devices-alone") !== null, "why it is alone")
            verify(shown(tab, "devices-parts-elsewhere") === null)
            verify(!showing(named(card("desk"), "devicePartsChange")), "no part to change while it does not share")
            named(tab, "devicesToSharing").clicked()
            compare(sharingSpy.count, 1)
            boxes(card("desk"))[1].toggle()
            boxes(card("desk"))[1].toggled()
            compare(mock.asked, ["say desk area work+admin"])
            verify(showing(named(card("desk"), "deviceRename")))
            // A folder set whose key is no longer held: said in its own words.
            mock.why = "Type the passphrase again on this device: the keyring no longer holds it."
            tab.reload()
            wait(50)
            verify(shown(tab, mock.why) !== null && shown(tab, "devices-alone") === null, "why it does not share now")
        }
    }
}
