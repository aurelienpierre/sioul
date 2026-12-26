// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A calendar subscribed by its address (SubscribeForm.qml, AgendasSetup.qml, AgendaCard.qml;
// 18 November 2026) on a stand-in for Sioul, at a computer's width and at a
// phone's (412): Agenda ⚙ ▸ Your agendas offers "Subscribe to a calendar…",
// whose form says where Moodle and PRONOTE show their address, offers the
// official calendars of holidays, the person's country's first and another
// country's on asking, or says their country has none and offers the others
// (one chosen fills the address, the name and the kind; the Ministry's school
// holidays begin after class), sends what was said, and shows the server's
// refusal. A subscribed agenda's line says when
// it was read, and offers Refresh now, Change the address and Stop (asked
// once), its name and whether it holds holidays; nothing of a server's.
// Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1344
    height: 2600

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal agendaShared(string id, string answer)
        signal agendasChanged
        signal personsChanged
        // A new thing made on a side card (things.rs `make`): its token and {kind, id, problem}.
        signal thingMade(string token, string answer)

        property var calls: []
        // What the next subscription answers.
        property string refusal: ""
        // The person's country, as the settings say it: "FR"; "DE", one with no official calendar here.
        property string home: "FR"

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        function agendasSetup() { return JSON.stringify(root.view) }
        function setAgendaField(id, field, value) { return "" }
        function setAgendaBusy(id, counts) { mock.calls = mock.calls.concat([["busy", id, counts]]); return "" }
        function readAgendaSharing(id) { mock.calls = mock.calls.concat([["sharing", id]]) }
        // The offer read off the window's thread (`ask("subscribe-officials")`), said by
        // `answered` at once, or held (`holdOffer`) until `answerOffer()`.
        signal answered(string key, string answer)
        property bool holdOffer: false
        property int offerAsks: 0
        function ask(kind, json) {
            // The agendas' page, as `agendas_setup` reads it, at once.
            if (kind === "agendas-setup") {
                const view = mock.agendasSetup()
                mock.answered(kind + " " + json, view)
                return view
            }
            if (kind !== "subscribe-officials")
                return ""
            mock.offerAsks += 1
            if (mock.holdOffer)
                return ""
            const answer = mock.subscribeOfficials()
            mock.answered(kind + " " + json, answer)
            return answer
        }
        function answerOffer() {
            mock.answered("subscribe-officials {}", mock.subscribeOfficials())
        }
        // As `subscriptions::officials` orders them: the person's country first, when it has some.
        function subscribeOfficials() {
            const france = { code: "FR", name: "France" }
            const uk = { code: "GB", name: "United Kingdom" }
            return JSON.stringify({
                home: mock.home,
                home_name: mock.home === "FR" ? "France" : mock.home === "GB" ? "United Kingdom" : "Germany",
                countries: mock.home === "GB" ? [uk, france] : [france, uk],
                officials: [
                    { id: "fr-public-metropole", country: "FR", holidays: "public", name: "Public holidays · Métropole", hint: "", url: "https://etalab.github.io/jours-feries-france-data/ics/jours_feries_metropole.ics", after_class: false, taken: false },
                    { id: "fr-public-guyane", country: "FR", holidays: "public", name: "Public holidays · Guyane", hint: "", url: "https://etalab.github.io/jours-feries-france-data/ics/jours_feries_guyane.ics", after_class: false, taken: false },
                    { id: "fr-school-zone-a", country: "FR", holidays: "school", name: "School holidays · Zone A", hint: "Besançon, Bordeaux", url: "https://fr.ftp.opendatasoft.com/openscol/fr-en-calendrier-scolaire/Zone-A.ics", after_class: true, taken: false },
                    { id: "gb-public-scotland", country: "GB", holidays: "public", name: "Public holidays · Scotland", hint: "", url: "https://www.gov.uk/bank-holidays/scotland.ics", after_class: false, taken: false }
                ]
            })
        }
        // A subscription made by the forms' thread (`agendaAct("subscribe")`), told a moment later
        // by `thingWritten` with its token, as `agenda_act` answers; held (`holdActs`), answered by
        // the test (`answerAct`).
        property bool holdActs: false
        property var actTokens: []
        // The status line (a subscription's problem heard once its form was opened again).
        property string status: ""
        function agendaAct(token, act, json) {
            mock.calls = mock.calls.concat([["subscribe", JSON.parse(json)]])
            mock.actTokens = mock.actTokens.concat([token])
            if (mock.holdActs)
                return
            const answer = mock.refusal === "" ? { id: "timetable", problem: "" } : { id: "", problem: mock.refusal }
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(Object.assign({ kind: "agenda", act: act }, answer))))
        }
        function answerAct(at, answer) {
            mock.thingWritten(mock.actTokens[at], JSON.stringify(Object.assign({ kind: "agenda", act: "subscribe" }, answer)))
        }
        function setSubscriptionField(id, field, value) { mock.calls = mock.calls.concat([["field", id, field, value]]); return "" }
        function refreshSubscription(id) { mock.calls = mock.calls.concat([["refresh", id]]); return "" }
        function stopSubscription(id) { mock.calls = mock.calls.concat([["stop", id]]); return "" }
        // An agenda's person, written by the forms' thread (`personAct("agenda-person")`, review 63
        // R63-10) and told a moment later; the old synchronous writer counted, never to be called.
        signal thingWritten(string token, string answer)
        property int personsWrittenHere: 0
        function setAgendaPerson(place, field, person) { mock.personsWrittenHere += 1; return "" }
        function personAct(token, act, json) {
            const args = JSON.parse(json)
            if (act === "agenda-person")
                mock.calls = mock.calls.concat([["person", args.place, args.field, args.person]])
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "person", id: args.person || "", act: act, problem: "" })))
        }
        function household() { return "{}" }
    }

    readonly property var row: ({ colour: "#4c6b5c", events: true, tasks: false, whose: "yours", person: "", area: "admin+leisure", reaches: "all-day", access: "read", server_read_only: true, for_work: false, said: false, kept_hidden: false, parent: "", parent_address: "", parent_answers: "mail", standing: [], titles: false, busy_time: { counts: false, from: "default", server: false, pending: false, changeable: true, line: "" }, synced: "Read Wed 19 Nov 08:00.", synced_warn: false, shared_with: null })
    readonly property var view: ({
        agendas: [
            Object.assign({}, root.row, { id: "subscribed/timetable", name: "Lycée timetable", place: "example.org", server: null, subscription: { id: "timetable", url: "https://school.example.org/calendar/export_execute.php?userid=7&authtoken=0123", name: "", holidays: "", days_off: false, after_class: false, line: "Read Wed 19 Nov 08:00." } }),
            Object.assign({}, root.row, { id: "subscribed/zone-a", name: "Zone A", place: "opendatasoft.com", server: null, busy_time: { counts: false, from: "holidays", server: false, pending: false, changeable: false, short: "agenda-busy-short-holidays", line: "agenda-busy-holidays" }, subscription: { id: "zone-a", url: "https://fr.ftp.opendatasoft.com/openscol/fr-en-calendrier-scolaire/Zone-A.ics", name: "Zone A", holidays: "school", days_off: false, after_class: true, line: "Not read on this device yet." } }),
            // An entry that does not read here (F20): its line, and Stop alone.
            Object.assign({}, root.row, { id: "subscribed/unread", name: "Unread", place: "example.org", server: null, subscription: { id: "unread", url: "", name: "", holidays: "", days_off: false, after_class: false, engagements: false, unread: true, line: "This calendar's settings do not read here." } })
        ],
        pairs: [],
        children: { kinds: [], yours: [], follow_ups: true, any: false },
        accounts: [{ id: "local", name: "this computer", google: false }],
        persons: { child: [{ id: "p-lea", name: "Léa" }], partner: [], parent: [], someone: [{ id: "p-lea", name: "Léa" }, { id: "p-kim", name: "Kim" }] }
    })

    Component {
        id: setupComponent

        AgendasSetup {
            width: root.width
            sioul: mock
            theme: testTheme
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

    function one(item, name) {
        const found = root.named(item, name)
        return found.length > 0 ? found[0] : null
    }

    // Nothing wider than the panel: the form and the lines fit a phone.
    // The items of `item`, but inside the agendas' table, which scrolls sideways within its own
    // width rather than cut a value: the table itself counts, never what it scrolls.
    function outside(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            if (child.objectName !== "agendaTable")
                root.outside(child, test, out)
        }
        return out
    }

    function fits(item) {
        const wide = root.outside(item, c => c.visible && c.width > 0 && c.mapToItem(item, 0, 0).x + c.width > item.width + 1)
        return wide.filter(c => !(c instanceof Repeater))
    }

    TestCase {
        name: "Subscribe"
        when: windowShown

        function init() {
            mock.calls = []
            mock.refusal = ""
            mock.home = "FR"
            mock.holdOffer = false
            mock.offerAsks = 0
            mock.holdActs = false
            mock.actTokens = []
            mock.status = ""
            root.width = 1344
        }

        function test_the_form_offers_an_address_and_the_official_calendars_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        function test_the_form_offers_an_address_and_the_official_calendars(data) {
            root.width = data.width
            const setup = made()
            const open = root.one(setup, "agendaSubscribe")
            verify(open.visible, "Subscribe to a calendar… beside New agenda…")
            mouseClick(open)
            const form = root.one(setup, "subscribeForm")
            verify(form.visible)
            verify(!root.one(setup, "agendaSubscribe").visible, "the button folds away while the form is open")
            compare(root.one(form, "subscribeWhereMoodle").text, "subscribe-where-moodle")
            compare(root.one(form, "subscribeWherePronote").text, "subscribe-where-pronote")
            // The person's country's official calendars: public holidays by territory, school holidays by zone.
            compare(root.one(form, "subscribeOfficial").text, "subscribe-official:France")
            verify(!root.one(form, "subscribeCountry").visible, "the person's country first, no list of countries")
            const publics = root.one(form, "subscribePublic")
            const schools = root.one(form, "subscribeSchool")
            compare(publics.count, 3, "a line to choose, then two territories")
            compare(schools.count, 2)
            schools.currentIndex = 1
            schools.activated(1)
            compare(root.one(form, "subscribeAddress").text, "https://fr.ftp.opendatasoft.com/openscol/fr-en-calendrier-scolaire/Zone-A.ics")
            compare(root.one(form, "subscribeName").text, "School holidays · Zone A")
            compare(root.one(form, "subscribeKind").currentIndex, 2, "school holidays")
            verify(root.one(form, "subscribeAfterClass").visible && root.one(form, "subscribeAfterClass").checked, "the Ministry's begin after class")
            verify(!root.one(form, "subscribeBusy").visible, "holidays are never your busy time")
            verify(!root.one(form, "subscribeDaysOff").checked, "school holidays are no days off unless said")
            // Whose it is: the control of each agenda's line (WhoseFields.qml), Léa chosen.
            root.one(form, "agendaWhose").activated(1)
            root.one(form, "agendaPerson").activated(1)
            waitForRendering(setup)
            const make = root.one(form, "subscribeMake")
            mouseClick(make)
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            const sent = mock.calls.find(c => c[0] === "subscribe")[1]
            compare(sent.url, "https://fr.ftp.opendatasoft.com/openscol/fr-en-calendrier-scolaire/Zone-A.ics")
            compare(sent.id, "fr-school-zone-a", "kept under the official calendar's id")
            compare(sent.holidays, "school")
            compare(sent.after_class, true)
            compare(sent.days_off, false)
            compare(sent.engagements, null, "holidays: never said busy")
            compare(sent.whose, "child", "a child's timetable goes to that child")
            compare(sent.person, "", "a person chosen goes by key, as the line writes it")
            compare(JSON.stringify(mock.calls.find(c => c[0] === "person")), JSON.stringify(["person", "subscribed/timetable", "person", "p-lea"]))
            verify(!form.visible, "done: the form folds away")
            compare(root.fits(setup).length, 0, "nothing wider than the panel")
        }

        // The official calendars are read off the window's thread (`ask("subscribe-officials")`):
        // none offered before the answer, then the person's country's; an answer coming after the
        // person chose another country keeps that choice; the form opened again shows the person's
        // country again.
        function test_the_official_calendars_are_read_off_the_window_s_thread() {
            mock.holdOffer = true
            const setup = made()
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            verify(form.visible)
            compare(mock.offerAsks, 1, "asked when it opens")
            compare(form.officials.length, 0, "nothing before its answer")
            mock.answerOffer()
            compare(form.officials.length, 4, "its answer taken")
            compare(form.country, "FR")
            verify(!form.elsewhere)
            // Another country chosen; an answer coming then keeps that choice.
            mouseClick(root.one(form, "subscribeAnotherCountry"))
            form.showCountry("GB")
            mock.home = "GB"
            mock.answerOffer()
            compare(form.country, "GB", "the choice kept")
            verify(form.elsewhere)
            compare(form.offer.home, "GB", "the new answer taken")
            // Opened again: asked again, the person's own country shown.
            mock.holdOffer = false
            mock.home = "FR"
            form.begin()
            compare(mock.offerAsks, 2)
            compare(form.country, "FR")
            verify(!form.elsewhere)
        }

        function test_another_country_s_calendars_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // "Another country…": the countries by name, one chosen shows its calendars alone, one of
        // them chosen fills the form; a country with no school holidays here offers none.
        function test_another_country_s_calendars(data) {
            root.width = data.width
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            const another = root.one(form, "subscribeAnotherCountry")
            verify(another.visible)
            mouseClick(another)
            verify(!another.visible)
            compare(root.one(form, "subscribeOfficial").text, "subscribe-official-by-country")
            const countries = root.one(form, "subscribeCountry")
            verify(countries.visible)
            compare(countries.count, 3, "a line to choose, then each country by its name")
            compare(countries.textAt(2), "United Kingdom")
            verify(!root.one(form, "subscribePublic").visible && !root.one(form, "subscribeSchool").visible, "no country chosen yet")
            countries.currentIndex = 2
            countries.activated(2)
            const publics = root.one(form, "subscribePublic")
            verify(publics.visible)
            compare(publics.count, 2, "the United Kingdom's alone")
            verify(!root.one(form, "subscribeSchool").visible, "no school holidays offered there")
            publics.currentIndex = 1
            publics.activated(1)
            compare(root.one(form, "subscribeAddress").text, "https://www.gov.uk/bank-holidays/scotland.ics")
            compare(root.one(form, "subscribeName").text, "Public holidays · Scotland")
            compare(root.one(form, "subscribeKind").currentIndex, 1)
            verify(root.one(form, "subscribeDaysOff").checked, "public holidays count as days off by default")
            // Back to the person's own country, among the others.
            countries.currentIndex = 1
            countries.activated(1)
            compare(root.one(form, "subscribePublic").count, 3)
            verify(root.one(form, "subscribeSchool").visible)
            countries.currentIndex = 2
            countries.activated(2)
            root.one(form, "subscribePublic").currentIndex = 1
            root.one(form, "subscribePublic").activated(1)
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            const sent = mock.calls.find(c => c[0] === "subscribe")[1]
            compare(sent.id, "gb-public-scotland")
            compare(sent.holidays, "public")
            compare(sent.days_off, true)
            compare(root.fits(setup).length, 0, "nothing wider than the panel")
            // Opened again: the person's country first once more.
            mouseClick(root.one(setup, "agendaSubscribe"))
            verify(!root.one(form, "subscribeCountry").visible && root.one(form, "subscribeAnotherCountry").visible)
            compare(root.one(form, "subscribePublic").count, 3)
        }

        // The person's country first, whichever it is: the United Kingdom's own, France's on asking.
        function test_the_person_s_country_comes_first() {
            mock.home = "GB"
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            compare(root.one(form, "subscribeOfficial").text, "subscribe-official:United Kingdom")
            compare(root.one(form, "subscribePublic").count, 2)
            compare(root.one(form, "subscribePublic").textAt(1), "Public holidays · Scotland")
            verify(!root.one(form, "subscribeSchool").visible)
            mouseClick(root.one(form, "subscribeAnotherCountry"))
            compare(root.one(form, "subscribeCountry").textAt(1), "United Kingdom", "the person's own first among the countries")
        }

        // A country with no official calendar here: one sentence says so, the others offered at once.
        function test_a_country_with_none_is_said_and_the_others_offered() {
            root.width = 412
            mock.home = "DE"
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            compare(root.one(form, "subscribeOfficial").text, "subscribe-official-none:Germany")
            verify(!root.one(form, "subscribeAnotherCountry").visible, "the countries are offered already")
            const countries = root.one(form, "subscribeCountry")
            verify(countries.visible)
            compare(countries.count, 3)
            compare(countries.textAt(1), "France")
            verify(!root.one(form, "subscribePublic").visible)
            countries.currentIndex = 1
            countries.activated(1)
            compare(root.one(form, "subscribePublic").count, 3)
            compare(root.one(form, "subscribeSchool").count, 2)
            compare(root.fits(setup).length, 0, "nothing wider than the panel")
        }

        function test_a_calendar_of_events_may_be_your_busy_time_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // The review's F41, in the form: a calendar of events may be said your own busy time as it
        // is added, off unless ticked, and sent; one of holidays never shows the tick.
        function test_a_calendar_of_events_may_be_your_busy_time(data) {
            root.width = data.width
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            const busy = root.one(form, "subscribeBusy")
            verify(busy.visible, "a calendar of events, as the form opens")
            verify(!busy.checked, "off unless ticked")
            compare(busy.text, "agenda-busy-time", "one sentence, the extension's switch's too")
            verify(root.one(form, "subscribeBusyHelp").visible)
            compare(root.one(form, "subscribeBusyHelp").text, "agenda-busy-time-help")
            root.one(form, "subscribeAddress").text = "https://calendar.example.org/appointments.ics"
            mouseClick(busy)
            verify(busy.checked)
            // Said to hold holidays: the tick goes, and nothing busy is sent.
            const kind = root.one(form, "subscribeKind")
            kind.currentIndex = 1
            kind.activated(1)
            verify(!busy.visible)
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            compare(mock.calls[mock.calls.length - 1][1].engagements, null)
            // Opened again, a calendar of events ticked: sent so.
            mouseClick(root.one(setup, "agendaSubscribe"))
            verify(busy.visible && !busy.checked, "opened again: off")
            root.one(form, "subscribeAddress").text = "https://calendar.example.org/appointments.ics"
            // Laid out again before the click lands on it.
            waitForItemPolished(setup)
            waitForItemPolished(form)
            mouseClick(busy)
            verify(busy.checked)
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            const sent = mock.calls[mock.calls.length - 1][1]
            compare(sent.holidays, "")
            compare(sent.engagements, true)
            // Unticked: sent as not busy.
            mouseClick(root.one(setup, "agendaSubscribe"))
            root.one(form, "subscribeAddress").text = "https://calendar.example.org/classes.ics"
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            compare(mock.calls[mock.calls.length - 1][1].engagements, false)
            // A co-worker's agenda (someone else's, a name typed): never your busy time, no tick offered.
            mouseClick(root.one(setup, "agendaSubscribe"))
            root.one(form, "subscribeAddress").text = "https://calendar.example.org/kim.ics"
            root.one(form, "agendaWhose").activated(4)
            verify(!busy.visible, "someone else's: never your time")
            const typed = root.one(form, "agendaSharedName")
            verify(typed.visible, "no person chosen: a name typed")
            typed.text = "Kim"
            typed.editingFinished()
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            const theirs = mock.calls[mock.calls.length - 1][1]
            compare(JSON.stringify([theirs.whose, theirs.person, theirs.engagements]), JSON.stringify(["someone", "Kim", false]))
            compare(root.fits(setup).length, 0, "nothing wider than the panel")
        }

        // « New person… » in « Subscribe to a calendar… » (inline in Agenda ⚙'s panel): the new
        // person's card opens over the panel, never in the window's card host under it; the
        // person made with its token is the form's, and the subscription's once made; another
        // token's sets nothing (review 62 R62-6).
        function test_a_new_person_s_card_opens_over_the_panel() {
            const setup = made()
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            verify(form.visible)
            root.one(form, "subscribeAddress").text = "https://school.example.org/noe.ics"
            root.one(form, "agendaWhose").activated(1)
            const chooser = root.one(form, "agendaPerson")
            compare(form.personCard(), null, "made at its first use")
            chooser.activated(chooser.entries.length - 1)
            const popup = form.personCard()
            verify(popup !== null)
            tryCompare(popup, "opened", true)
            verify(popup.modal)
            compare(popup.card.kind, "person")
            verify(popup.card.making)
            compare(popup.fill.relation, "child")
            const asker = popup.fill.asker
            mock.thingMade("agenda-person-0-new-person-1-2", JSON.stringify({ kind: "person", id: "p-other", problem: "" }))
            compare(form.personId, "", "another's person: nothing")
            verify(popup.visible)
            mock.thingMade(asker + "-new-person-1-2", JSON.stringify({ kind: "person", id: "p-noe", problem: "" }))
            compare(form.personId, "p-noe")
            tryCompare(popup, "visible", false)
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            compare(JSON.stringify(mock.calls.find(c => c[0] === "person")), JSON.stringify(["person", "subscribed/timetable", "person", "p-noe"]))
            compare(mock.personsWrittenHere, 0, "the agenda's person written off the window's thread")
        }

        // A subscription is made by the forms' thread (`agendaAct("subscribe")`), never the window's:
        // nothing said before its answer; a second press while it is asked sends nothing; refused,
        // said in the form, which stays; the answer of a form opened again since says its problem
        // in the status line only (implementer 81).
        function test_a_subscription_waits_for_its_answer_once() {
            root.width = 412
            mock.holdActs = true
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            root.one(form, "subscribeAddress").text = "https://calendar.example.org/a.ics"
            const make = root.one(form, "subscribeMake")
            mouseClick(make)
            mouseClick(make)
            compare(mock.calls.filter(c => c[0] === "subscribe").length, 1, "one subscription while it is asked")
            verify(form.visible && form.making !== "", "nothing said before the answer")
            // Cancel would cancel nothing while it is asked: Make and Cancel wait (review 81 R81-N3).
            verify(!make.enabled && !root.one(form, "subscribeCancel").enabled, "Make and Cancel wait")
            mock.answerAct(0, { id: "", problem: "subscribe-not-address" })
            verify(make.enabled && root.one(form, "subscribeCancel").enabled, "free again once answered")
            compare(root.one(form, "subscribeProblem").text, "subscribe-not-address", "its refusal said")
            verify(form.visible, "the form stays")
            compare(form.making, "")
            mouseClick(make)
            compare(mock.calls.filter(c => c[0] === "subscribe").length, 2, "asked again once answered")
            form.begin()
            mock.answerAct(1, { id: "", problem: "subscribe-not-address" })
            compare(mock.status, "subscribe-not-address", "a form opened again: said in the status line")
            compare(root.one(form, "subscribeProblem").text, "", "never in the form opened again")
        }

        // Review 81 R81-1, R81-N2: the person chosen when the subscription was asked is written on
        // it, never one chosen after, and still when the form was opened again before the answer.
        function test_a_subscription_keeps_the_person_chosen_when_asked() {
            root.width = 412
            mock.holdActs = true
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            root.one(form, "subscribeAddress").text = "https://calendar.example.org/a.ics"
            form.whose = "child"
            form.personId = "p-noe"
            mouseClick(root.one(form, "subscribeMake"))
            compare(mock.calls.filter(c => c[0] === "subscribe").length, 1)
            form.personId = "p-lou"
            mock.answerAct(0, { id: "timetable", problem: "" })
            tryVerify(() => mock.calls.filter(c => c[0] === "person").length === 1, 2000, "the person written")
            compare(JSON.stringify(mock.calls.filter(c => c[0] === "person")), JSON.stringify([["person", "subscribed/timetable", "person", "p-noe"]]), "the person as chosen when asked")
            // Asked, then the form opened again before its answer: written all the same.
            mock.calls = []
            tryVerify(() => !form.visible, 2000, "subscribed: the form put away")
            mouseClick(root.one(setup, "agendaSubscribe"))
            const again = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            root.one(again, "subscribeAddress").text = "https://calendar.example.org/b.ics"
            again.whose = "child"
            again.personId = "p-noe"
            mouseClick(root.one(again, "subscribeMake"))
            compare(mock.calls.filter(c => c[0] === "subscribe").length, 1)
            again.begin()
            compare(again.personId, "", "the form opened afresh")
            mock.answerAct(1, { id: "b-ics", problem: "" })
            tryVerify(() => mock.calls.filter(c => c[0] === "person").length === 1, 2000, "the person written for the subscription made")
            compare(JSON.stringify(mock.calls.filter(c => c[0] === "person")), JSON.stringify([["person", "subscribed/b-ics", "person", "p-noe"]]))
        }

        // An address typed: no official id; the server's refusal said, the form kept.
        function test_a_refusal_is_said_and_the_form_stays() {
            root.width = 412
            const setup = made()
            waitForRendering(setup)
            mouseClick(root.one(setup, "agendaSubscribe"))
            const form = root.one(setup, "subscribeForm")
            waitForRendering(setup)
            const publics = root.one(form, "subscribePublic")
            publics.currentIndex = 1
            publics.activated(1)
            compare(root.one(form, "subscribeKind").currentIndex, 1)
            verify(root.one(form, "subscribeDaysOff").checked, "public holidays count as days off by default")
            verify(!root.one(form, "subscribeAfterClass").visible)
            const address = root.one(form, "subscribeAddress")
            address.text = ""
            verify(!root.one(form, "subscribeMake").enabled, "nothing to subscribe to")
            address.forceActiveFocus()
            keyClick("h")
            address.text = "http://calendar.example.org/a.ics"
            mock.refusal = "Only an address beginning with https:// or webcal:// is read."
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            compare(mock.calls[0][1].id, "", "typed by hand: no official id")
            compare(root.one(form, "subscribeProblem").text, mock.refusal)
            verify(form.visible, "the form stays, to change the address")
            mouseClick(root.one(form, "subscribeCancel"))
            verify(!form.visible && root.one(setup, "agendaSubscribe").visible)
        }

        // A contact card's « Lire » (shared availability §3.2): the form opens with the card's
        // address and someone else's name filled in, never your busy time; Subscribe sends them.
        function test_a_card_s_address_fills_the_form() {
            const setup = made()
            setup.askSubscribe("https://agenda.example.net/sam/busy", "Sam Exemple")
            waitForRendering(setup)
            const form = root.one(setup, "subscribeForm")
            verify(form.visible, "the form open")
            compare(root.one(form, "subscribeAddress").text, "https://agenda.example.net/sam/busy")
            compare(root.one(form, "subscribeName").text, "Sam Exemple")
            compare(form.whose, "someone")
            mouseClick(root.one(form, "subscribeMake"))
            tryCompare(form, "making", "", 2000, "answered by the forms' thread")
            const asked = mock.calls.filter(c => c[0] === "subscribe")[0][1]
            compare([asked.url, asked.whose, asked.person, asked.engagements], ["https://agenda.example.net/sam/busy", "someone", "Sam Exemple", false])
            // Opened afresh from its own button: nothing of the card left.
            setup.askSubscribe("", "")
            compare(root.one(form, "subscribeAddress").text, "")
            compare(form.whose, "yours")
        }

        function test_a_subscribed_agenda_s_line_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // An agenda's card, opened: what it holds.
        function card(setup, id) {
            setup.openCard(id)
            const dialog = setup.card()
            tryCompare(dialog, "opened", true)
            waitForRendering(dialog.contentItem)
            return dialog.contentItem
        }

        // The page, laid out before anything is pressed (its rows would otherwise lie under the first press).
        function made() {
            const setup = createTemporaryObject(setupComponent, root)
            waitForRendering(setup)
            return setup
        }

        // The card closed, and gone from over the window before the next test.
        function closeCard(setup) {
            const dialog = setup.card()
            if (dialog === null)
                return
            dialog.close()
            tryCompare(dialog, "visible", false)
        }

        function shown(item, name) {
            return root.named(item, name).filter(c => c.visible)
        }

        // Its line on this device, Refresh now, Change the address, Stop asked once, in its card;
        // no server's block, no server asked who sees it.
        function test_a_subscribed_agenda_s_line(data) {
            root.width = data.width
            const setup = made()
            const timetable = card(setup, "subscribed/timetable")
            wait(100)
            compare(mock.calls.filter(c => c[0] === "sharing").length, 0, "no server asked who sees it")
            const lines = shown(timetable, "subscriptionLine")
            compare(lines.length, 1)
            compare(lines[0].text, "Read Wed 19 Nov 08:00.")
            verify(shown(timetable, "agendaRename").length === 0 && shown(timetable, "agendaRemove").length === 0, "no server's rename nor removal")
            mouseClick(shown(timetable, "subscriptionRefresh")[0])
            compare(mock.calls[mock.calls.length - 1], ["refresh", "timetable"])
            mouseClick(shown(timetable, "subscriptionChange")[0])
            const address = shown(timetable, "subscriptionAddress")[0]
            compare(address.text, "https://school.example.org/calendar/export_execute.php?userid=7&authtoken=0123", "your own address, to change")
            address.text = "https://school.example.org/calendar/export_execute.php?userid=7&authtoken=4567"
            mouseClick(shown(timetable, "subscriptionAddressSave")[0])
            compare(mock.calls[mock.calls.length - 1], ["field", "timetable", "url", "https://school.example.org/calendar/export_execute.php?userid=7&authtoken=4567"])
            mouseClick(shown(timetable, "subscriptionStop")[0])
            compare(mock.calls.filter(c => c[0] === "stop").length, 0, "asked first")
            mouseClick(shown(timetable, "subscriptionStopConfirm")[0])
            compare(mock.calls[mock.calls.length - 1], ["stop", "timetable"])
            tryCompare(setup.card(), "visible", false, 1000, "stopped: its card closes")
            compare(root.fits(setup).length, 0, "nothing wider than the panel")
        }

        // A calendar of school holidays: its kind and after class; whether its days count as days
        // off is Settings ▸ Hours' alone (24 November 2026), so no switch of it here.
        function test_a_holidays_calendar_says_its_kind() {
            const setup = made()
            const zone = card(setup, "subscribed/zone-a")
            compare(shown(zone, "subscriptionKind")[0].currentIndex, 2)
            verify(shown(zone, "subscriptionAfterClass")[0].checked)
            compare(shown(zone, "subscriptionDaysOff").length, 0, "the days off: Settings ▸ Hours' alone")
            compare(shown(zone, "subscriptionLine")[0].text, "Not read on this device yet.")
            closeCard(setup)
        }

        // The review's F41, on its row since 26 November 2026: "Counts as busy time" on a calendar
        // of events, off until turned, then sent; on one of holidays shown off and not to be turned;
        // its colour chosen on its row.
        function test_own_engagements_and_its_colour() {
            const setup = made()
            const switches = root.named(setup, "agendaBusy")
            const timetable = switches[0]
            verify(timetable.visible && timetable.enabled && !timetable.checked, "off unless turned")
            timetable.toggle()
            timetable.toggled()
            compare(mock.calls[mock.calls.length - 1], ["busy", "subscribed/timetable", true])
            verify(!switches[1].visible, "holidays act through the days off alone: no switch")
            compare(root.named(root.named(setup, "agendaSetup")[1], "agendaBusyLine")[0].text, "agenda-busy-short-holidays", "and its cell says why")
            compare(shown(setup, "agendaBusyLegend").length, 1, "what it does, said once")
            compare(shown(setup, "subscriptionEngagements").length, 0, "one place: its row")
            // Its colour, chosen in place on its row, kept with its settings.
            mouseClick(root.named(root.named(setup, "agendaSetup")[0], "agendaRowColour")[0])
            tryVerify(() => root.all(root.Overlay.overlay, c => c.objectName === "agendaColour" && c.visible).length === 8)
            mouseClick(root.all(root.Overlay.overlay, c => c.objectName === "agendaColour" && c.visible)[1])
            verify(mock.calls.some(c => c[0] === "field" && c[1] === "timetable" && c[2] === "colour"), JSON.stringify(mock.calls))
        }

        // The review's F19 and F20: settings that do not read: the line says so, and Stop alone is offered.
        function test_a_calendar_whose_settings_do_not_read() {
            root.width = 412
            const setup = made()
            const unread = card(setup, "subscribed/unread")
            const lines = shown(unread, "subscriptionLine")
            compare(lines.length, 1)
            compare(lines[0].text, "This calendar's settings do not read here.")
            compare(shown(unread, "subscriptionRefresh").length, 0)
            compare(shown(unread, "subscriptionChange").length, 0)
            compare(shown(unread, "subscriptionName").length, 0)
            compare(shown(unread, "subscriptionStop").length, 1, "Stop stays")
            compare(root.fits(setup).length, 0, "nothing wider than the panel")
            closeCard(setup)
        }
    }
}
