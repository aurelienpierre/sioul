// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Extensions (ExtensionsTab.qml, docs/extensions.md) on a
// stand-in for Sioul: what an extension brings, the sites it talks to and
// whether it keeps a sign-in are said before anything is enabled; each
// button shows only where it does something; each agenda it brought says
// where its lessons go, its name as plain text, and a calendar chosen goes
// back to Sioul; each set of contacts says where its contacts go, and an
// address book chosen goes back to Sioul; each set of tasks says where its
// tasks go or that it is not brought, and a list chosen goes back to Sioul;
// Remove asks whether to leave its
// lessons in your calendars (left unless you say otherwise) and says its
// contacts stay; a choice the extension asks before its sign-in is
// searchable, and the one chosen goes back to it.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string extensions: ""
        property string extensionSignInForm: ""
        // The window's status line (`sioul.status`).
        property string status: ""
        property int pages: 0
        property var asked: []

        signal extensionChoices(string id, string choices)

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function viewFlag(key) {
            return false
        }
        function extensionCredentials(id, values) {
            mock.asked = mock.asked.concat(["creds " + id + " " + values])
        }
        function extensionsPage() {
            mock.pages += 1
        }
        function extensionEnable(id) {
            mock.asked = mock.asked.concat(["enable " + id])
        }
        function extensionSignIn(id, choice) {
            mock.asked = mock.asked.concat(["sign-in " + id + " " + choice])
        }
        function extensionDisable(id) {
            mock.asked = mock.asked.concat(["disable " + id])
        }
        function extensionRemove(id, keep) {
            mock.asked = mock.asked.concat(["remove " + id + " " + keep])
        }
        function extensionAccept(id) {
            mock.asked = mock.asked.concat(["accept " + id])
        }
        // What Agenda ⚙ knows to make a calendar (`agenda::setup`), and its making (`servers::make`).
        signal personsChanged
        function agendasSetup() {
            return JSON.stringify({ accounts: [{ id: "cloud", name: "you@cloud.example.org", google: false }, { id: "local", name: "this computer", google: false }], persons: { partner: [{ id: "p-sam", name: "Sam" }], child: [], parent: [], someone: [{ id: "p-sam", name: "Sam" }] } })
        }
        // An agenda made by the forms' thread (`agendaAct("new")`), told a moment later by
        // `thingWritten` with its token, as `agenda_act` answers.
        signal thingWritten(string token, string answer)
        // Held (`holdActs`): answered by the test with the token kept (`actTokens`).
        property bool holdActs: false
        property var actTokens: []
        function agendaAct(token, act, json) {
            const asked = JSON.parse(json)
            mock.asked = mock.asked.concat(["new " + asked.account + " " + asked.name + " " + asked.owner + " " + asked.events + " " + asked.tasks])
            mock.actTokens = mock.actTokens.concat([token])
            if (mock.holdActs)
                return
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "agenda", act: act, place: asked.account + "/new", problem: "" })))
        }
        // An agenda's person, written by the forms' thread (`personAct("agenda-person")`, review 63
        // R63-10); the old synchronous writer counted, never to be called.
        property int personsWrittenHere: 0
        function setAgendaPerson(place, field, person) {
            mock.personsWrittenHere += 1
            return ""
        }
        function personAct(token, act, json) {
            const args = JSON.parse(json)
            if (act === "agenda-person")
                mock.asked = mock.asked.concat(["person " + args.place + " " + args.field + " " + args.person])
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "person", act: act, problem: "" })))
        }
        function household() { return "{}" }
        function extensionCalendar(id, agenda, choice) {
            mock.asked = mock.asked.concat(["calendar " + id + " " + agenda + " " + choice])
        }
        function extensionBook(id, contactSet, choice) {
            mock.asked = mock.asked.concat(["book " + id + " " + contactSet + " " + choice])
        }
        function extensionClients(id, contactSet, mine) {
            mock.asked = mock.asked.concat(["clients " + id + " " + contactSet + " " + mine])
        }
        // An extension's log, the newest first (`extensions::log_json`); what was copied.
        property var logLines: []
        property string copied: ""
        function extensionLog(id) {
            mock.asked = mock.asked.concat(["log " + id])
            return JSON.stringify({ title: "The log of " + id, lines: mock.logLines })
        }
        function copyText(text) {
            mock.copied = text
            return true
        }
        // The versions and the list (Part C): an update taken, all at once, the list read again.
        function extensionUpdate(id) {
            mock.asked = mock.asked.concat(["update " + id])
        }
        function extensionsUpdateAll() {
            mock.asked = mock.asked.concat(["update all"])
        }
        function extensionsReadList() {
            mock.asked = mock.asked.concat(["read list"])
        }
        function extensionsTrustSource(address) {
            mock.asked = mock.asked.concat(["trust " + address])
        }
        // The private lists: a pasted list read for a look, trusted, cancelled, forgotten.
        function extensionsListPreview(address) {
            mock.asked = mock.asked.concat(["preview " + address])
        }
        function extensionsListTrust(address) {
            mock.asked = mock.asked.concat(["trust list " + address])
        }
        function extensionsListCancel() {
            mock.asked = mock.asked.concat(["cancel list"])
        }
        function extensionsListForget(address) {
            mock.asked = mock.asked.concat(["forget list " + address])
        }
        function extensionList(id, taskSet, choice) {
            mock.asked = mock.asked.concat(["list " + id + " " + taskSet + " " + choice])
        }
        function extensionAccount(id, moneySet, choice) {
            mock.asked = mock.asked.concat(["account " + id + " " + moneySet + " " + choice])
        }
        // Where the list is read (« Back to Sioul's list », « Another list… »): asked of the
        // settings' writer, which says later what it wrote, or why not (`settingWritten`).
        signal settingWritten(string key, string problem)
        function setSetting(key, value) {
            mock.asked = mock.asked.concat(["set " + key + " " + value])
            return ""
        }
    }

    function offer(changes) {
        const base = {
            id: "timetable", name: "A timetable", about: "Lessons.", version: "0.1.0",
            brings: "It brings a read-only agenda.", sites: "It talks to 2 sites: api.example.org, sso.example.org.",
            signIn: "It keeps a sign-in on this device.", needsSignIn: true, usable: true, unusable: "",
            installed: false, enabled: false, signedIn: false, running: false, line: "", problem: "", waiting: "", agendas: []
        }
        for (const key in changes)
            base[key] = changes[key]
        return base
    }

    function view(offers, more) {
        const extra = more || {}
        return JSON.stringify({ reading: false, where: extra.own === false ? "" : "From example.org.", problem: extra.problem || "", offers: offers,
            own: extra.own !== false, listRead: extra.listRead || "",
            list: extra.list || "", leftOut: extra.leftOut || "", trust: extra.trust || "", trustAddress: extra.trustAddress || "", private: extra.private || { trusted: [], asked: [], preview: null }, updates: extra.updates || 0, updateAll: "Update all (" + (extra.updates || 0) + ")", asks: extra.asks || [],
            calendars: extra.calendars || [{ choice: "new:cloud", label: "A new calendar on cloud.example.org" }, { choice: "new:local", label: "A new calendar on this device" }, { choice: "place:local/kids", label: "Kids · this computer" }],
            books: [{ choice: "new:cloud", label: "A new address book on cloud.example.org" }, { choice: "place:cloud/clients", label: "Clients · example.org" }, { choice: "new:local", label: "A new address book on this device" }],
            lists: [{ choice: "", label: "Not brought" }, { choice: "place:local/github", label: "GitHub · this computer" }, { choice: "new:cloud", label: "A new list on cloud.example.org" }, { choice: "new:local", label: "A new list on this device" }],
            cards: [{ choice: "", label: "Not taken in" }, { choice: "place:main", label: "My bank" }, { choice: "place:paypal", label: "PayPal" }, { choice: "new:", label: "A new bank account…" }] })
    }

    Component {
        id: tabComponent

        ExtensionsTab {
            width: 860
            sioul: mock
            theme: testTheme
        }
    }

    // The tab in a scrolled page, as Settings shows it.
    Component {
        id: scrolledComponent

        ScrollView {
            id: scrolled

            property alias tab: inner

            width: 860
            height: 300
            contentWidth: availableWidth

            ExtensionsTab {
                id: inner

                width: scrolled.availableWidth
                sioul: mock
                theme: testTheme
            }
        }
    }

    TestCase {
        name: "Extensions"
        when: windowShown

        function find(item, name) {
            if (item.objectName === name)
                return item
            const children = item.children || []
            for (let i = 0; i < children.length; ++i) {
                const found = find(children[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && item.contentItem !== item) {
                const found = find(item.contentItem, name)
                if (found)
                    return found
            }
            return null
        }

        function texts(item, out) {
            if (item.text !== undefined && item.visible !== false && typeof item.text === "string")
                out.push(item.text)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                texts(children[i], out)
            return out
        }

        function make(offers) {
            mock.extensions = view(offers)
            mock.extensionSignInForm = ""
            mock.asked = []
            const tab = createTemporaryObject(tabComponent, root)
            verify(tab !== null)
            waitForRendering(tab)
            return tab
        }

        function test_what_it_asks_is_said_before_it_is_enabled() {
            const tab = make([offer({})])
            compare(mock.pages > 0, true, "opening the page reads the list")
            const shown = texts(tab, []).join("\n")
            verify(shown.indexOf("It brings a read-only agenda.") >= 0, shown)
            verify(shown.indexOf("api.example.org, sso.example.org") >= 0, shown)
            verify(shown.indexOf("It keeps a sign-in on this device.") >= 0, shown)
            verify(find(tab, "extensionEnable:timetable").visible, "Enable, before anything")
            verify(!find(tab, "extensionSignIn:timetable").visible, "no sign-in before it is enabled")
            verify(!find(tab, "extensionRemove:timetable").visible, "nothing to remove")
            find(tab, "extensionEnable:timetable").clicked()
            compare(mock.asked, ["enable timetable"])
        }

        function test_an_enabled_one_signs_in_disables_and_takes_an_update() {
            const tab = make([offer({ installed: true, enabled: true, waiting: "Version 0.2.0 asks for more." })])
            verify(!find(tab, "extensionEnable:timetable").visible)
            const signIn = find(tab, "extensionSignIn:timetable")
            verify(signIn.visible && signIn.text === "extension-sign-in")
            signIn.clicked()
            find(tab, "extensionAccept:timetable").clicked()
            find(tab, "extensionDisable:timetable").clicked()
            compare(mock.asked, ["sign-in timetable ", "accept timetable", "disable timetable"])
            // Signed in: Sign in again; one that keeps no sign-in has no such button; one this Sioul cannot run, no Enable.
            mock.extensions = view([offer({ installed: true, enabled: true, signedIn: true }), offer({ id: "plain", needsSignIn: false, installed: true, enabled: true }), offer({ id: "newer", usable: false, unusable: "It needs a newer Sioul." })])
            waitForRendering(tab)
            compare(find(tab, "extensionSignIn:timetable").text, "extension-sign-in-again")
            verify(!find(tab, "extensionSignIn:plain").visible)
            verify(!find(tab, "extensionEnable:newer").visible)
            verify(texts(tab, []).indexOf("It needs a newer Sioul.") >= 0)
        }

        function test_remove_leaves_the_lessons_unless_told() {
            const tab = make([offer({ installed: true, enabled: true, agendas: [{ id: "p-1", name: "Timetable: Alex", line: "In Kids.", warn: false, place: "local/kids" }] })])
            find(tab, "extensionRemove:timetable").clicked()
            const dialog = tab.removeDialog
            tryCompare(dialog, "opened", true)
            verify(find(dialog, "extensionKeepAgendas").checked, "left in your calendars by default")
            dialog.accept()
            compare(mock.asked, ["remove timetable true"])
            find(tab, "extensionRemove:timetable").clicked()
            tryCompare(dialog, "opened", true)
            find(dialog, "extensionKeepAgendas").checked = false
            dialog.accept()
            compare(mock.asked, ["remove timetable true", "remove timetable false"])
        }

        // A calendar's make asked, then another agenda's « new calendar » chosen before its answer:
        // the first form is kept, hidden, until its answer, which still chooses the calendar made
        // for its own agenda; the other agenda's form stays open (review 81 R81-N3).
        function test_a_calendar_made_while_another_form_opened_is_still_chosen() {
            mock.holdActs = true
            mock.actTokens = []
            mock.asked = []
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, agendas: [
                { id: "p-1", name: "Timetable: Alex", line: "Choose the calendar.", warn: true, place: "" },
                { id: "p-2", name: "Timetable: Sam", line: "Choose the calendar.", warn: true, place: "" }
            ] })])
            find(tab, "extensionCalendar:p-1").activated(1)
            const form = find(tab, "extensionNewCalendar:p-1")
            find(form, "agendaNewName").text = "Alex"
            form.make()
            compare(mock.actTokens.length, 1)
            verify(!find(form, "agendaNewMake").enabled && !find(form, "agendaNewKeep").enabled, "Make and Cancel wait")
            find(tab, "extensionCalendar:p-2").activated(1)
            verify(find(tab, "extensionNewCalendar:p-2") !== null, "the other agenda's form")
            verify(find(tab, "extensionNewCalendar:p-1") !== null && !form.visible, "the first kept, hidden, while its answer is awaited")
            mock.thingWritten(mock.actTokens[0], JSON.stringify({ kind: "agenda", act: "new", place: "cloud/alex", problem: "" }))
            compare(mock.asked.filter(a => a.startsWith("calendar")), ["calendar timetable p-1 place:cloud/alex"], "chosen for its own agenda")
            verify(find(tab, "extensionNewCalendar:p-2") !== null && find(tab, "extensionNewCalendar:p-2").visible, "the other form stays open")
            tryVerify(() => find(tab, "extensionNewCalendar:p-1") === null, 2000, "put away once answered")
            mock.holdActs = false
        }

        // The same, the first make refused once the other agenda's form opened (review 83 R83-5): its
        // form is hidden, so its problem is said in the status line, and nothing is chosen.
        function test_a_calendar_refused_while_another_form_opened_is_said_in_the_status_line() {
            mock.holdActs = true
            mock.actTokens = []
            mock.asked = []
            mock.status = ""
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, agendas: [
                { id: "p-1", name: "Timetable: Alex", line: "Choose the calendar.", warn: true, place: "" },
                { id: "p-2", name: "Timetable: Sam", line: "Choose the calendar.", warn: true, place: "" }
            ] })])
            find(tab, "extensionCalendar:p-1").activated(1)
            const form = find(tab, "extensionNewCalendar:p-1")
            find(form, "agendaNewName").text = "Alex"
            form.make()
            compare(mock.actTokens.length, 1)
            find(tab, "extensionCalendar:p-2").activated(1)
            verify(!form.visible, "the first kept, hidden")
            mock.thingWritten(mock.actTokens[0], JSON.stringify({ kind: "agenda", act: "new", place: "", problem: "agenda-new-failed" }))
            compare(mock.status, "agenda-new-failed", "said where it is seen")
            compare(mock.asked.filter(a => a.startsWith("calendar")), [], "nothing chosen")
            verify(find(tab, "extensionNewCalendar:p-2") !== null && find(tab, "extensionNewCalendar:p-2").visible, "the other form stays open")
            mock.holdActs = false
        }

        function test_each_agenda_says_where_its_lessons_go_and_a_calendar_is_chosen() {
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, agendas: [
                { id: "p-1", name: "Timetable: <b>Alex</b>", line: "Choose the calendar.", warn: true, place: "" },
                { id: "p-2", name: "Timetable: Sam", line: "In Kids: 140 lessons.", warn: false, place: "local/kids" },
                { id: "p-3", name: "Lessons", line: "In Lessons: 12 lessons.", warn: false, place: "local/lessons", theirs: true, whose: "Lessons is Kim's agenda. Its events are theirs." }
            ] })])
            const shown = texts(tab, []).join("\n")
            verify(shown.indexOf("Timetable: <b>Alex</b>") >= 0, "a name the extension gave, as plain text: " + shown)
            verify(shown.indexOf("In Kids: 140 lessons.") >= 0 && shown.indexOf("Choose the calendar.") >= 0, shown)
            const none = find(tab, "extensionCalendar:p-1")
            const kids = find(tab, "extensionCalendar:p-2")
            compare(none.currentIndex, 0, "Choose…, while none is chosen")
            compare(kids.currentIndex, 3, "the calendar chosen")
            kids.activated(3)
            kids.activated(0)
            compare(mock.asked, [], "the one already chosen, and Choose…, ask nothing")
            // A new calendar: Agenda ⚙'s form, its account proposed, its name typed (never one
            // Sioul gives, 3 December 2026), whose it is asked there; once made, chosen.
            none.activated(1)
            const form = find(tab, "extensionNewCalendar:p-1")
            verify(form !== null && form.visible, "the form that makes a calendar")
            compare(find(form, "agendaNewName").text, "", "no name proposed")
            find(form, "agendaNewName").text = "Timetable: <b>Alex</b>"
            const whose = find(form, "agendaWhose")
            whose.activated(1)
            compare(form.owner, "sioul:person/p-sam")
            verify(find(form, "agendaWhoseTheirs").visible, "what another person's agenda does, said where it is chosen")
            form.make()
            tryVerify(() => mock.asked.length === 2, 2000, "answered by the forms' thread")
            compare(mock.asked, ["new cloud Timetable: <b>Alex</b> sioul:person/p-sam true false", "calendar timetable p-1 place:cloud/new"])
            tryVerify(() => find(tab, "extensionNewCalendar:p-1") === null, 2000, "closed once made")
            mock.asked = []
            // Whether its lessons count as busy time is its calendar's own switch, in Your agendas
            // (26 November 2026): none here, for any agenda.
            verify(find(tab, "extensionBusy:p-1") === null && find(tab, "extensionBusy:p-2") === null)
            // Another person's agenda: whose said in words.
            compare(find(tab, "extensionAgendaWhose:p-3").text, "Lessons is Kim's agenda. Its events are theirs.")
            verify(find(tab, "extensionAgendaWhose:p-3").visible)
        }

        // Every calendar of yours that holds events is offered, each line saying whose it is; one
        // the extension cannot write (its server's word) is listed with its reason and chooses
        // nothing; one you keep for busy times only stays chosen, the line under the box saying
        // the extension writes there all the same (26 November 2026).
        function test_every_calendar_is_offered_with_whose_it_is_and_one_it_cannot_write_says_why() {
            mock.extensions = view([offer({ installed: true, enabled: true, signedIn: true, agendas: [
                { id: "salon", name: "Salon", line: "In Planity: 40 lessons.", warn: false, place: "cloud/planity",
                  kept: "A timetable writes its events into Planity, although that agenda is set to “See only when it is busy” for you." }
            ] })], { calendars: [
                { choice: "new:cloud", label: "A new calendar on cloud.example.org", whose: "", closed: false, why: "" },
                { choice: "place:cloud/planity", label: "Planity · cloud.example.org", whose: "Kim", closed: false, why: "" },
                { choice: "place:cloud/home", label: "Home · cloud.example.org", whose: "Yours", closed: false, why: "" },
                { choice: "new:local", label: "A new calendar on this device", whose: "", closed: false, why: "" },
                { choice: "place:cloud/club", label: "Club <b>news</b>", whose: "Made by a program", closed: true, why: "Its server lets you only read it." }
            ] })
            mock.extensionSignInForm = ""
            mock.asked = []
            const tab = createTemporaryObject(tabComponent, root)
            verify(tab !== null)
            waitForRendering(tab)
            const box = find(tab, "extensionCalendar:salon")
            compare(box.count, 6, "Choose…, then every choice offered")
            compare(box.currentIndex, 2, "the calendar chosen, though kept for busy times only")
            const kept = find(tab, "extensionCalendarKept:salon")
            verify(kept.visible && kept.text.indexOf("See only when it is busy") >= 0, kept.text)
            // Each line says whose it is; the one it cannot write, why, and it cannot be chosen.
            box.popup.open()
            tryCompare(box.popup, "opened", true)
            const line = index => find(box.popup.contentItem, "extensionCalendarLine:salon:" + index)
            tryVerify(() => line(5) !== null)
            compare(find(line(2), "extensionCalendarWhose:2").text, "Kim")
            compare(find(line(3), "extensionCalendarWhose:3").text, "Yours")
            verify(line(2).enabled && line(3).enabled, "the person's calendars may be chosen")
            verify(!line(5).enabled, "one its server keeps read only cannot be")
            compare(find(line(5), "extensionCalendarWhy:5").text, "Its server lets you only read it.")
            verify(texts(line(5), []).map(t => t.replace(/\u2060/g, "")).indexOf("Club <b>news</b>") >= 0, "its name as plain text")
            box.popup.close()
            box.activated(5)
            compare(mock.asked, [], "a calendar it cannot write chooses nothing")
            compare(box.currentIndex, 2, "the box shows the one chosen again")
            box.activated(3)
            compare(mock.asked, ["calendar timetable salon place:cloud/home"])
        }

        function test_each_set_says_where_its_contacts_go_and_a_book_is_chosen() {
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, brings: "It brings contacts.", sets: [
                { id: "clients", name: "Clients: <b>the salon</b>", line: "Choose the address book.", warn: true, place: "" },
                { id: "staff", name: "Staff", line: "In Clients: 128 contacts.", warn: false, place: "cloud/clients" }
            ] })])
            const shown = texts(tab, []).join("\n")
            verify(shown.indexOf("Clients: <b>the salon</b>") >= 0, "a name the extension gave, as plain text: " + shown)
            verify(shown.indexOf("In Clients: 128 contacts.") >= 0 && shown.indexOf("Choose the address book.") >= 0, shown)
            const none = find(tab, "extensionBook:clients")
            const chosen = find(tab, "extensionBook:staff")
            compare(none.currentIndex, 0, "Choose…, while none is chosen")
            compare(chosen.currentIndex, 2, "the address book chosen")
            compare(none.model.length, 4, "Choose…, a new one on the account, the person's own, a new one here")
            // A new one: its name typed under the box, never one Sioul gives (3 December 2026).
            none.activated(1)
            compare(mock.asked, [], "nothing made before a name")
            const name = find(tab, "extensionBookName:clients")
            const makeIt = find(tab, "extensionBookMake:clients")
            verify(name.visible && !makeIt.enabled, "a name asked first")
            name.text = "Salon clients"
            mouseClick(makeIt)
            chosen.activated(2)
            chosen.activated(0)
            none.activated(3)
            find(tab, "extensionBookName:clients").text = "Clients here"
            mouseClick(find(tab, "extensionBookMake:clients"))
            compare(mock.asked, ["book timetable clients new:cloud/Salon clients", "book timetable clients new:local/Clients here"], "the one already chosen, and Choose…, ask nothing")
        }

        // A set whose people are your clients says it, with the way out of it and back on the same
        // line, by the keyboard too; a set the extension says nothing of has no such line.
        function test_a_set_of_clients_is_taken_back_and_again() {
            const offers = said => [offer({ id: "salon", name: "Salon", installed: true, enabled: true, signedIn: true, sets: [{ id: "clients", name: "Clients", line: "In Clients.", warn: false, place: "", clients: said }, { id: "staff", name: "Staff", line: "In Staff.", warn: false, place: "", clients: null }] })]
            const tab = make(offers({ line: "These people are your clients", button: "They are not my clients", mine: false }))
            const button = () => find(tab, "extensionClients:clients")
            verify(button().visible && !find(tab, "extensionClients:staff").visible)
            compare(button().Accessible.name, "They are not my clients: Clients")
            button().forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(mock.asked, ["clients salon clients false"])
            mock.extensions = JSON.stringify(Object.assign(JSON.parse(mock.extensions), { offers: offers({ line: "These people are not your clients. 2 stay.", button: "They are my clients", mine: true }) }))
            tryCompare(button(), "text", "They are my clients")
            compare(find(tab, "extensionClientsLine:clients").text, "These people are not your clients. 2 stay.")
            mouseClick(button())
            compare(mock.asked[1], "clients salon clients true")
        }

        // Reported on 3 December 2026: a choice in a combo box sent the whole page back
        // to its top. The list read again after a choice (Sioul's answer) keeps every
        // section and every combo box as they were, and the page where it was scrolled.
        function test_a_choice_keeps_the_page_where_it_was() {
            const offers = place => [
                offer({ id: "first", name: "First", installed: true, enabled: true, signedIn: true, agendas: [{ id: "kids", name: "Kids", line: "In Kids.", warn: false, place: "local/kids" }] }),
                offer({ id: "second", name: "Second", installed: true, enabled: true, signedIn: true, sets: [{ id: "people", name: "People", line: "Choose the address book.", warn: true, place: "" }] }),
                offer({ id: "third", name: "Third", installed: true, enabled: true, signedIn: true, taskSets: [{ id: "assigned", name: "Assigned", line: "Not brought.", warn: false, place: place }] })
            ]
            mock.extensions = view(offers(""))
            mock.asked = []
            const page = createTemporaryObject(scrolledComponent, root)
            verify(page !== null)
            waitForRendering(page)
            const flick = page.contentItem
            verify(flick.contentHeight > page.height + 200, "a page taller than its view: " + flick.contentHeight)
            const list = find(page.tab, "extensionList:assigned")
            const section = find(page.tab, "extension:third")
            flick.contentY = flick.contentHeight - page.height
            const kept = flick.contentY
            verify(kept > 200)
            // Chosen as a person does: the combo box's list opened, an item clicked in it.
            list.forceActiveFocus()
            list.popup.open()
            tryCompare(list.popup, "opened", true)
            list.activated(1)
            list.popup.close()
            compare(mock.asked, ["list third assigned place:local/github"])
            // Sioul's answer: the same list read again, the choice in it.
            mock.extensions = view(offers("local/github"))
            waitForRendering(page)
            wait(100)
            verify(find(page.tab, "extension:third") === section, "the section stays the same, never made again")
            verify(find(page.tab, "extensionList:assigned") === list, "its combo box too")
            compare(list.currentIndex, 1, "the choice shown")
            compare(flick.contentY, kept, "the page stays where it was scrolled")
        }

        function test_each_set_of_tasks_says_where_its_tasks_go_or_that_it_is_not_brought() {
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, brings: "It brings tasks.", taskSets: [
                { id: "assigned", name: "Assigned to <b>you</b>", line: "Into GitHub: 23 tasks.", warn: false, place: "local/github" },
                { id: "mentioned", name: "Mentioning you", line: "Not brought.", warn: false, place: "" }
            ] })])
            const shown = texts(tab, []).join("\n")
            verify(shown.indexOf("Assigned to <b>you</b>") >= 0, "a name the extension gave, as plain text: " + shown)
            verify(shown.indexOf("Into GitHub: 23 tasks.") >= 0 && shown.indexOf("Not brought.") >= 0, shown)
            const brought = find(tab, "extensionList:assigned")
            const not = find(tab, "extensionList:mentioned")
            compare(brought.currentIndex, 1, "the list chosen")
            compare(not.currentIndex, 0, "Not brought")
            compare(not.model.length, 4)
            brought.activated(1)
            not.activated(0)
            not.activated(1)
            brought.activated(0)
            compare(mock.asked, ["list timetable mentioned place:local/github", "list timetable assigned "], "the one already chosen asks nothing; Not brought goes back as \"\"")
        }

        // Each account an extension brings says where its lines go, its name as plain text; a card
        // chosen goes back to Sioul, "Not taken in" as "", the one already chosen asks nothing; a new
        // card asks its name first, and nothing goes back without one.
        function test_each_account_says_which_bank_account_its_lines_go_into() {
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, brings: "It brings the lines of accounts.", moneySets: [
                { id: "current", name: "Current <i>account</i>", line: "Into My bank: 12 new lines, read today. Readable until 26 June.", warn: false, place: "main" },
                { id: "savings", name: "Savings", line: "Not taken in: choose the bank account its lines go into.", warn: false, place: "" }
            ] })])
            const shown = texts(tab, []).join("\n")
            verify(shown.indexOf("Current <i>account</i>") >= 0, "a name the extension gave, as plain text: " + shown)
            verify(shown.indexOf("Readable until 26 June.") >= 0, shown)
            const current = find(tab, "extensionAccount:current")
            const savings = find(tab, "extensionAccount:savings")
            compare(current.currentIndex, 1, "the card chosen")
            compare(savings.currentIndex, 0, "Not taken in")
            compare(savings.model.length, 4)
            current.activated(1)
            savings.activated(2)
            current.activated(0)
            compare(mock.asked, ["account timetable savings place:paypal", "account timetable current "])
            savings.activated(3)
            waitForRendering(tab)
            const name = find(tab, "extensionAccountName:savings")
            const makeButton = find(tab, "extensionAccountMake:savings")
            verify(name.visible && !makeButton.enabled, "a new card asks its name first")
            compare(mock.asked.length, 2, "nothing went back yet")
            name.text = "  Livret  "
            verify(makeButton.enabled)
            makeButton.clicked()
            compare(mock.asked[2], "account timetable savings new:Livret")
            verify(!find(tab, "extensionAccountName:savings").visible, "the name's row closes")
            const warned = find(tab, "extensionMoneyLine:current")
            verify(warned.color !== testTheme.warm)
        }

        // An extension's invoices: where they are kept and how many, in a line of its own, a warning in warm words.
        function test_its_invoices_say_where_they_are_kept() {
            const tab = make([offer({ installed: true, enabled: true, signedIn: true, brings: "It brings invoices issued at the service.", invoicesLine: "Invoices: 42 invoices kept in Budgets ▸ Invoices, read today.", invoicesWarn: false })])
            const line = find(tab, "extensionInvoicesLine:timetable")
            verify(line.visible)
            compare(line.text, "Invoices: 42 invoices kept in Budgets ▸ Invoices, read today.")
            verify(line.color !== testTheme.warm)
            mock.extensions = view([offer({ installed: true, enabled: true })])
            waitForRendering(tab)
            verify(!find(tab, "extensionInvoicesLine:timetable").visible, "one that brings none says nothing of them")
        }

        function test_remove_says_its_contacts_stay() {
            const tab = make([offer({ installed: true, enabled: true, sets: [{ id: "clients", name: "Clients", line: "", warn: false, place: "cloud/clients" }] })])
            find(tab, "extensionRemove:timetable").clicked()
            const dialog = tab.removeDialog
            tryCompare(dialog, "opened", true)
            verify(find(dialog, "extensionContactsStay").visible, "its contacts stay, said")
            dialog.reject()
            tryCompare(dialog, "opened", false)
            // One that brought no contacts says nothing of them.
            mock.extensions = view([offer({ installed: true, enabled: true })])
            waitForRendering(tab)
            find(tab, "extensionRemove:timetable").clicked()
            tryCompare(dialog, "opened", true)
            verify(!find(dialog, "extensionContactsStay").visible)
            dialog.accept()
            compare(mock.asked, ["remove timetable true"])
        }

        function test_remove_asks_of_lessons_only_for_one_that_brings_agendas() {
            const tab = make([offer({ installed: true, enabled: true, bringsAgenda: false, sets: [{ id: "clients", name: "Clients", line: "", warn: false, place: "cloud/clients" }] })])
            find(tab, "extensionRemove:timetable").clicked()
            const dialog = tab.removeDialog
            tryCompare(dialog, "opened", true)
            verify(!find(dialog, "extensionKeepAgendas").visible, "no lessons to ask about")
            verify(find(dialog, "extensionContactsStay").visible)
            verify(texts(dialog.contentItem, []).indexOf("extension-remove-says-alone") >= 0, "its own sentence, without lessons")
            dialog.accept()
            compare(mock.asked, ["remove timetable true"], "nothing taken out")
            // One that brings agendas asks, as before.
            mock.extensions = view([offer({ installed: true, enabled: true, bringsAgenda: true })])
            waitForRendering(tab)
            find(tab, "extensionRemove:timetable").clicked()
            tryCompare(dialog, "opened", true)
            verify(find(dialog, "extensionKeepAgendas").visible)
            verify(texts(dialog.contentItem, []).indexOf("extension-remove-says") >= 0)
            dialog.reject()
        }

        function test_a_choice_before_the_sign_in_goes_back_to_the_extension() {
            const tab = make([offer({ installed: true, enabled: true })])
            mock.extensionChoices("timetable", JSON.stringify([{ id: "north", name: "North Platform" }, { id: "south", name: "South Platform" }]))
            const dialog = tab.chooseDialog
            tryCompare(dialog, "opened", true)
            compare(dialog.shown.length, 2)
            const filter = find(dialog, "extensionChooseFilter")
            filter.text = "south"
            compare(dialog.shown.length, 1)
            compare(dialog.shown[0].id, "south")
            dialog.close()
            tryCompare(dialog, "opened", false)
            // Chosen: the extension's sign-in again, with the choice.
            mock.extensionChoices("timetable", JSON.stringify([{ id: "north", name: "North Platform" }]))
            tryCompare(dialog, "opened", true)
            const choice = find(dialog, "extensionChoice:north")
            verify(choice !== null)
            choice.clicked()
            compare(mock.asked, ["sign-in timetable north"])
            tryCompare(dialog, "opened", false)
        }

        function test_a_credentials_form_shows_sioul_s_labels_masks_the_password_and_hands_the_values_back() {
            const tab = make([offer({ installed: true, enabled: true })])
            // The backend asks for a form: the extension's name, Sioul's own labels per kind.
            mock.extensionSignInForm = JSON.stringify({ id: "planity", name: "Planity", french: false, fields: [
                { kind: "email", label: "Email", masked: false },
                { kind: "password", label: "Password", masked: true }] })
            const dialog = tab.signInFormDialog
            tryCompare(dialog, "opened", true)
            verify(dialog.title.indexOf("Planity") >= 0, "the extension's name in the title: " + dialog.title)
            const shown = texts(dialog.contentItem, []).join("\n")
            verify(shown.indexOf("Email") >= 0 && shown.indexOf("Password") >= 0, "Sioul's labels: " + shown)
            // The password is masked; the email is not.
            const email = find(dialog.contentItem, "extensionCred:email").item
            const password = find(dialog.contentItem, "extensionCred:password").item
            compare(password.echoMode, TextInput.Password, "the password masked")
            compare(email.echoMode, TextInput.Normal, "the email plain")
            email.text = "alex@example.org"
            password.text = "hunter2"
            // Sign in hands the values back once, keyed by kind.
            find(dialog.footer, "extensionSignInDo").clicked()
            compare(mock.asked, ['creds planity {"email":"alex@example.org","password":"hunter2"}'])
            tryCompare(dialog, "opened", false)
        }

        function test_a_web_address_field_is_labelled_by_sioul_shown_plain_and_handed_back() {
            const tab = make([offer({ installed: true, enabled: true })])
            mock.extensionSignInForm = JSON.stringify({ id: "feed", name: "Example Bookings", french: false, fields: [
                { kind: "email", label: "Email", masked: false },
                { kind: "password", label: "Password", masked: true },
                { kind: "web-address", label: "Web address", masked: false }] })
            const dialog = tab.signInFormDialog
            tryCompare(dialog, "opened", true)
            const shown = texts(dialog.contentItem, []).join("\n")
            verify(shown.indexOf("Web address") >= 0, "Sioul's label for a link: " + shown)
            // A link is shown as it is pasted, with a keyboard for addresses.
            const link = find(dialog.contentItem, "extensionCred:web-address").item
            compare(link.echoMode, TextInput.Normal, "the link plain")
            verify((link.inputMethodHints & Qt.ImhUrlCharactersOnly) !== 0, "a keyboard for addresses")
            find(dialog.contentItem, "extensionCred:email").item.text = "alex@example.org"
            find(dialog.contentItem, "extensionCred:password").item.text = "hunter2"
            link.text = "https://calendar.example.org/feed?key=k"
            find(dialog.footer, "extensionSignInDo").clicked()
            compare(mock.asked, ['creds feed {"email":"alex@example.org","password":"hunter2","web-address":"https://calendar.example.org/feed?key=k"}'])
            tryCompare(dialog, "opened", false)
        }

        // A field the signed manifest words (Planity's "iCal private link") shows its label and,
        // under it, where the service shows it; on a phone's width the label stays one line and
        // the help wraps, nothing cut (26 November 2026).
        function test_a_field_the_manifest_words_shows_its_label_and_help_on_a_phone() {
            const tab = make([offer({ installed: true, enabled: true })])
            const help = "In Planity Pro: the Admin tab, then « Paramètres Agenda » in the list on the left, « Gestion des agendas », then the link « Synchroniser avec partenaires » at the top."
            mock.extensionSignInForm = JSON.stringify({ id: "planity", name: "Planity appointments (unofficial)", french: false, fields: [
                { kind: "email", label: "Email", help: "", masked: false },
                { kind: "password", label: "Password", help: "", masked: true },
                { kind: "web-address", label: "iCal private link", help: help, masked: false }] })
            const dialog = tab.signInFormDialog
            tryCompare(dialog, "opened", true)
            // A phone's width: 360 points for the whole form.
            dialog.width = 360
            const label = find(dialog.contentItem, "extensionCredLabel:web-address")
            tryVerify(() => label.width > 0 && label.width <= 360, 2000, "the label within the form: " + label.width)
            compare(label.text, "iCal private link")
            compare(label.lineCount, 1, "one line at a phone's width")
            verify(label.implicitWidth <= label.width, "nothing of it past the form's edge: " + label.implicitWidth + " in " + label.width)
            const said = find(dialog.contentItem, "extensionCredHelp:web-address")
            verify(said.visible)
            compare(said.text, help)
            verify(!said.truncated && said.lineCount >= 2, "the help wraps, nothing cut")
            verify(!find(dialog.contentItem, "extensionCredHelp:email").visible, "no help where none is given")
            find(dialog.footer, "extensionSignInCancel").clicked()
            tryCompare(dialog, "opened", false)
        }

        function test_a_problem_s_detail_shows_under_it_and_details_show_the_log() {
            const tab = make([offer({ installed: true, enabled: true, problem: "Bookings needs you to sign in again.", detail: "In its own words: the password sign-in answered HTTP 400 with INVALID_LOGIN_CREDENTIALS" }), offer({ id: "plain", installed: true, enabled: true })])
            const detail = find(tab, "extensionDetail:timetable")
            verify(detail.visible && detail.text.indexOf("INVALID_LOGIN_CREDENTIALS") >= 0, detail.text)
            verify(!find(tab, "extensionDetail:plain").visible, "no problem: no detail")
            verify(find(tab, "extensionDetails:timetable").visible, "Details… on an installed extension")
            // Details…: its log, the newest first, selectable, read only, copied whole.
            mock.logLines = ["2026-11-26 10:04:00 sign-in: refused", "2026-11-26 10:02:00 sioul: the sign-in form shown (email, password, web-address)"]
            find(tab, "extensionDetails:timetable").clicked()
            const card = tab.logDialog
            tryCompare(card, "opened", true)
            compare(mock.asked[mock.asked.length - 1], "log timetable")
            compare(card.title, "The log of timetable")
            const lines = find(card.contentItem, "extensionLogLines")
            verify(lines.visible && lines.readOnly && lines.selectByMouse)
            compare(lines.text, mock.logLines.join("\n"))
            verify(!find(card.contentItem, "extensionLogEmpty").visible)
            find(card.footer, "extensionLogCopy").clicked()
            compare(mock.copied, mock.logLines.join("\n"))
            compare(find(card.footer, "extensionLogCopy").text, "ui-copied")
            find(card.footer, "extensionLogClose").clicked()
            tryCompare(card, "opened", false)
            // An empty log says so, and nothing to copy.
            mock.logLines = []
            find(tab, "extensionDetails:plain").clicked()
            tryCompare(card, "opened", true)
            verify(find(card.contentItem, "extensionLogEmpty").visible)
            verify(!find(card.footer, "extensionLogCopy").enabled)
            card.close()
            tryCompare(card, "opened", false)
        }

        // A private list: pasted and read for a look first, nothing trusted before the press; the
        // sentence of what it offers and what trusting it means shown; then trusted, or cancelled.
        // One trusted says how it went and is forgotten after one question in place.
        function test_a_private_list_is_read_for_a_look_then_trusted_or_forgotten() {
            const shop = "https://shop.example.org/sioul/0123456789abcdef0123456789abcdef/manifest.toml"
            mock.extensions = view([])
            mock.asked = []
            const tab = createTemporaryObject(tabComponent, root)
            waitForRendering(tab)
            const add = find(tab, "extensionsPrivateAdd")
            verify(add.visible && !find(tab, "extensionsPrivatePaste").visible, "one button until asked")
            add.clicked()
            verify(find(tab, "extensionsPrivatePaste").visible && !add.visible)
            const field = find(tab, "extensionsPrivateAddress")
            const read = find(tab, "extensionsPrivateRead")
            verify(!read.enabled, "nothing to read before an address")
            field.text = "  " + shop + " "
            verify(read.enabled)
            read.clicked()
            compare(mock.asked[mock.asked.length - 1], "preview " + shop, "trimmed")
            verify(!find(tab, "extensionsPrivateTrust").visible, "nothing to trust while it is read")
            // Read: where it comes from, what it offers, what trusting it means; then Trust.
            mock.extensions = view([], { private: { trusted: [], asked: [], preview: { address: shop, line: "This list comes from shop.example.org. It offers one extension: Gift cards. Trust it only if you know who publishes it.", reading: false, trustable: true, warn: false } } })
            waitForRendering(tab)
            compare(find(tab, "extensionsPrivatePreview").text, "This list comes from shop.example.org. It offers one extension: Gift cards. Trust it only if you know who publishes it.")
            const trust = find(tab, "extensionsPrivateTrust")
            verify(trust.visible && !read.visible)
            compare(mock.asked.filter(a => a.indexOf("trust") === 0).length, 0, "nothing trusted before the press")
            trust.clicked()
            compare(mock.asked[mock.asked.length - 1], "trust list " + shop)
            // A list that did not read: said, nothing to trust, the address kept to correct.
            mock.extensions = view([], { private: { trusted: [], asked: [], preview: { address: shop, line: "This list could not be read. Check its address.", reading: false, trustable: false, warn: true } } })
            waitForRendering(tab)
            verify(!find(tab, "extensionsPrivateTrust").visible && find(tab, "extensionsPrivateRead").visible)
            find(tab, "extensionsPrivateCancel").clicked()
            compare(mock.asked[mock.asked.length - 1], "cancel list")
            // Trusted: its line, then Forget asked once in place.
            mock.extensions = view([offer({ id: "gifts", installed: true, enabled: true, from: shop, versionLine: "Version 0.1.0 runs here. It comes from the private list of shop.example.org." })],
                                   { private: { trusted: [{ address: shop, host: "shop.example.org", line: "shop.example.org: read today at 10:15, one extension.", warn: false }], asked: [], preview: null } })
            waitForRendering(tab)
            compare(find(tab, "extensionVersion:gifts").text, "Version 0.1.0 runs here. It comes from the private list of shop.example.org.", "where it comes from, in its version line")
            const forget = find(tab, "extensionsPrivateForget:" + shop)
            const yes = find(tab, "extensionsPrivateForgetYes:" + shop)
            verify(forget.visible && !yes.visible)
            forget.clicked()
            verify(yes.visible && !forget.visible)
            compare(mock.asked.filter(a => a.indexOf("forget") === 0).length, 0, "nothing forgotten before the yes")
            yes.clicked()
            compare(mock.asked[mock.asked.length - 1], "forget list " + shop)
            // One set on this device (its settings) and not trusted: asked once.
            mock.extensions = view([], { private: { trusted: [], asked: [{ address: "https://studio.example.org/list.toml", line: "This device is set to read a private list of extensions from https://studio.example.org/list.toml." }], preview: null } })
            waitForRendering(tab)
            // Read for a look first, never trusted with one press (R-RL-10): the same sentence, then Trust.
            const asked = mock.asked.length
            find(tab, "extensionsPrivateReadSet:https://studio.example.org/list.toml").clicked()
            compare(mock.asked[mock.asked.length - 1], "preview https://studio.example.org/list.toml")
            compare(mock.asked.slice(asked).filter(a => a.indexOf("trust") === 0).length, 0, "nothing trusted by the press")
            mock.extensions = view([], { private: { trusted: [], asked: [{ address: "https://studio.example.org/list.toml", line: "This device is set to read a private list of extensions from https://studio.example.org/list.toml." }],
                                                    preview: { address: "https://studio.example.org/list.toml", line: "This list comes from studio.example.org. It offers one extension: Timetable. Trust it only if you know who publishes it.", reading: false, trustable: true, warn: false } } })
            waitForRendering(tab)
            verify(!find(tab, "extensionsPrivateReadSet:https://studio.example.org/list.toml").visible, "the asked row gives way to the look")
            compare(find(tab, "extensionsPrivatePreview").text, "This list comes from studio.example.org. It offers one extension: Timetable. Trust it only if you know who publishes it.")
            find(tab, "extensionsPrivateTrust").clicked()
            compare(mock.asked[mock.asked.length - 1], "trust list https://studio.example.org/list.toml")
        }

        // Another address than the repository's, set on this device: asked once, the very address shown trusted.
        function test_another_address_is_asked_once() {
            mock.extensions = view([], { trust: "This device is set to read the list from https://lists.example.org/manifest.toml.", trustAddress: "https://lists.example.org/manifest.toml" })
            mock.asked = []
            const tab = createTemporaryObject(tabComponent, root)
            waitForRendering(tab)
            compare(find(tab, "extensionsTrust").text, "This device is set to read the list from https://lists.example.org/manifest.toml.")
            const trust = find(tab, "extensionsTrustSource")
            verify(trust.visible && trust.enabled)
            compare(mock.asked.length, 0, "nothing trusted before the press")
            trust.clicked()
            compare(mock.asked[mock.asked.length - 1], "trust https://lists.example.org/manifest.toml")
        }

        // A report of 29 December 2026: a trial's list whose file is gone. Which list is read
        // and why it could not be, said at the page's head; « Back to Sioul's list » asks the
        // settings' writer to take the address out; Sioul's list read, nothing to go back from.
        function test_a_missing_file_is_said_and_back_brings_sioul_s_list() {
            const missing = "The list of extensions could not be read: there is no file manifest.toml in /srv/trial."
            mock.extensions = view([], { own: false, listRead: "List read: manifest.toml, in /srv/trial", problem: missing })
            mock.asked = []
            const tab = createTemporaryObject(tabComponent, root)
            waitForRendering(tab)
            compare(find(tab, "extensionsProblem").text, missing)
            compare(find(tab, "extensionsListRead").text, "List read: manifest.toml, in /srv/trial")
            verify(!find(tab, "extensionsTrustSource").visible, "trusted already: nothing to ask")
            const back = find(tab, "extensionsBack")
            verify(back.visible)
            back.clicked()
            compare(mock.asked[mock.asked.length - 1], "set extensions.manifest \"\"")
            mock.extensions = view([], {})
            waitForRendering(tab)
            verify(!find(tab, "extensionsBack").visible && !find(tab, "extensionsListRead").visible, "Sioul's own list")
            verify(!find(tab, "extensionsProblem").visible)
        }

        // « Another list… »: an address typed, written by the settings' writer, never trusted nor
        // read by the press; refused, said under its field, which stays; written, the question
        // at the page's head first, then Trust.
        function test_another_list_is_set_then_asked_before_it_is_read() {
            const tab = make([])
            verify(!find(tab, "extensionsBack").visible, "Sioul's own list: nothing to go back from")
            verify(!find(tab, "extensionsAnotherForm").visible)
            find(tab, "extensionsAnother").clicked()
            verify(find(tab, "extensionsAnotherForm").visible && !find(tab, "extensionsAnother").visible)
            const field = find(tab, "extensionsAnotherAddress")
            const use = find(tab, "extensionsAnotherUse")
            verify(!use.enabled, "nothing typed")
            const trial = "https://lists.example.org/trial/manifest.toml"
            field.text = "  " + trial + " "
            verify(use.enabled)
            use.clicked()
            compare(mock.asked[mock.asked.length - 1], "set extensions.manifest \"" + trial + "\"")
            compare(mock.asked.filter(a => a.indexOf("trust") === 0 || a === "read list").length, 0, "nothing trusted, nothing read by the press")
            mock.settingWritten("extensions.manifest", "A list of extensions is read from an https address.")
            compare(find(tab, "extensionsAnotherRefused").text, "A list of extensions is read from an https address.")
            verify(find(tab, "extensionsAnotherForm").visible, "refused: the field stays, to correct")
            mock.settingWritten("extensions.manifest", "")
            verify(!find(tab, "extensionsAnotherForm").visible && find(tab, "extensionsAnother").visible, "written: the form closes")
            compare(field.text, "")
            mock.extensions = view([], { own: false, trust: "This device is set to read the list from " + trial + ".", trustAddress: trial })
            waitForRendering(tab)
            verify(!find(tab, "extensionsListRead").visible, "nothing read yet: the question names it")
            verify(find(tab, "extensionsTrustSource").visible && find(tab, "extensionsBack").visible)
            find(tab, "extensionsTrustSource").clicked()
            compare(mock.asked[mock.asked.length - 1], "trust " + trial)
        }

        // Each card says one short sentence: the manifest's summary, else its description's first
        // sentence (`extensions::summary_of`); the whole description waits, folded, under « More
        // about it », and a card whose description says no more has no fold.
        function test_a_long_description_is_folded_under_one_sentence() {
            const about = "Brings a pupil's timetable. Each lesson goes into a calendar of yours, " + "and much more. ".repeat(30)
            const tab = make([offer({ about: about, summary: "Brings a pupil's timetable.", more: true }),
                              offer({ id: "summed", about: about, summary: "A pupil's lessons, in your calendar.", more: true }),
                              offer({ id: "short", about: "Lessons.", summary: "Lessons.", more: false })])
            compare(find(tab, "extensionSummary:timetable").text, "Brings a pupil's timetable.")
            compare(find(tab, "extensionSummary:summed").text, "A pupil's lessons, in your calendar.", "the manifest's summary wins")
            verify(texts(tab, []).join("\n").indexOf("and much more") < 0, "the rest folded")
            const more = find(tab, "extensionMore:timetable")
            verify(more.visible && !more.open, "folded by default")
            compare(more.title, "extension-more-about")
            verify(!find(tab, "extensionMore:short").visible, "nothing more to say: no fold")
            more.want(true)
            waitForRendering(tab)
            const whole = find(tab, "extensionAbout:timetable")
            verify(whole !== null && whole.visible)
            compare(whole.text, about)
            verify(find(tab, "extensionAbout:summed") === null, "another card stays folded")
        }

        function test_versions_an_update_and_the_list_read_again() {
            mock.extensions = view([
                offer({ installed: true, enabled: true, versionLine: "Version 0.2.0 runs here; 0.2.1 is offered.", update: "0.2.1", updateLabel: "Update to version 0.2.1" }),
                offer({ id: "asks", installed: true, enabled: true, versionLine: "Version 1.0 runs here; 1.1 is offered.", waiting: "Version 1.1 asks for more than the one in use: these sites: new.example.org." }),
                offer({ id: "fresh", versionLine: "Version 0.1.0 is offered." })
            ], { list: "The list in use is number 2, read today at 10:15, from the address below over a checked connection.", leftOut: "One extension of the list cannot be used by this version of Sioul: watch. A newer version may read it.", updates: 2, asks: ["Asks: Version 1.1 asks for more than the one in use: these sites: new.example.org."] })
            mock.extensionSignInForm = ""
            mock.asked = []
            const tab = createTemporaryObject(tabComponent, root)
            waitForRendering(tab)
            compare(find(tab, "extensionVersion:timetable").text, "Version 0.2.0 runs here; 0.2.1 is offered.")
            compare(find(tab, "extensionVersion:fresh").text, "Version 0.1.0 is offered.", "one not installed: the version offered")
            // An update that asks for no more: its own button; one that asks for more: Take the update, under what it asks.
            const update = find(tab, "extensionUpdate:timetable")
            verify(update.visible && update.text === "Update to version 0.2.1")
            verify(!find(tab, "extensionUpdate:asks").visible && find(tab, "extensionAccept:asks").visible)
            update.clicked()
            compare(mock.asked[mock.asked.length - 1], "update timetable")
            // The list in use, said at the foot, and read again on demand.
            compare(find(tab, "extensionsList").text, "The list in use is number 2, read today at 10:15, from the address below over a checked connection.")
            // An entry this Sioul cannot use is named there too, never only missing.
            verify(find(tab, "extensionsLeftOut").visible && find(tab, "extensionsLeftOut").text.indexOf("watch") > 0)
            find(tab, "extensionsReadList").clicked()
            compare(mock.asked[mock.asked.length - 1], "read list")
            // The repository's address: nothing to trust, nothing asked.
            verify(!find(tab, "extensionsTrust").visible && !find(tab, "extensionsTrustSource").visible)
            // Update all: one question first, since one of them asks for more; nothing until yes.
            const all = find(tab, "extensionsUpdateAll")
            verify(all.visible && all.text === "Update all (2)")
            all.clicked()
            const dialog = tab.updateAllDialog
            tryCompare(dialog, "opened", true)
            verify(texts(dialog.contentItem, []).indexOf("Asks: Version 1.1 asks for more than the one in use: these sites: new.example.org.") >= 0)
            compare(mock.asked[mock.asked.length - 1], "read list", "nothing taken before the yes")
            dialog.accept()
            compare(mock.asked[mock.asked.length - 1], "update all")
            tryCompare(dialog, "opened", false)
            // Several that ask for no more: at once. One alone: no Update all.
            mock.extensions = view([offer({ update: "0.2.1", installed: true }), offer({ id: "b", update: "2", installed: true })], { updates: 2 })
            waitForRendering(tab)
            find(tab, "extensionsUpdateAll").clicked()
            compare(mock.asked[mock.asked.length - 1], "update all")
            verify(!dialog.opened)
            mock.extensions = view([offer({ update: "0.2.1", installed: true })], { updates: 1 })
            waitForRendering(tab)
            verify(!find(tab, "extensionsUpdateAll").visible)
        }

        function test_sign_in_reads_each_field_as_it_is_now() {
            const tab = make([offer({ installed: true, enabled: true })])
            mock.extensionSignInForm = JSON.stringify({ id: "planity", name: "Planity", french: false, fields: [
                { kind: "email", label: "Email", masked: false },
                { kind: "password", label: "Password", masked: true },
                { kind: "web-address", label: "Web address", masked: false }] })
            const dialog = tab.signInFormDialog
            tryCompare(dialog, "opened", true)
            find(dialog.contentItem, "extensionCred:email").item.text = "alex@example.org"
            find(dialog.contentItem, "extensionCred:password").item.text = "hunter2"
            find(dialog.contentItem, "extensionCred:web-address").item.text = "https://calendar.example.org/feed?key=k"
            // What a field's last change said may lag behind (a phone's keyboard composing): the fields are read at Sign in.
            dialog.typed = {}
            find(dialog.footer, "extensionSignInDo").clicked()
            compare(mock.asked, ['creds planity {"email":"alex@example.org","password":"hunter2","web-address":"https://calendar.example.org/feed?key=k"}'])
            tryCompare(dialog, "opened", false)
        }

        function test_a_token_is_masked_and_its_page_opens_outside_sioul() {
            const tab = make([offer({ installed: true, enabled: true })])
            mock.extensionSignInForm = JSON.stringify({ id: "forge", name: "Example Forge", french: false, make: { url: "https://forge.example.org/settings/tokens/new?read=1", label: "Make one on forge.example.org" }, fields: [
                { kind: "token", label: "Access token", masked: true }] })
            const dialog = tab.signInFormDialog
            tryCompare(dialog, "opened", true)
            const opened = []
            dialog.opener = url => opened.push(url)
            compare(find(dialog.contentItem, "extensionCred:token").item.echoMode, TextInput.Password, "the token masked")
            const button = find(dialog.contentItem, "extensionMakeToken")
            verify(button.visible && button.text === "Make one on forge.example.org", button.text)
            button.clicked()
            compare(opened, ["https://forge.example.org/settings/tokens/new?read=1"], "in the system's browser")
            compare(mock.asked, [], "the extension is not called")
            find(dialog.contentItem, "extensionCred:token").item.text = "token-made-for-a-test"
            find(dialog.footer, "extensionSignInDo").clicked()
            compare(mock.asked, ['creds forge {"token":"token-made-for-a-test"}'])
            tryCompare(dialog, "opened", false)
            // A form without a page to make one shows no such button.
            mock.extensionSignInForm = ""
            mock.extensionSignInForm = JSON.stringify({ id: "forge", name: "Example Forge", french: false, fields: [{ kind: "token", label: "Access token", masked: true }] })
            tryCompare(dialog, "opened", true)
            verify(!find(dialog.contentItem, "extensionMakeToken").visible)
            find(dialog.footer, "extensionSignInCancel").clicked()
        }

        function test_cancelling_the_credentials_form_runs_nothing() {
            const tab = make([offer({ installed: true, enabled: true })])
            mock.extensionSignInForm = JSON.stringify({ id: "planity", name: "Planity", french: false, fields: [
                { kind: "password", label: "Password", masked: true }] })
            const dialog = tab.signInFormDialog
            tryCompare(dialog, "opened", true)
            find(dialog.footer, "extensionSignInCancel").clicked()
            compare(mock.asked, ["creds planity "])
            tryCompare(dialog, "opened", false)
        }
    }
}
