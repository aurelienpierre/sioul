// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Your availability (AvailabilitySetup.qml, AvailabilityChooser.qml)
// on a stand-in for Sioul: each Nextcloud's line and the working hours'
// switch; one card per availability, its agendas with their words, how far
// ahead and the placeholders' words of each agenda one press away, each
// share's line, who keeps it, its link with Copy, Stop; "Share with…" asks
// who, names the way and shares it, another way one press away, a booking
// page's link pasted back; "New availability…" with no agenda ticked; read
// again when the agendas change. At a phone's width. Fiction only. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 2400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal agendaShared(string id, string answer)
        signal agendasChanged

        property var calls: []
        property var copied: []
        property int reads: 0
        property var shown: root.view

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        function availability() { mock.reads++; return JSON.stringify(mock.shown) }
        function copyText(text) { mock.copied = mock.copied.concat([text]); return true }
        function availabilityWays(text) {
            const asked = JSON.parse(text)
            mock.calls = mock.calls.concat([["ways", asked]])
            const ways = {
                person: [{ way: "mirror-share", account: "cloud", who: asked.who, sentence: "availability-way-mirror-share:" + asked.who }, { way: "mirror-link", account: "cloud", who: "", sentence: "availability-way-mirror-link-person", needs_calendar: true, calendars: [{ id: "given-empty", name: "Given by the admin" }], asks: "availability-mirror-ask" }],
                group: [{ way: "mirror-share", account: "cloud", who: "group:" + asked.who, sentence: "availability-way-mirror-group" }],
                link: [{ way: "mirror-link", account: "cloud", who: "", sentence: "availability-way-mirror-link" }],
                booking: [{ way: "appointments", account: "cloud", who: "", sentence: "availability-way-appointments" }, { way: "mirror-link", account: "cloud", who: "", sentence: "availability-way-mirror-link-booking" }]
            }
            return JSON.stringify({ choices: ways[asked.audience] || [], problem: "" })
        }
        function shareAvailability(text) { mock.calls = mock.calls.concat([["share", JSON.parse(text)]]); return "" }
        function stopAvailability(text) { mock.calls = mock.calls.concat([["stop", JSON.parse(text)]]); return "" }
        // As the settings' writer: written by its own thread, told a moment later.
        property string refuse: ""
        function saveAvailability(token, text) {
            const asked = JSON.parse(text)
            mock.calls = mock.calls.concat([["save", asked]])
            const tell = answer => Qt.callLater(() => mock.agendaShared("availability-saved", JSON.stringify(Object.assign({ token: token }, answer))))
            if (mock.refuse !== "")
                return tell({ id: "", problem: mock.refuse })
            if (asked.id)
                return tell({ id: asked.id, problem: "" })
            mock.shown = Object.assign({}, root.view, { items: root.view.items.concat([{ id: "new1", name: "Public", agendas: [], words: {}, shares: [], mirrors: [] }]) })
            tell({ id: "new1", problem: "" })
        }
        function availabilityHours(account, on) { mock.calls = mock.calls.concat([["hours", account, on]]); return "" }
    }

    readonly property string link: "https://cloud.example.org/remote.php/dav/public-calendars/b1?export"
    readonly property var view: ({
        head: [{ account: "cloud", server: "cloud.example.org", line: "availability-server-sees:cloud.example.org", hours: false, propose: true }],
        items: [{
            id: "a1", name: "For Sam", rounding: 0, horizon: 60, closing: false, mirrors: ["cloud/busy-sam"],
            agendas: [{ id: "cloud/personal", name: "Personal" }, { id: "cloud/work", name: "Work" }],
            words: { "cloud/work": "Work" },
            not_busy: { "cloud/work": "Indisponible, Fermé" },
            shares: [
                { audience: "person", who: "sam", way: "mirror-share", account: "cloud", link: "", made: "2026-11-05", line: "availability-share-person", keeper: "availability-kept-by-devices" },
                { audience: "link", who: "", way: "mirror-link", account: "cloud", link: root.link, made: "2026-11-05", line: "availability-share-link", keeper: "availability-kept-while-open" }
            ]
        }],
        agendas: [{ id: "cloud/personal", name: "Personal", account: "cloud" }, { id: "cloud/work", name: "Work", account: "cloud" }],
        accounts: [{ id: "cloud", name: "you@cloud.example.org", google: false }]
    })

    Component {
        id: setupComponent

        AvailabilitySetup {
            width: root.width
            sioul: mock
            theme: testTheme
            about: "set-availability-help"
        }
    }

    function all(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name)
    }

    TestCase {
        id: test

        name: "AvailabilitySetup"
        when: windowShown

        function init() {
            mock.calls = []
            mock.copied = []
            mock.shown = root.view
            mock.refuse = ""
        }

        // A choice refused: the same view read again, the box shows what is saved.
        function test_a_refused_choice_shows_what_is_saved() {
            mock.shown = Object.assign({}, root.view, { for_you_set: true })
            const setup = createTemporaryObject(setupComponent, root)
            const box = root.named(setup, "availabilityForYou")[0]
            verify(box.visible && box.checked)
            mock.refuse = "no room"
            box.toggle()
            box.toggled()
            tryCompare(setup, "problem", "no room")
            verify(box.checked)
        }

        function make() {
            const setup = test.createTemporaryObject(setupComponent, root)
            test.waitForRendering(setup)
            return setup
        }

        function calls(kind) {
            return mock.calls.filter(c => c[0] === kind)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const setup = make()
            mouseClick(root.named(setup, "availabilityShareWith")[0])
            wait(30)
            // Another device's change is read again after each key.
            let n = 0
            const again = () => {
                mock.shown = Object.assign({}, root.view, { read: ++n })
                mock.agendasChanged()
            }
            compare(FormWalk.typingLost(this, 1, () => [setup], { between: again }), [])
        }

        // A card: its name, its agendas with their words, each share's line,
        // who keeps it, the link with Copy, Stop; nothing wider than a phone.
        function test_a_card_says_who_sees_what_and_who_keeps_it() {
            const setup = make()
            compare(root.named(setup, "availabilityServerLine")[0].text, "availability-server-sees:cloud.example.org")
            compare(root.named(setup, "availabilityName")[0].text, "For Sam")
            compare(root.named(setup, "availabilityChip").map(c => c.text), ["Personal", "Work · availability-not-busy-chip:" + JSON.stringify({ words: "Indisponible, Fermé" })], "a word that is its agenda's name, said once")
            compare(root.named(setup, "availabilityShareLine").map(l => l.text), ["availability-share-person", "availability-share-link"])
            compare(root.named(setup, "availabilityKeeper").map(l => l.text), ["availability-kept-by-devices", "availability-kept-while-open"])
            const links = root.named(setup, "availabilityLink")
            verify(!links[0].visible && links[1].visible, "a link only where the share has one")
            mouseClick(root.named(links[1], "linkCopy")[0])
            compare(mock.copied, [root.link])
            mouseClick(root.named(setup, "availabilityStop")[1])
            compare(calls("stop")[0][1], { id: "a1", way: "mirror-link", account: "cloud", who: "" })
            verify(setup.implicitWidth <= 412, "fits a phone upright: " + setup.implicitWidth)
        }

        // Share with…: who is asked; the way named in one sentence, another
        // one press away; Share sends the way chosen and closes.
        function test_share_with_names_the_way_and_shares_it() {
            const setup = make()
            mouseClick(root.named(setup, "availabilityShareWith")[0])
            const chooser = root.named(setup, "availabilityChooser")[0]
            verify(chooser !== undefined && chooser.visible)
            compare(calls("ways").length, 0, "a person: nothing asked before a name")
            const who = root.named(chooser, "availabilityWho")[0]
            who.forceActiveFocus()
            for (const key of [Qt.Key_S, Qt.Key_A, Qt.Key_M])
                keyClick(key)
            tryCompare(root.named(chooser, "availabilityWay")[0], "text", "availability-way-mirror-share:sam", 2000)
            compare(calls("ways").slice(-1)[0][1], { id: "a1", audience: "person", who: "sam" })
            mouseClick(root.named(chooser, "availabilityAnotherWay")[0])
            compare(root.named(chooser, "availabilityWay")[0].text, "availability-way-mirror-link-person")
            mouseClick(root.named(chooser, "availabilityAnotherWay")[0])
            mouseClick(root.named(chooser, "availabilityShare")[0])
            compare(calls("share")[0][1], { id: "a1", audience: "person", who: "sam", way: "mirror-share", account: "cloud", link: "", calendar: "", calendar_name: "" })
            tryCompare(setup, "asking", "")
        }

        // A way that writes busy times into a calendar of their own, where
        // the availability has none: Sioul never makes one by itself (the
        // hard rule of 3 December 2026). An empty calendar of the server is
        // chosen, or a new one under the name typed; Share waits for either.
        function test_a_mirror_s_calendar_is_chosen_or_named_never_made_by_itself() {
            const setup = make()
            mouseClick(root.named(setup, "availabilityShareWith")[0])
            const chooser = root.named(setup, "availabilityChooser")[0]
            chooser.askWho("sam")
            tryCompare(root.named(chooser, "availabilityWay")[0], "text", "availability-way-mirror-share:sam", 2000)
            verify(!root.named(chooser, "availabilityCalendarAsk")[0].visible, "the server's own way: nothing to choose")
            mouseClick(root.named(chooser, "availabilityAnotherWay")[0])
            verify(root.named(chooser, "availabilityCalendarAsk")[0].visible, "asked, in words")
            const box = root.named(chooser, "availabilityCalendar")[0]
            const name = root.named(chooser, "availabilityCalendarName")[0]
            const share = root.named(chooser, "availabilityShare")[0]
            compare(box.model.length, 2, "the empty calendar there, and a new one under a name typed")
            verify(share.enabled && !name.visible, "an empty calendar of the server, chosen")
            box.currentIndex = 1
            verify(name.visible && !share.enabled, "a new one: nothing before its name")
            name.text = "   "
            verify(!share.enabled, "a blank name is no name")
            name.text = "Busy, for Sam"
            verify(share.enabled)
            mouseClick(share)
            compare(calls("share")[0][1], { id: "a1", audience: "person", who: "", way: "mirror-link", account: "cloud", link: "", calendar: "", calendar_name: "Busy, for Sam" })
        }

        // A booking tool: your server's own page first; its link pasted
        // back before Share; a link alone needs no name.
        function test_a_booking_page_takes_its_link_pasted_back() {
            const setup = make()
            setup.asking = "a1"
            wait(30)
            const chooser = root.named(setup, "availabilityChooser")[0]
            const booking = root.named(chooser, "availabilityAudience").find(b => b.text === "availability-audience-booking")
            mouseClick(booking)
            compare(root.named(chooser, "availabilityWay")[0].text, "availability-way-appointments")
            verify(root.named(chooser, "availabilityOpenPage")[0].visible)
            verify(root.named(chooser, "availabilityBookingDirect")[0].visible, "the tool reading your server itself, said")
            const share = root.named(chooser, "availabilityShare")[0]
            verify(!share.enabled, "nothing to share before its link")
            root.named(chooser, "availabilityPasted")[0].text = "https://cloud.example.org/index.php/apps/calendar/appointment/abc"
            verify(share.enabled)
            mouseClick(share)
            compare(calls("share")[0][1], { id: "a1", audience: "booking", who: "", way: "appointments", account: "cloud", link: "https://cloud.example.org/index.php/apps/calendar/appointment/abc", calendar: "", calendar_name: "" })
            compare(setup.pageOf("appointments", "cloud"), "https://cloud.example.org/index.php/apps/calendar/")
        }

        // New availability…: a name and the agendas, none ticked; saved,
        // its "Share with…" opened.
        function test_a_new_availability_starts_with_no_agenda_ticked() {
            const setup = make()
            mouseClick(root.named(setup, "availabilityNew")[0])
            test.waitForRendering(setup)
            const boxes = root.named(setup, "availabilityAgenda")
            compare(boxes.map(b => b.checked), [false, false], "none ticked")
            mouseClick(boxes[0])
            root.named(setup, "availabilityNewName")[0].text = "Public"
            mouseClick(root.named(setup, "availabilitySave")[0])
            const saved = calls("save")[0][1]
            compare(saved.name, "Public")
            compare(saved.agendas, ["cloud/personal"], JSON.stringify(saved))
            compare(JSON.stringify(saved.words), "{}")
            verify(setup.making, "the form waits to be told it is written")
            tryCompare(setup, "asking", "new1", 2000, "its Share with… open once written")
            verify(!setup.making)
        }

        // Review 17 R17-7: « Enregistrer » waits while its save is on its way; a second press
        // (or a second click before the answer) makes no second availability.
        function test_a_double_press_makes_one_availability() {
            const setup = make()
            mouseClick(root.named(setup, "availabilityNew")[0])
            test.waitForRendering(setup)
            root.named(setup, "availabilityNewName")[0].text = "Public"
            const button = root.named(setup, "availabilitySave")[0]
            button.clicked()
            button.clicked()
            compare(calls("save").length, 1, "one save asked")
            compare(button.enabled, false, "it waits to be told")
            tryCompare(setup, "asking", "new1", 2000)
            compare(calls("save").length, 1, "still one")
        }

        // A save refused (no name…): said on the card once told, the form kept with what was typed.
        function test_a_refused_save_keeps_the_form() {
            const setup = make()
            mock.refuse = "availability-needs-name"
            mouseClick(root.named(setup, "availabilityNew")[0])
            test.waitForRendering(setup)
            root.named(setup, "availabilityNewName")[0].text = "Public"
            mouseClick(root.named(setup, "availabilitySave")[0])
            tryCompare(setup, "problem", "availability-needs-name", 2000)
            verify(setup.making, "kept open")
            compare(root.named(setup, "availabilityNewName")[0].text, "Public", "what was typed kept")
            // Another token's answer is not this form's.
            mock.agendaShared("availability-saved", JSON.stringify({ token: "someone else's", id: "x", problem: "" }))
            compare(setup.problem, "availability-needs-name")
            mock.refuse = ""
        }

        // What these busy times show: the placeholders' words of an agenda
        // folded into its chip while closed (no row of their own); one press
        // shows a field per agenda, with what the words do; a change is saved
        // for that agenda alone, an unchanged field saves nothing.
        function test_the_placeholders_words_are_typed_per_agenda() {
            const setup = make()
            compare(root.named(setup, "availabilityNotBusyLine").length, 0, "no row of their own")
            const chips = root.named(setup, "availabilityChip").map(c => c.text)
            verify(chips.some(t => t.indexOf("availability-not-busy-chip:" + JSON.stringify({ words: "Indisponible, Fermé" })) >= 0), JSON.stringify(chips))
            verify(chips.some(t => t === "Personal"), "an agenda without words: its name alone")
            verify(!root.named(setup, "availabilityNotBusyHelp")[0].visible, "closed at first")
            mouseClick(root.named(setup, "availabilityCounts")[0])
            test.waitForRendering(setup)
            verify(root.named(setup, "availabilityNotBusyHelp")[0].visible, "what the words do, said")
            const fields = root.named(setup, "availabilityNotBusy")
            compare(fields.map(f => f.text), ["", "Indisponible, Fermé"])
            fields[1].editingFinished()
            compare(calls("save").length, 0, "unchanged: nothing saved")
            fields[0].text = "Jour off"
            fields[0].editingFinished()
            compare(calls("save")[0][1], { id: "a1", not_busy: { "cloud/personal": "Jour off" } })
            const reads = mock.reads
            tryVerify(() => mock.reads > reads, 2000, "read again once told")
            test.waitForRendering(setup)
            verify(root.named(setup, "availabilityNotBusyHelp")[0].visible, "read again after the save, still open")
            verify(setup.implicitWidth <= 412, "fits a phone upright: " + setup.implicitWidth)
        }

        // How far ahead: a year unless shortened; another choice is saved for
        // that availability alone, the same one saves nothing; a horizon of
        // before that is none of those offered is offered too.
        function test_how_far_ahead_is_chosen_on_the_card() {
            mock.shown = Object.assign({}, root.view, { horizons: [14, 30, 60, 90, 180, 365] })
            const setup = make()
            mouseClick(root.named(setup, "availabilityCounts")[0])
            test.waitForRendering(setup)
            const box = root.named(setup, "availabilityHorizon")[0]
            verify(box.visible && root.named(setup, "availabilityHorizonHelp")[0].visible)
            compare(box.currentText, "availability-ahead-60", "the card's horizon")
            box.activated(box.currentIndex)
            compare(calls("save").length, 0, "the same: nothing saved")
            // As a person chooses with the arrows: each step says itself, and leaves what the box is bound to.
            while (box.currentIndex < box.count - 1)
                box.incrementCurrentIndex()
            compare(calls("save").pop()[1], { id: "a1", horizon: 365 })
            // A horizon of before, none of those offered: offered too, in its place.
            mock.shown = Object.assign({}, root.view, { horizons: [14, 30, 60, 90, 180, 365], items: [Object.assign({}, root.view.items[0], { horizon: 120 })] })
            setup.read()
            test.waitForRendering(setup)
            const again = root.named(setup, "availabilityHorizon")[0]
            compare(again.count, 7)
            compare(again.currentText, "availability-ahead-days:" + JSON.stringify({ days: "120" }))
        }

        // The working hours' switch, per Nextcloud.
        function test_working_hours_go_to_a_server_by_its_switch() {
            const setup = make()
            const box = root.named(setup, "availabilityHours")[0]
            compare(box.text, "availability-hours:cloud.example.org")
            mouseClick(box)
            compare(calls("hours")[0], ["hours", "cloud", true])
        }

        // Times for you (docs/areas.md, "Time for you"): each availability's switch, shown once
        // one is set, on unless switched off; switched off, saved for that availability alone.
        function test_times_for_you_count_as_busy_by_a_switch() {
            const none = make()
            compare(root.named(none, "availabilityForYou").filter(c => c.visible).length, 0, "none set: no switch")
            mock.shown = Object.assign({}, root.view, { for_you_set: true })
            const setup = make()
            const box = root.named(setup, "availabilityForYou").filter(c => c.visible)[0]
            compare(box.text, "availability-for-you")
            verify(box.checked, "on unless switched off")
            mouseClick(box)
            compare(calls("save")[0], ["save", { id: "a1", for_you: false }])
        }

        // Changed elsewhere (a sync, another device, a server's answer): read again.
        function test_a_change_elsewhere_is_read_again() {
            make()
            const before = mock.reads
            mock.agendasChanged()
            mock.agendaShared("availability", "{}")
            mock.agendaShared("cloud/personal", "{}")
            compare(mock.reads, before + 2, "the agendas and its own answers, not another agenda's")
        }
    }
}
