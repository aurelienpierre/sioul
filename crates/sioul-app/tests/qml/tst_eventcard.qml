// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The event's card on the task card's anatomy (EventCard.qml; the event
// card's design, steps 4 to 6): its bar, its pills and what a press of each
// does, for an event of yours, a meeting someone else organizes, one you
// organize and a task's time; each editor's one order; its notes written in
// place and the guards that keep them. Fiction only, in French, the words
// read from fr/sioul.ftl. Run by tools/qml-test.sh; its pictures, set
// `pictures` below to a folder (a change of your own, not to commit).

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    // Where the pictures go; none when empty.
    readonly property string pictures: ""
    readonly property var theme: testTheme
    readonly property var sioulLocale: Qt.locale("fr_FR")
    property bool compact: false
    property var opened: []
    property var thingShown: null
    property var menuAt: null

    function openThing(item, fromCard) { root.opened.push(item) }
    property var outside: []
    function openOutside(url) { root.outside.push(url) }
    function showClientRecord(client, row) { root.opened.push({ kind: "record", client: client, row: row }) }
    function openMail(ref) { root.opened.push({ kind: "mail", ref: ref }) }
    function openContact(key) { root.opened.push({ kind: "contact", key: key }) }
    function openAccounts() {}
    function linkFrom(source) {}
    function openChain(source) {}

    width: 100
    height: 100

    // Sioul's window, with the theme's palette (SioulWindow.qml): the cards stand in it.
    ApplicationWindow {
        id: win

        readonly property var theme: testTheme

        width: 520
        height: 800
        visible: true
        color: testTheme.background
        palette.window: testTheme.background
        palette.windowText: testTheme.text
        palette.base: testTheme.field
        palette.text: testTheme.text
        palette.button: testTheme.button
        palette.buttonText: testTheme.text
        palette.brightText: testTheme.accentText
        palette.dark: testTheme.accent
        palette.mid: testTheme.pressed
        palette.light: testTheme.hover
        palette.midlight: testTheme.line
        palette.highlight: testTheme.selection
        palette.highlightedText: testTheme.text
        palette.placeholderText: testTheme.muted
    }

    Theme {
        id: testTheme

        dark: true
        compact: root.compact
    }

    QtObject {
        id: mock

        property string status: ""
        property string taskSaves: ""
        property var calls: []
        property var words: ({})
        property var changes: []
        // Orders held, as if still being written.
        property bool slow: false
        property var held: []

        signal answered(string key, string answer)
        signal eventWritten(string key, string at, string problem)
        signal agendaChanged
        signal tasksChanged
        signal placesChanged
        signal itemsChanged(string kind, string keys)
        signal addressesSuggested(string typed, string suggested)
        signal linksChanged
        signal tiesRead
        signal eventMade(string token, string key, string problem)

        // A new event's card asked (`ask("new-event")`, each question) and each one made (`makeEvent`).
        property var newAsked: []
        property var madeEvents: []
        // What `makeEvent` answers: "" made, else the problem said (nothing made).
        property string makeProblem: ""

        // A new event's card, as `agenda::new_event_whole` gives it: its times given whole, else
        // the hour asked (9:00 the day asked, an hour long).
        function newEvent(asked) {
            const day = asked.day || "2096-10-01"
            const start = asked.start || day + "T" + (asked.hour >= 0 ? (asked.hour < 10 ? "0" : "") + asked.hour : "09") + ":00"
            const end = asked.end || day + "T" + (asked.hour >= 0 ? (asked.hour + 1 < 10 ? "0" : "") + (asked.hour + 1) : "10") + ":00"
            const calendar = asked.calendar === "local/Loisirs" ? { id: "local/Loisirs", name: "Loisirs", color: "#fa5252", area: "leisure" } : { id: "local/Personnel", name: "Personnel", color: "#12b886", area: "admin" }
            const card = Object.assign({}, mock.base, { making: true, id: "", key: "", uid: "", start: 4000003200, end: 4000006800, summary: "", when: start + " – " + end, when_pill: start.slice(11) + " – " + end.slice(11), calendar: calendar.name, color: calendar.color, area: calendar.area, area_own: false, area_agenda: calendar.area, categories: [], busy_writable: false })
            return JSON.stringify({ card: card, form: { edit: { title: "", start: start, end: end, all_day: asked.all_day === true, location: "", notes: "", repeat: "", every: 1, margins: { before: 0, after: 0 }, demands: {}, remind: "" }, calendar: calendar.id, calendar_name: calendar.name }, calendars: ["Personnel", "Loisirs", "Travail"].map(n => ({ id: "local/" + n, name: n, color: null })), categories: ["Banque", "Santé", "Véhicule"], reminder: {} })
        }
        // Made off the window's thread, told later, as `eventwrites::make` does.
        function makeEvent(token, edit, calendar, orders, ties) {
            mock.madeEvents.push({ token: token, edit: JSON.parse(edit), calendar: calendar, orders: JSON.parse(orders), ties: JSON.parse(ties) })
            const problem = mock.makeProblem
            const made = JSON.parse(edit)
            if (problem === "")
                mock.events = Object.assign({}, mock.events, { made: mock.made("made", { summary: made.title, when: "", when_pill: made.start }) })
            Qt.callLater(() => mock.eventMade(token, problem === "" ? "made" : "", problem))
        }

        // « Préparer… » asked (shared supplies B5): [uris, what] each; a task that gathers for « dinner ».
        property var prepared: []
        property var gathering: null
        // A sum to pay, as pay.rs reads one typed and shows it: « 2.1 EUR bus ».
        function payTyped(text) {
            const found = /^(\d+(?:[.,]\d+)?)\s*(?:EUR)?\s*(.*)$/.exec(text)
            return found ? JSON.stringify({ amount: Number(found[1].replace(",", ".")), about: false, means: "", words: found[2], currency: "EUR" }) : ""
        }
        function payText(pay) {
            const p = JSON.parse(pay)
            return (p.amount + " EUR " + (p.words || "")).trim()
        }
        function prepareSupplies(uris, what) {
            mock.prepared.push([uris, what])
            return ""
        }
        function text(key) { return mock.words[key] || key }
        function fill(text, args) {
            let out = text
            for (const name in args)
                out = out.replace(new RegExp("\\{ ?\\$" + name + " ?\\}", "g"), args[name])
            return out
        }
        function textWith(key, name, value) { return mock.fill(mock.text(key), { [name]: value }) }
        function textArgs(key, args) {
            const given = JSON.parse(args)
            if (key === "event-repeat-unit")
                return "semaines"
            if (key === "event-repeat-every")
                return "Toutes les"
            return mock.fill(mock.text(key), given)
        }
        function textCounted(key, n) { return mock.fill(mock.text(key), { n: n }) }

        readonly property var base: ({ all_day: false, before: 0, after: 0, location: "", categories: [], color: "#12b886", recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, organized: false, task: "", list: "", notes: "", organizer: "", attendees: [], people: [], why: "", status: "confirmed", own_answer: "", geo: "", marked_busy: true, busy_writable: true, busy_why: "", rid: "", for_you: false, for_you_line: "", conflicts: [], repeats: "", pause: "", whose: "", brought_by: "", another_persons: false, area: "admin+leisure", declined: false })
        function made(key, more) { return Object.assign({}, mock.base, { id: "event:" + key, key: key, uid: key, start: 4000003200, end: 4000005900, calendar: "Personnel" }, more) }
        readonly property var lines: "Apporter la carte grise et le dernier procès-verbal. Le garage rappelle la veille si un créneau se libère plus tôt."
        property var events: ({})
        function refresh() {
            const guest = (name, answer, organizer, you) => ({ name: name, address: name.toLowerCase().replace(" ", ".") + "@example.org", answer: answer, organizer: organizer === true, optional: false, contact: "", you: you === true })
            mock.events = {
                light: mock.made("light", { summary: "Marché", when: "samedi 19 décembre · 9:00 – 10:00", when_pill: "sam. 19 déc. · 9:00 – 10:00" }),
                garage: mock.made("garage", { summary: "Contrôle technique", when: "mercredi 16 décembre · 16:00 – 16:45", when_pill: "mer. 16 déc. · 16:00 – 16:45", categories: ["Véhicule"], location: "Garage du Centre, 8 rue des Tanneurs", notes: mock.lines, before: 25 }),
                full: mock.made("full", { summary: "Atelier de reliure : couture et dos", when: "jeudi 17 décembre · 14:00 – 16:30", when_pill: "jeu. 17 déc. · 14:00 – 16:30", calendar: "Loisirs", color: "#fa5252", area: "leisure", categories: ["Reliure"], status: "tentative", tentative: true, recurring: true, repeats: "Toutes les semaines", location: "Maison des associations, 3 place du Marché", people: [guest("Dominique Lefèvre", "accepted"), guest("Alex Martin", "accepted"), guest("Sam Roy", "tentative"), guest("Noa Petit", "needs-action")], notes: "Séance 4 sur 6. On coud les cahiers et on colle le dos ; les couvertures viennent la semaine prochaine.\n\n- [ ] Apporter les cahiers pliés\n- [ ] Rendre le plioir emprunté", before: 25, marked_busy: false }),
                theirs: mock.made("theirs", { summary: "Répétition supplémentaire avant le concert", when: "samedi 19 décembre · 10:00 – 12:00", when_pill: "sam. 19 déc. · 10:00 – 12:00", categories: ["Chorale"], with_others: true, organizer: "Camille Renard", own_answer: "needs-action", busy_writable: false, location: "Salle des fêtes, 3 place du Marché", people: [guest("Camille Renard", "", true), guest("Dominique Lefèvre", "accepted"), guest("Alex Martin", "tentative"), guest("Vous", "needs-action", false, true)], notes: "Bonjour à toutes et à tous, nous ajoutons une répétition pour caler le final. Merci d'apporter les partitions du deuxième cahier et de quoi boire.\n\n- [ ] Cahier 2" }),
                mine: mock.made("mine", { summary: "Point sur les affiches du festival", when: "jeudi 17 décembre · 11:00 – 11:30", when_pill: "jeu. 17 déc. · 11:00 – 11:30", calendar: "Travail", color: "#4dabf7", area: "work", categories: ["Impression"], with_others: true, organized: true, busy_writable: false, location: "Visio : lien dans les notes", people: [guest("Vous", "", true, true), guest("Dominique Lefèvre", "accepted"), guest("Alex Martin", "needs-action")], notes: "Choisir le papier et le format, puis valider le devis de l'imprimerie avant le 8 janvier." }),
                block: mock.made("block", { summary: "Décider : le papier", when: "jeudi 17 décembre · 11:00 – 11:30", when_pill: "jeu. 17 déc. · 11:00 – 11:30", task: "t1", list: "Atelier" })
            }
        }
        function ask(kind, json) {
            // A new event's card: read off the window's thread, its answer told later.
            if (kind === "new-event") {
                mock.newAsked.push(JSON.parse(json))
                const answer = mock.newEvent(JSON.parse(json))
                Qt.callLater(() => mock.answered(kind + " " + json, answer))
                return ""
            }
            if (kind === "event-records") {
                const answer = JSON.stringify(JSON.parse(json).uri === "sioul:event/garage" ? mock.records : [])
                Qt.callLater(() => mock.answered(kind + " " + json, answer))
                return ""
            }
            if (kind !== "event-card")
                return ""
            const asked = JSON.parse(json)
            const card = mock.events[asked.key]
            if (!card)
                return JSON.stringify({ card: {} })
            const prepared = asked.key === "garage" ? { line: "Partir à 15:35", rid: "", to_do_before: [{ uid: "g1", title: "Retrouver la carte grise" }, { uid: "g2", title: "Vérifier la pression des pneus" }], before_tasks: [{ uid: "g1", title: "Retrouver la carte grise", done: false, read_only: false, steps: [{ uid: "g1a", title: "Chercher dans la boîte à gants" }] }, { uid: "g2", title: "Vérifier la pression des pneus", done: false, read_only: true, steps: [{ uid: "g2a", title: "Trouver le manomètre" }] }] } : asked.key === "full" ? { line: "Partir à 13:10 (bus 24).", to_do_before: [{ uid: "f1", title: "Découper les cartons de couverture" }, { uid: "f2", title: "Emporter le fil de lin" }], getting_there: [{ uid: "bus", key: "bus", title: "Bus 24, arrêt Halles", start: 1, end: 2, when: "13:10 – 13:35", unconfirmed: false }] } : {}
            const answer = JSON.stringify({ card: card, form: { edit: { title: card.summary, repeat: card.recurring ? "weekly" : "", every: 1, ends: "", demands: {}, remind: "" }, calendar: "local/" + card.calendar }, calendars: ["Personnel", "Loisirs", "Travail"].map(n => ({ id: "local/" + n, name: n, color: null })), categories: ["Banque", "Chorale", "Impression", "Logement", "Reliure", "Santé", "Véhicule"], reminds: card.task !== "" ? null : [{ value: "", label: "Comme d’habitude (30 minutes)" }, { value: "none", label: "Pas pour celui-ci" }, { value: "15", label: "15 minutes avant" }], reminder: { line: "", remind: asked.key === "full" ? "15" : "", writable: true, free: false }, pairing: { task: null, adoptable: [], can: true }, appointment: prepared, invitation: asked.key === "theirs" ? "/mail/invite.eml" : "", invitation_line: null, refused: null, gathering: asked.key === "dinner" ? mock.gathering : null, find_time: mock.findTime, turn: asked.key === "light" ? mock.turn : null })
            mock.answered(kind + " " + json, answer)
            return answer
        }
        // The clients' records written on the garage's time.
        property var records: []
        // A rotation's turn (`turn`), and the turns given to another holder (`changeTurn`).
        property var turn: null
        property var turnsChanged: []
        function changeTurn(key, holder) { mock.turnsChanged = mock.turnsChanged.concat([[key, holder]]) }
        // « Trouver un moment… »'s people (`find_time`): who has an agenda here, by their cards' addresses.
        property var findTime: []
        // The open tasks a field finds by their words (`searchTasks`).
        // Those `except` names (one a line) left out, as the backend leaves them out before counting.
        property string searchedExcept: ""
        function searchTasks(text, except) {
            mock.searchedExcept = except || ""
            const left = (except || "").split("\n")
            return JSON.stringify([{ uid: "g3", title: "Laver la voiture" }, { uid: "g1", title: "Retrouver la carte grise" }, { uid: "g4", title: "Vidanger la voiture", read_only: true }].filter(t => left.indexOf(t.uid) < 0 && (t.title.toLowerCase().indexOf(text.toLowerCase()) >= 0 || text === "voiture")))
        }
        function changeEvent(key, order) {
            mock.changes.push(Object.assign({ key: key }, JSON.parse(order)))
            if (mock.slow)
                mock.held.push(key)
            else
                mock.eventWritten(key, key, "")
        }
        function tickedNotes(notes, line, state) {
            const rows = notes.split("\n")
            rows[line] = rows[line].replace("[ ]", "[x]")
            return JSON.stringify({ notes: rows.join("\n"), mark: "done", words: "" })
        }
        function related(uri) {
            return JSON.stringify(uri.endsWith("garage") ? [{ uri: "mid:a@example.org", kind: "mail", title: "Garage du Centre : votre rendez-vous du 16 décembre", detail: "", how: "Lié", when: "", found: true, key: "a" }, { uri: "sioul:note/voiture.md", kind: "note", title: "Voiture : entretien et factures", detail: "", how: "Lié", when: "", found: true, key: "voiture.md" }] : [])
        }
        function descriptionHtml(markdown, tickable) {
            return markdown.split("\n\n").map(p => "<p>" + p.split("\n").map(l => l.replace(/^- \[ \] /, "☐ ").replace(/^- \[x\] /, "☑ ")).join("<br>") + "</p>").join("")
        }
        function setTaskStatus(uid, status) { mock.calls.push(uid + " " + status) }
        function answerInvitation(file, answer) { mock.calls.push("answer " + answer) }
        function firstTime(which) { return false }
        function suggestsAddresses() { return false }
        property var namedFor: []
        function placesNamed(word, event) { mock.namedFor = mock.namedFor.concat([event]); return JSON.stringify("garage du centre".startsWith(word.toLowerCase()) ? [{ typed: "@" + word, name: "Garage du Centre", address: "1 rue du Port", place: { contact: "sioul:contact/garage-card", address: "" } }] : []) }
        function suggestAddresses(typed, calendar) { mock.addressesSuggested(typed, JSON.stringify({ used: ["Rue Blanche"], found: [] })) }
        function eventPoint(geo, location) { return "{}" }
        function locatePlace(location) { return "" }
        function zoneOffset(seconds) { return 0 }
        function eventForm(key) {
            mock.calls.push("form " + key)
            return JSON.stringify({ edit: { title: "", location: "", notes: "", start: "2096-10-01T09:00", end: "2096-10-01T10:00", all_day: false, repeat: "", margins: { before: 0, after: 0 }, demands: {}, remind: "" }, calendar: "local/Travail", calendar_name: "Travail", here_only: "", stays: "", read_only: false, guests: [] })
        }
        function calendars() { return "[]" }
        function clockLine(start, end, clock) { return "" }
        function forYouFalls(start, end, clock) { return "" }
        function zoneName() { return "Europe/Paris" }
        function ownReminderChoices(current, leave) { return "{}" }
        function reminderChoices(current) { return "[]" }
        function pauseSources() { return "{}" }
        function guestCompletions(typed) { return "[]" }
    }

    Component {
        id: hostComponent

        CardHost {
            sioul: mock
            theme: testTheme
            window: root
            anchors.fill: parent
        }
    }

    // Every item under `item` that `test` takes.
    function all(item, test) {
        const out = []
        const walk = it => {
            if (!it)
                return
            if (test(it))
                out.push(it)
            for (const kid of it.children || [])
                walk(kid)
            if (it.contentItem && it.contentItem !== it)
                walk(it.contentItem)
        }
        walk(item)
        return out.filter((x, i) => out.indexOf(x) === i)
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (const kid of item.children || []) {
            const found = root.find(kid, name)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? root.find(item.contentItem, name) : null
    }

    TestCase {
        id: cards

        name: "EventCard"
        when: windowShown

        function initTestCase() {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const said = /^([a-z][a-z0-9-]*) = (.+)$/.exec(line)
                if (said)
                    words[said[1]] = said[2]
            }
            verify(Object.keys(words).length > 1000, "the French words read")
            words["qt-locale"] = "fr_FR"
            mock.words = words
        }

        function init() {
            mock.calls = []
            mock.changes = []
            mock.newAsked = []
            mock.madeEvents = []
            mock.makeProblem = ""
            mock.held = []
            mock.slow = false
            mock.refresh()
            root.opened = []
            root.outside = []
            root.compact = false
            win.width = 520
            win.height = 800
        }

        function open(key) {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            host.show({ kind: "event", srcKey: key, srcStart: 4000003200 })
            tryVerify(() => host.eventCard !== null && host.eventCard.there)
            waitForRendering(host)
            return host
        }

        // Held online: its place is a page to open, never an address to find on a map; with a
        // postal address beside it, both.
        function test_a_place_online_opens_its_page() {
            const card = open("garage").eventCard
            const directions = root.find(card, "eventCardDirections")
            const link = root.find(card, "eventCardPlaceLink")
            verify(directions.visible && !link.visible)
            const moved = place => card.event = Object.assign({}, card.event, { location: place })
            moved("https://user@meet.example.org/abc?pwd=1.")
            compare(card.placeLink, "https://user@meet.example.org/abc?pwd=1")
            verify(!directions.visible && link.visible)
            compare(link.text, mock.textWith("event-open-link", "host", "meet.example.org"), "the host, never the name before it")
            link.clicked()
            card.directions()
            compare(root.outside, ["https://user@meet.example.org/abc?pwd=1", "https://user@meet.example.org/abc?pwd=1"])
            moved("Room 2, 8 rue des Tanneurs (https://meet.example.org/abc)")
            compare(card.placeLink, "https://meet.example.org/abc")
            verify(directions.visible && link.visible)
            compare(card.placeWords, "Room 2, 8 rue des Tanneurs", "the map is asked for the place alone")
            moved("Zoom: https://meet.example.org/abc")
            verify(!directions.visible && link.visible, "a call's name is no place")
            moved("Réunion Zoom, ID: 123 456, https://meet.example.org/abc")
            verify(!directions.visible && link.visible)
            moved("Ligne 4, https://tram.example.org")
            verify(directions.visible)
            moved("Town hall https://hall.example.org")
            verify(directions.visible && link.visible)
            moved("https://maps.example.org/Hall_(town)")
            compare(card.placeLink, "https://maps.example.org/Hall_(town)")
        }

        function pill(card, name) { return root.find(card, name) }
        function shown(card, name) {
            const item = root.find(card, name)
            return item !== null && item.visible
        }
        // A menu's or an editor's part, by its name.
        function inMenu(menu, name) {
            for (let i = 0; i < menu.count; ++i) {
                if (menu.itemAt(i) && menu.itemAt(i).objectName === name)
                    return menu.itemAt(i)
            }
            return null
        }
        // The popup now open whose name is `name`.
        function popup(name) {
            const overlay = win.Overlay.overlay
            for (const item of overlay.children) {
                const found = root.find(item, name)
                if (found)
                    return found
            }
            return null
        }
        function save(name) {
            if (root.pictures === "")
                return
            wait(150)
            grabImage(win.contentItem.parent).save(root.pictures + "/" + name + ".png")
        }

        // Nothing wider than the card, at a computer's and a phone's width; no « Modifier », no
        // sentence under the title: the pills say them.
        function test_the_layout_data() {
            return [{ tag: "computer", compact: false, width: 520, height: 800 }, { tag: "narrow", compact: false, width: 440, height: 800 }, { tag: "phone", compact: true, width: 412, height: 891 }]
        }
        function test_the_layout(data) {
            root.compact = data.compact
            win.width = data.width
            win.height = data.height
            for (const key of ["light", "garage", "full", "theirs", "mine", "block"]) {
                const host = open(key)
                const card = host.eventCard
                verify(!shown(card, "cardEdit") && !shown(card, "cardWhen") && !shown(card, "cardWhy"), key)
                for (const name of ["eventPillsFiled", "eventPillsTime", "cardBar"]) {
                    const row = root.find(card, name)
                    for (const item of row.children)
                        verify(!item.visible || item.mapToItem(card, item.width, 0).x <= card.width + 0.5, key + " " + name + " " + item.objectName)
                }
                const title = root.find(card, "cardTitle"), pills = root.find(card, "eventPills")
                verify(title.mapToItem(card, 0, title.height).y <= pills.mapToItem(card, 0, 0).y, "the title, then the pills")
                save(data.tag + "-" + key)
                host.destroy()
            }
        }

        // The record a client has of this time of it is on its card, and opens over their page.
        function test_the_record_written_on_it() {
            mock.records = [{ client: "c-1", row: "treatment/r-1", words: "Treatment · Marie Exemple" }]
            const card = open("garage").eventCard
            tryVerify(() => shown(card, "eventCardRecord"))
            const record = root.find(card, "eventCardRecord")
            compare(record.text, "Treatment · Marie Exemple")
            record.clicked()
            compare(root.opened, [{ kind: "record", client: "c-1", row: "treatment/r-1" }])
            mock.records = []
            const other = open("light").eventCard
            wait(50)
            verify(!shown(other, "eventCardRecord"))
        }

        // Custody phase 1: a turn's card says whose it is until when and what the pattern had;
        // its holder changed as agreed already; no such line on any other event.
        function test_a_turn_says_whose_it_is_and_changes_holder() {
            mock.turn = { rotation: "r", line: "With Parent B until Mon 11 Jan 08:30", had: "The pattern had: with Parent A.", holders: ["Parent A", "Parent B"], holder: 1 }
            const card = open("light").eventCard
            verify(shown(card, "eventTurn"), "the turn's line")
            compare(root.find(card, "eventTurnLine").text, "With Parent B until Mon 11 Jan 08:30")
            verify(shown(card, "eventTurnHad"))
            mock.turnsChanged = []
            root.find(card, "eventTurnHolder").activated(0)
            compare(mock.turnsChanged, [["light", 0]])
            mock.turn = null
            verify(!shown(open("garage").eventCard, "eventTurn"), "another event: no line")
        }

        // Review 29 R29-7: « Trouver un moment… » ticks the event's own people (by their cards'
        // addresses), shows only when it names one of them, and says whether it is work.
        function test_find_time_ticks_the_event_s_people() {
            mock.findTime = [{ id: "person:dom", name: "Dominique", colour: "#0072b2", on: false, said: "", addresses: ["dominique.lefèvre@example.org"] }, { id: "card:kim", name: "Kim", colour: "#e69f00", on: true, said: "", addresses: ["kim@example.org"] }]
            const full = open("full").eventCard
            compare(full.findPeople.map(p => [p.id, p.on]), [["person:dom", true], ["card:kim", false]], "the event's people ticked, the planner's choice aside")
            verify(!full.findForWork)
            const garage = open("garage").eventCard
            verify(!garage.findPeople.some(p => p.on), "nobody named: the line stays hidden")
            verify(open("mine").eventCard.findForWork, "a work thing")
            mock.findTime = []
        }

        // Self-care or chore on an event (card-unity step 7), as on a task, with the same pill: faint
        // « Corvée ou soin de soi » while unsaid; said, one order with its time (`rid`, "" for one
        // that does not repeat), shown at once; on a phone, no pill while unsaid, its two lines in « + ».
        // You in two places, or too close to another (several agendas): no sentence of the card's
        // own (no notice rows on cards, the real profile's review of 24 December 2026), no colour (the
        // Day's and the Week's bracket is where you look); the time's pill says them to a screen
        // reader, and its editor one sentence each.
        function test_a_conflict_is_said_in_the_time_s_editor() {
            const said = "Serré avec « Vidange » : 3 min entre les deux, moins que les 5 min gardées."
            mock.events.garage = Object.assign({}, mock.events.garage, { conflicts: [said] })
            const card = open("garage").eventCard
            verify(!shown(card, "eventConflict"), "no sentence on the card")
            const when = pill(card, "eventWhen")
            verify(!when.tinted, "no colour")
            verify(when.Accessible.description.indexOf(said) >= 0, when.Accessible.description)
            when.clicked()
            wait(20)
            const line = popup("eventConflict")
            verify(line !== null && line.visible, "said in the time's editor")
            compare(line.text, said)
            keyClick(Qt.Key_Escape)
        }

        // A meeting you organize: its time's pill opens its form, where its guests are told; while
        // it has a conflict, its time's editor first, which says it, its form one press away (review
        // 39 R39-4: the conflict was said nowhere on such a card).
        function test_an_organized_meeting_s_conflict_is_said_in_its_time_s_editor() {
            const said = "At the same time as « Swimming »."
            mock.events.garage = Object.assign({}, mock.events.garage, { with_others: true, organized: true, attendees: ["sam@example.org"], conflicts: [said] })
            const card = open("garage").eventCard
            const when = pill(card, "eventWhen")
            when.clicked()
            wait(20)
            const line = popup("eventConflict")
            verify(line !== null && line.visible, "said in the time's editor")
            compare(line.text, said)
            const form = popup("eventWhenForm")
            verify(form !== null && form.visible, "its form one press away")
            keyClick(Qt.Key_Escape)
        }

        function test_an_event_says_self_care_or_chore() {
            const card = open("garage").eventCard
            const meaning = pill(card, "eventMeaning")
            verify(meaning instanceof MeaningPill && meaning.visible && meaning.faint, "faint while unsaid")
            compare(meaning.word, mock.text("task-pill-meaning-empty"))
            mock.changes = []
            // The order written later, as Sioul does: what the card shows at once is its own.
            mock.slow = true
            meaning.clicked()
            wait(20)
            const care = popup("eventMeaning:care")
            verify(care !== null && !care.checked)
            verify(popup("eventMeaning:unsaid") !== null, "« Ne pas le dire » offered")
            care.triggered()
            compare(mock.changes, [{ key: "garage", field: "meaning", value: "care", rid: "" }])
            verify(!meaning.faint, "said: shown at once")
            compare(meaning.word, mock.text("task-meaning-care"))
            keyClick(Qt.Key_Escape)
            root.compact = true
            try {
                const phone = open("garage").eventCard
                verify(!shown(phone, "eventMeaning"), "a phone: no pill while unsaid")
                pill(phone, "eventAddDetail").clicked()
                wait(20)
                verify(popup("eventAdd:meaning-care") !== null && popup("eventAdd:meaning-chore") !== null, "its two lines in « + »")
                mock.changes = []
                popup("eventAdd:meaning-chore").triggered()
                compare(mock.changes.map(c => [c.field, c.value]), [["meaning", "chore"]])
                verify(shown(phone, "eventMeaning"), "said: its pill")
                keyClick(Qt.Key_Escape)
            } finally {
                root.compact = false
                mock.slow = false
            }
        }

        function test_an_event_of_yours_edits_each_field_in_place() {
            const card = open("garage").eventCard
            compare(pill(card, "eventAgenda").word, "Personnel")
            verify(!pill(card, "eventAgenda").readOnly)
            compare(pill(card, "eventCategory").word, "Véhicule")
            compare(pill(card, "eventWhen").word, "mer. 16 déc. · 16:00 – 16:45")
            verify(!shown(card, "eventState"), "« Confirmé » is not said")
            verify(!shown(card, "eventRepeatPill") && !shown(card, "eventGuestsPill"), "only what it has")
            verify(shown(card, "eventCardDirections"))
            // 16u: what it is for, its agenda's at first (faint), said for this event alone.
            const area = pill(card, "eventArea")
            verify(!area.readOnly && area.faint, "its agenda's at first, changed here")
            mock.changes = []
            area.clicked()
            wait(20)
            const work = popup("eventArea:work")
            verify(work !== null && !work.checked)
            verify(popup("eventArea:admin").checked && popup("eventArea:leisure").checked, "as its agenda says")
            verify(!popup("eventArea:agenda").enabled, "its agenda's already")
            // Review 25 R25-18: the four domains, « Ménage » kept when another is ticked.
            verify(popup("eventArea:household") !== null, "« Ménage » offered")
            mock.slow = true
            card.setArea("household", true)
            compare(mock.changes, [{ key: "garage", field: "area", value: "admin+household+leisure" }])
            mock.changes = []
            card.change({ field: "area", value: "admin+leisure" }, { area: "admin+leisure", area_own: true })
            mock.changes = []
            card.setArea("leisure", false)
            compare(mock.changes, [{ key: "garage", field: "area", value: "admin" }])
            verify(!area.faint && card.event.area_own === true, "your own word, shown at once")
            compare(area.word, mock.text("area-admin"))
            mock.slow = false
            keyClick(Qt.Key_Escape)
            mock.changes = []
            card.change({ field: "area", value: "" }, { area: card.event.area_agenda || "admin+leisure", area_own: false })
            compare(mock.changes, [{ key: "garage", field: "area", value: "" }], "back to its agenda's")
            mock.changes = []
            // The place: written, its point gone with it.
            pill(card, "eventPlacePill").clicked()
            const place = popup("eventPlace")
            verify(place !== null && place.visible)
            save("editor-place")
            place.text = "Garage du Port"
            place.accepted()
            tryCompare(mock.changes, "length", 1)
            compare(mock.changes[0], { key: "garage", field: "edit", value: { location: "Garage du Port", geo: "" } })
            // « @ » names a card's address (places §2.3): its pointer and its words written together;
            // nothing written takes the place off, its pointer too (review 19, R19-4).
            mock.changes = []
            pill(card, "eventPlacePill").clicked()
            const named = popup("eventPlace")
            named.text = "@gar"
            named.textEdited()
            wait(400)
            named.accepted()
            tryCompare(mock.changes, "length", 1)
            compare(mock.changes[0], { key: "garage", field: "edit", value: { location: "1 rue du Port", geo: "", place: { contact: "sioul:contact/garage-card", address: "" } } })
            verify(mock.namedFor.length > 0 && mock.namedFor.every(e => e === true), "an event's « @ » names the places as an event writes them (R20-5)")
            mock.changes = []
            pill(card, "eventPlacePill").clicked()
            const emptied = popup("eventPlace")
            emptied.text = ""
            emptied.accepted()
            tryCompare(mock.changes, "length", 1)
            compare(mock.changes[0], { key: "garage", field: "edit", value: { location: "", geo: "", place: {} } })
            // The category, through the tasks' own picker.
            mock.changes = []
            pill(card, "eventCategory").clicked()
            wait(20)
            save("editor-category")
            card.setCategory("Banque", 0)
            compare(mock.changes, [{ key: "garage", field: "categories", value: ["Banque"] }])
            // The agenda and the state.
            mock.changes = []
            pill(card, "eventAgenda").clicked()
            const agendas = card.Overlay.overlay
            verify(agendas !== null)
            card.setStatus("tentative")
            compare(mock.changes, [{ key: "garage", field: "status", value: "tentative" }])
            // The title, by a tap on it; Enter saves.
            mock.changes = []
            card.writeTitle()
            const field = root.find(card, "cardTitleField")
            verify(field.visible)
            field.text = "Contre-visite"
            field.accepted()
            compare(mock.changes, [{ key: "garage", field: "edit", value: { title: "Contre-visite" } }])
        }

        // « À payer » on an event: each change sends every sum, to be kept where its needs are.
        function test_what_there_is_to_pay() {
            root.compact = true
            win.width = 412
            win.height = 891
            const bus = { amount: 2.1, about: false, means: "cash", words: "bus", currency: "EUR" }
            mock.events = Object.assign({}, mock.events, { doctor: mock.made("doctor", { summary: "Médecin", when_pill: "sam. 19 déc. · 9:00 – 10:00", to_pay: [bus] }), light: mock.made("light", { summary: "Marché", when_pill: "sam. 19 déc. · 9:00 – 10:00" }) })
            let host = open("light")
            verify(!shown(host.eventCard, "eventPays"), "a card shows what a thing has")
            host.eventCard.add("pay")
            verify(shown(host.eventCard, "eventPays"))
            host.destroy()
            host = open("doctor")
            const card = host.eventCard
            verify(shown(card, "eventPays"))
            compare(root.find(card, "payLine:0").text, "2.1 EUR bus")
            const means = root.find(card, "payMeans:0")
            compare(means.currentIndex, 1)
            verify(means.mapToItem(card, means.width, 0).x <= card.width + 0.5, "inside the card at 412 points")
            mock.changes = []
            const add = root.find(card, "payAdd")
            add.text = "30 consultation"
            add.accepted()
            compare(mock.changes, [{ key: "doctor", field: "pay", value: [bus, { amount: 30, about: false, means: "", words: "consultation", currency: "EUR" }] }])
            host.destroy()
        }


        // An event opened in the agenda while a line of another one is typed in: the words are
        // the first one's, and the second shows and keeps its own.
        function test_words_typed_stay_with_their_event() {
            const bus = { amount: 2.1, about: false, means: "", words: "bus", currency: "EUR" }
            const tram = { amount: 5, about: false, means: "", words: "tram", currency: "EUR" }
            mock.events = Object.assign({}, mock.events, {
                one: mock.made("one", { summary: "Un", when_pill: "sam. 19 déc. · 9:00 – 10:00", to_pay: [bus], needs: ["6 Œufs"] }),
                two: mock.made("two", { summary: "Deux", when_pill: "sam. 19 déc. · 9:00 – 10:00", to_pay: [tram], needs: ["Champagne"] })
            })
            win.requestActivate()
            tryVerify(() => win.active)
            const typed = { "payLine:0": "9 taxi", "needLine:0": "12 oeufs", "needAdd": "1 l lait", "payAdd": "xx" }
            for (const name of Object.keys(typed)) {
                const host = open("one")
                const card = host.eventCard
                const line = root.find(card, name)
                line.forceActiveFocus()
                verify(line.activeFocus, name)
                line.selectAll()
                for (const letter of typed[name])
                    keyClick(letter)
                mock.changes = []
                host.show({ kind: "event", srcKey: "two", srcStart: 4000003200 })
                tryVerify(() => host.eventCard.there && host.eventCard.key === "two")
                wait(50)
                compare(root.find(card, "payLine:0").text, "5 EUR tram", name)
                compare(root.find(card, "needLine:0").text, "Champagne", name)
                compare(root.find(card, "needAdd").text + root.find(card, "payAdd").text, "", name)
                win.contentItem.forceActiveFocus()
                wait(50)
                verify(mock.changes.every(c => c.key === "one"), name + ": " + JSON.stringify(mock.changes))
                compare(mock.changes.length, name === "payAdd" ? 0 : 1, name)
                host.destroy()
            }
        }

        // Shared supplies B4: « Ce qu'il faut » on an event's card, after its notes: its lines as
        // typed; one typed adds a line, a line emptied goes; « Préparer… » makes « Les courses »
        // or « La liste à emporter »; once a task gathers for it, its words say what is missing.
        // Nothing wider than the card at 412 points, in French and without a language.
        function test_what_it_needs_data() {
            return [{ tag: "fr", words: true }, { tag: "no-locale", words: false }]
        }
        function test_what_it_needs(data) {
            const words = mock.words
            if (!data.words)
                mock.words = {}
            root.compact = true
            win.width = 412
            win.height = 891
            mock.prepared = []
            mock.gathering = null
            mock.events = Object.assign({}, mock.events, { dinner: mock.made("dinner", { summary: "Dîner chez Sam", when: "samedi 19 décembre · 19:30 – 22:00", when_pill: "sam. 19 déc. · 19:30 – 22:00", needs: ["250 g Beurre doux", "6 Œufs", "Champagne"] }), light: mock.made("light", { summary: "Marché", when_pill: "sam. 19 déc. · 9:00 – 10:00" }) })
            let host = open("light")
            verify(!shown(host.eventCard, "eventNeeds"), "a card shows what a thing has")
            host.destroy()
            host = open("dinner")
            const card = host.eventCard
            verify(shown(card, "eventNeeds"))
            compare(root.find(card, "needLine:0").text, "250 g Beurre doux")
            const block = root.find(card, "eventNeeds")
            verify(block.mapToItem(card, block.width, 0).x <= card.width + 0.5, "inside the card at 412 points")
            const button = root.find(card, "eventNeedsPrepare")
            verify(button.mapToItem(card, button.width, 0).x <= card.width + 0.5, "« Préparer… » inside the card: " + button.text)
            compare(button.text, mock.text("needs-prepare"))
            mock.changes = []
            const add = root.find(card, "needAdd")
            add.text = "1 l lait"
            add.accepted()
            compare(mock.changes, [{ key: "dinner", field: "needs", value: ["250 g Beurre doux", "6 Œufs", "Champagne", "1 l lait"] }])
            mock.changes = []
            const first = root.find(card, "needLine:2")
            first.text = ""
            first.editingFinished()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value.indexOf("Champagne"), -1, "emptied, it goes")
            button.clicked()
            tryVerify(() => popup("eventPrepare:shopping") !== null)
            popup("eventPrepare:shopping").triggered()
            compare(mock.prepared, [[JSON.stringify(["sioul:event/dinner"]), "shopping"]])
            host.destroy()
            // A task gathers for it: its words, which open it.
            mock.gathering = { uid: "shop", missing: 2 }
            host = open("dinner")
            compare(root.find(host.eventCard, "eventNeedsPrepare").text, mock.textArgs("needs-missing-count", JSON.stringify({ n: 2 })))
            host.destroy()
            mock.gathering = null
            mock.words = words
            root.compact = false
            win.width = 520
            win.height = 800
        }

        function test_its_time_asks_once_as_the_editor_closes() {
            const card = open("garage").eventCard
            pill(card, "eventWhen").clicked()
            wait(20)
            save("editor-when")
            const from = popup("eventStartTime"), to = popup("eventEndTime")
            compare(to.clock, "09:38" === to.clock ? "09:38" : to.clock)
            const length = card.event.end - card.event.start
            from.text = "10:00"
            from.textEdited()
            compare(to.clock, "10:45", "the end follows: " + length / 60 + " minutes")
            compare(mock.changes.length, 0, "nothing written while it is typed")
            from.accepted()
            tryCompare(mock.changes, "length", 1)
            compare(mock.changes[0].field, "when")
            compare([mock.changes[0].start.slice(11), mock.changes[0].end.slice(11), mock.changes[0].all_day, mock.changes[0].at], ["10:00", "10:45", false, card.event.start])
            // Opened and closed with nothing changed: nothing asked.
            mock.changes = []
            pill(card, "eventWhen").clicked()
            wait(20)
            popup("eventStartTime").accepted()
            wait(20)
            compare(mock.changes.length, 0)
        }

        // A press on the time's pill, or the repeat's, while the editor is open closes it, the hours typed
        // asked once; the next one opens it again. On a phone as on a computer.
        function test_a_press_on_its_time_closes_the_editor_data() {
            return [{ tag: "a finger", finger: true }, { tag: "a mouse", finger: false }]
        }
        function test_a_press_on_its_time_closes_the_editor(row) {
            const card = open("garage").eventCard
            const time = pill(card, "eventWhen")
            const press = () => {
                if (!row.finger)
                    return mouseClick(time, 20, time.height / 2)
                const touch = touchEvent(time)
                touch.press(0, time, 20, time.height / 2).commit()
                wait(150)
                touch.release(0, time, 20, time.height / 2).commit()
            }
            mock.changes = []
            press()
            tryVerify(() => popup("eventStartTime") !== null && popup("eventStartTime").visible)
            const from = popup("eventStartTime")
            from.text = "10:00"
            from.textEdited()
            press()
            wait(150)
            verify(!from.visible, "closed, and not opened again")
            compare(mock.changes.map(c => c.start.slice(11)), ["10:00"])
            press()
            tryVerify(() => from.visible, 1000, "the next press opens it")
            from.accepted()
            tryVerify(() => !from.visible)
        }

        // An hour emptied or half typed as the editor closes: said, the half typed one by its own
        // words, and nothing asked; nothing said untouched, nor for a whole day.
        function test_an_hour_missing_is_said_as_the_editor_closes_data() {
            return [{ tag: "untouched", start: null, end: null, whole: false, said: "" },
                    { tag: "start emptied", start: "", end: null, whole: false, said: "dose-time-wrong" },
                    { tag: "end emptied", start: null, end: "", whole: false, said: "dose-time-wrong" },
                    { tag: "start half typed, end emptied", start: "29", end: "", whole: false, said: "29:" },
                    { tag: "start emptied, a whole day", start: "", end: null, whole: true, said: "" }]
        }
        function test_an_hour_missing_is_said_as_the_editor_closes(data) {
            const card = open("garage").eventCard
            pill(card, "eventWhen").clicked()
            wait(20)
            const from = popup("eventStartTime"), to = popup("eventEndTime")
            for (const [field, typed] of [[from, data.start], [to, data.end]]) {
                if (typed === null)
                    continue
                field.forceActiveFocus()
                field.clear()
                field.insert(0, typed)
                field.textEdited()
            }
            if (data.whole)
                popup("eventAllDay").checked = true
            mock.changes = []
            mock.status = ""
            from.accepted()
            wait(20)
            if (!data.whole)
                compare(mock.changes, [])
            if (data.said === "")
                compare(mock.status, "")
            else
                verify(mock.status.indexOf(data.said === "29:" ? "29:" : mock.text(data.said)) >= 0, mock.status)
        }

        function test_a_series_hours_ask_which_times() {
            const card = open("full").eventCard
            compare(pill(card, "eventRepeatPill").word, "Toutes les semaines")
            compare(pill(card, "eventState").word, "À confirmer")
            compare(pill(card, "eventWhen").endIcon, "notification-active", "another reminder than the usual")
            compare(pill(card, "eventGuestsPill").word, "Dominique Lefèvre +3")
            card.setTimes({ start: "2096-10-01T10:00", end: "2096-10-01T11:00", all_day: false })
            compare(mock.changes.length, 0, "asked first")
            const only = popup("whichOnlyThis")
            verify(only !== null)
            only.clicked()
            compare(mock.changes.length, 1)
            compare([mock.changes[0].field, mock.changes[0].only_this], ["when", true])
        }

        // A meeting someone else organizes: only your category, your reminder and what is yours
        // around it; the rest says why at a press.
        function test_a_meeting_of_someone_else() {
            const card = open("theirs").eventCard
            for (const name of ["eventAgenda", "eventWhen", "eventPlacePill", "eventGuestsPill"]) {
                verify(pill(card, name).readOnly, name)
                compare(pill(card, name).Accessible.description, "Fixé par Camille Renard, qui organise.")
            }
            verify(!pill(card, "eventCategory").readOnly, "your category")
            compare(pill(card, "eventGuestsPill").word, "Camille Renard +2", "you are not counted")
            verify(!card.titleWritable && !root.find(card, "eventNotes").writable && !root.find(card, "eventNotes").tickable, "its organizer's words")
            pill(card, "eventGuestsPill").clicked()
            wait(20)
            save("editor-guests")
            compare(popup("eventGuestsWhy").text, "Fixé par Camille Renard, qui organise.")
            verify(!popup("eventGuestsInvite").visible)
            card.setCategory("Musique", 0)
            compare(mock.changes, [{ key: "theirs", field: "categories", value: ["Musique"] }])
            verify(shown(card, "eventCardAccept") && shown(card, "eventCardDecline") && !shown(card, "eventCardDirections"))
            root.find(card, "eventCardAccept").clicked()
            compare(mock.calls, ["answer accepted"])
            wait(20)
            verify(root.find(card, "eventCardAnswer").text.indexOf("Accepté") === 0, "then what you answered")
        }

        // One you organize: its form, so that its guests are told once; nothing written before.
        function test_a_meeting_you_organize_opens_its_form() {
            const card = open("mine").eventCard
            verify(!pill(card, "eventWhen").readOnly)
            pill(card, "eventWhen").clicked()
            compare(mock.calls[0], "form mine")
            compare(mock.changes.length, 0)
            card.eventDialogClose()
        }

        function test_a_task_s_time() {
            const card = open("block").eventCard
            compare(pill(card, "eventAgenda").word, "Atelier")
            verify(pill(card, "eventAgenda").readOnly && !pill(card, "eventWhen").readOnly, "its hours move the block")
            verify(shown(card, "eventCardTask") && !shown(card, "eventCategory"))
            pill(card, "eventAgenda").clicked()
            wait(20)
            compare(popup("eventWhyLine").text, "C’est le temps d’une tâche.")
        }

        // « + »: what the event has not yet; a detail asked shows, its value is one order.
        function test_plus_adds_what_it_lacks() {
            const card = open("light").eventCard
            pill(card, "eventAddDetail").clicked()
            wait(20)
            save("editor-plus")
            for (const name of ["eventAdd:place", "eventAdd:guests", "eventAdd:repeat", "eventAdd:remind", "eventAdd:notes", "eventAdd:margins", "eventAdd:costs", "eventAdd:busy", "eventAdd:for-you"])
                verify(popup(name) !== null && popup(name).offered, name)
            // 16u: the time before and after is the event's own, « Préparation et rangement »;
            // getting there is a journey of its own (« Trajet »), never these margins.
            compare(popup("eventAdd:margins").text, "Préparation et rangement")
            verify(!root.find(card, "eventMarginsDetail").active)
            popup("eventAdd:margins").triggered()
            wait(20)
            verify(root.find(card, "eventMarginsDetail").active)
            root.find(card, "eventMargin:before").activated(4)
            compare(mock.changes, [{ key: "light", field: "edit", value: { margins: { before: 20, after: 0 } } }])
        }

        // « À faire avant »: a box says it done, the words open it.
        function test_what_to_do_before() {
            const card = open("garage").eventCard
            const box = root.find(card, "eventCardToDoBox")
            box.checked = true
            box.toggled()
            compare(mock.calls, ["g1 completed"])
        }

        // « À faire avant » (creation design §4): every task before it, its open steps under it;
        // × unties one as an order of the card, never deleting it; one field finds a task not
        // listed yet or makes one from the words typed; « + » offers the block while none is listed.
        // A time of a series ties its tasks by its own RECURRENCE-ID, which stays when the time is
        // moved, never one found from the start it shows (review 10 R10-13).
        function test_a_time_s_tasks_go_by_its_own_rid() {
            mock.events = Object.assign({}, mock.events, { garage: Object.assign({}, mock.events.garage, { rid: "20961028T150000Z", recurring: true }) })
            const card = open("garage").eventCard
            mock.changes = []
            card.beforeMade("Gonfler les pneus")
            card.beforeTie("g1", "Retrouver la carte grise", false)
            compare(mock.changes.map(c => c.field + " " + c.rid), ["before-new 20961028T150000Z", "before 20961028T150000Z"])
        }

        function test_several_tasks_before_it() {
            const card = open("garage").eventCard
            const rows = root.all(card, c => c.objectName === "eventCardToDoBefore" && c.visible)
            compare(rows.map(r => r.text), ["Retrouver la carte grise", "Vérifier la pression des pneus"])
            compare(root.all(card, c => c.objectName === "eventCardToDoStep" && c.visible).map(r => r.text), ["Chercher dans la boîte à gants", "Trouver le manomètre"], "its open steps under it")
            // A task only read (a list shared to read): its step's box off, no × (review 8 R8-9).
            compare(root.all(card, c => c.objectName === "eventCardToDoStepBox" && c.visible).map(b => b.enabled), [true, false])
            compare(root.all(card, c => c.objectName === "eventBeforeUntie" && c.visible).length, 1, "× on the task that can be untied alone")
            mock.changes = []
            root.find(card, "eventBeforeUntie").clicked()
            compare(mock.changes, [{ key: "garage", field: "before", task: "g1", tie: false, title: "Retrouver la carte grise", rid: "" }])
            const field = root.find(card, "eventBeforeField")
            verify(field !== null && field.visible, "its field under the tasks")
            field.text = "voiture"
            field.textEdited()
            compare(field.matches.map(m => m.title), ["Laver la voiture", "voiture"], "a task listed never offered again, nor one only read; « Créer » last")
            compare(mock.searchedExcept.split("\n").sort(), ["g1", "g2"], "those listed left out by the search itself (review 8 N6)")
            mock.changes = []
            field.take(field.matches[0])
            compare(mock.changes, [{ key: "garage", field: "before", task: "g3", tie: true, title: "Laver la voiture", rid: "" }])
            field.text = "Gonfler les pneus"
            field.textEdited()
            field.take(field.matches[field.matches.length - 1])
            compare(mock.changes[1], { key: "garage", field: "before-new", title: "Gonfler les pneus", rid: "" })
            pill(card, "eventAddDetail").clicked()
            wait(20)
            verify(!popup("eventAdd:before").offered, "listed already: the field is there")
            const light = open("light").eventCard
            verify(root.find(light, "eventBeforeField") === null || !root.find(light, "eventBeforeField").visible, "none before it: no field until asked")
            pill(light, "eventAddDetail").clicked()
            wait(20)
            verify(popup("eventAdd:before").offered)
            popup("eventAdd:before").triggered()
            wait(20)
            verify(root.find(light, "eventBeforeField").visible)
            verify(popup("agendaAddSteps") === null, "« Ajouter des étapes et une liste » gone")
        }

        // The loss of 16 December, for events: the notes written from what they were, an empty
        // field never saved unless emptied by hand; a tick shown at once; what was typed is
        // saved as the card goes elsewhere, and Back goes to reading first.
        function test_notes_written_in_place() {
            const host = open("garage")
            const card = host.eventCard
            const notes = root.find(card, "eventNotes")
            const edit = root.find(notes, "cardNotesEdit")
            verify(edit instanceof BareButton, "« Modifier les notes » has no frame")
            edit.clicked()
            wait(20)
            compare(notes.field.text, mock.lines, "the field shows the notes before anything is saved")
            save("editor-notes")
            card.leave()
            compare(mock.changes.length, 0, "nothing typed: nothing written")
            card.editing = true
            wait(20)
            notes.field.text = mock.lines + "\n- [ ] Contre-visite"
            mock.changes = []
            notes.field.select(notes.field.length - 6, notes.field.length)
            mouseClick(root.find(notes, "markdown-bold"))
            host.back()
            verify(!card.editing && host.open, "to reading first")
            compare(mock.changes, [{ key: "garage", field: "notes", value: mock.lines + "\n- [ ] Contre-**visite**", base: mock.lines, cleared: false }])
            // Emptied by hand: said so.
            mock.changes = []
            card.editing = true
            wait(20)
            notes.field.text = ""
            host.show({ kind: "event", srcKey: "light", srcStart: 4000003200 })
            compare(mock.changes.length, 1, "saved as the card goes to another event")
            compare([mock.changes[0].key, mock.changes[0].cleared], ["garage", true])
        }

        // While an order is on its way the card keeps what was asked, whatever is read; once it
        // ended, the event as its file says it.
        function test_what_was_asked_stays_until_written() {
            const card = open("full").eventCard
            mock.slow = true
            card.tick(2, "done")
            verify(card.event.notes.indexOf("- [x] Apporter") > 0, "ticked at once")
            compare(mock.changes, [{ key: "full", field: "check", line: 2, state: "done" }])
            mock.agendaChanged()
            verify(card.event.notes.indexOf("- [x] Apporter") > 0, "read meanwhile: kept")
            mock.eventWritten("full", "full", "refused")
            verify(card.event.notes.indexOf("- [x] Apporter") < 0, "refused: as its file says it")
        }

        // A new event (creation design §2, §8 row 6): its card, its title a field, every pill working;
        // what is set before the title is held, and Enter makes it with all of it in one order,
        // off the window's thread; then the card is the event's. Nothing reaches `changeEvent`.
        function newCard(asked) {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            host.startNewEvent(asked)
            tryVerify(() => host.eventCard !== null && host.eventCard.making && host.eventCard.newRead)
            waitForRendering(host)
            return host
        }

        function test_a_new_event_is_made_on_enter_with_everything_held() {
            const host = newCard({ day: "2096-10-01", hour: 14 })
            const card = host.eventCard
            compare(mock.newAsked[0].day, "2096-10-01")
            compare(mock.newAsked[0].hour, 14)
            const field = root.find(card, "cardTitleField")
            verify(field.visible, "its title a field")
            // (The stand-in window is not the active one: the focus it would give, asked.)
            tryVerify(() => field.focus, 5000, "the caret in it")
            compare(root.find(card, "cardTypeWord").text, "Nouvel événement")
            compare(pill(card, "eventAgenda").word, "Personnel")
            // Its pills: a category, another agenda, its tasks before it, a tie; all held.
            card.setCategory("Santé", 0)
            compare(pill(card, "eventCategory").word, "Santé", "shown at once")
            card.change({ field: "calendar", value: "local/Loisirs" }, { calendar: "Loisirs" })
            tryVerify(() => card.event.area === "leisure", 5000, "its new agenda's domain")
            compare(card.form.calendar, "local/Loisirs")
            card.add("before")
            wait(10)
            const before = root.find(card, "eventBeforeField")
            before.text = "voiture"
            before.textEdited()
            before.take(before.matches[0])
            before.text = "Acheter du pain"
            before.textEdited()
            before.take(before.matches[before.matches.length - 1])
            compare(root.all(card, c => c.objectName === "eventCardToDoBefore" && c.visible).map(r => r.text), ["Laver la voiture", "Acheter du pain"], "listed as they will be")
            verify(!root.all(card, c => c.objectName === "eventCardToDoBox" && c.visible)[1].enabled, "a task still to make has no box to tick")
            card.holdTie({ uri: "mid:devis@example.org", title: "Devis", kind: "mail" })
            compare(root.find(card, "thingTiesCount").children[0].text, "1", "« Liens » counts what is held")
            compare(mock.changes.length, 0, "nothing written before it is made")
            compare(mock.madeEvents.length, 0)
            field.text = "Analyse de sang"
            field.accepted()
            compare(mock.madeEvents.length, 1, "made once")
            const made = mock.madeEvents[0]
            compare(made.edit.title, "Analyse de sang")
            compare(made.edit.start, "2096-10-01T14:00")
            compare(made.calendar, "local/Loisirs")
            compare(made.orders.map(o => o.field), ["categories", "before", "before-new"])
            compare(made.orders[0].value, ["Santé"])
            compare(made.orders[1].task, "g3")
            compare(made.orders[2].title, "Acheter du pain")
            compare(made.ties, ["mid:devis@example.org"])
            tryVerify(() => host.ref !== null && host.ref.srcKey === "made", 5000, "the card goes on as the event's")
            verify(!card.making)
            tryVerify(() => card.event !== null && card.event.key === "made", 5000, "then the event's own card")
            compare(mock.changes.length, 0)
        }

        // A pill touched after Enter, while the event is on its way: sent as the made event's own
        // change, never dropped when the card reads the event (review 9 R9-9).
        function test_a_change_while_it_is_made_goes_to_the_event_made() {
            mock.madeEvents = []
            mock.changes = []
            const host = newCard({ day: "2096-10-01", hour: 10 })
            const card = host.eventCard
            const field = root.find(card, "cardTitleField")
            field.text = "Vaccin"
            field.accepted()
            compare(mock.madeEvents.length, 1, "asked")
            card.setCategory("Santé", 0)
            compare(pill(card, "eventCategory").word, "Santé", "shown at once")
            compare(mock.madeEvents[0].orders.length, 0, "not in the make already asked")
            tryVerify(() => host.ref !== null && host.ref.srcKey === "made", 5000, "made")
            tryVerify(() => mock.changes.some(c => c.key === "made" && c.field === "categories"), 2000, "sent to the event made")
            compare(mock.changes.filter(c => c.field === "categories")[0].value, ["Santé"])
        }

        // Put away on a phone with a title typed and no Enter: made at once, once (review 9 N9-b);
        // with nothing typed, nothing.
        function test_put_away_with_a_title_typed_makes_it() {
            mock.madeEvents = []
            let host = newCard({ day: "2096-10-01", hour: 11 })
            host.eventCard.goneAway()
            compare(mock.madeEvents.length, 0, "nothing typed: nothing made")
            host = newCard({ day: "2096-10-01", hour: 11 })
            root.find(host.eventCard, "cardTitleField").text = "Pharmacie"
            host.eventCard.goneAway()
            host.eventCard.goneAway()
            compare(mock.madeEvents.length, 1, "made once")
            compare(mock.madeEvents[0].edit.title, "Pharmacie")
            tryVerify(() => host.ref !== null && host.ref.srcKey === "made", 5000, "the card is the event's")
        }

        // Times given whole (a drag over hours) are asked as they are; a time changed before the
        // title goes into its form, its pill read again.
        function test_a_drag_presets_its_hours() {
            const host = newCard({ day: "2096-10-01", start: "2096-10-01T14:30", end: "2096-10-01T15:15", all_day: false })
            const card = host.eventCard
            compare([mock.newAsked[0].start, mock.newAsked[0].end].join(" "), "2096-10-01T14:30 2096-10-01T15:15")
            compare(card.form.edit.start, "2096-10-01T14:30")
            compare(pill(card, "eventWhen").word, "14:30 – 15:15")
            card.setTimes({ start: "2096-10-01T16:00", end: "2096-10-01T17:00", all_day: false })
            compare(card.form.edit.end, "2096-10-01T17:00", "kept in its form")
            tryCompare(pill(card, "eventWhen"), "word", "16:00 – 17:00")
            compare(mock.changes.length, 0)
        }

        // ✕ with nothing typed makes nothing; left with a title typed, it is made, once.
        function test_closed_with_nothing_typed_makes_nothing() {
            let host = newCard({})
            host.close()
            wait(20)
            compare(mock.madeEvents.length, 0, "nothing typed: nothing made")
            host = newCard({})
            const field = root.find(host.eventCard, "cardTitleField")
            field.text = "Marché de Noël"
            host.close()
            compare(mock.madeEvents.length, 1, "closed with a title: made")
            compare(mock.madeEvents[0].edit.title, "Marché de Noël")
            wait(20)
            verify(host.ref === null, "the card stays closed once it is made")
        }

        // Enter before the new event's form was read (a fast hand on the phone): made once it is,
        // never dropped in silence (review 9 N9-a).
        function test_enter_before_the_form_is_read_makes_it_once_read() {
            mock.madeEvents = []
            const host = createTemporaryObject(hostComponent, win.contentItem)
            host.startNewEvent({})
            tryVerify(() => host.eventCard !== null && host.eventCard.making)
            const card = host.eventCard
            verify(!card.newRead, "its form still being read")
            card.typedTitle = "Atelier"
            card.makeNow()
            compare(mock.madeEvents.length, 0, "not before it is read")
            tryVerify(() => mock.madeEvents.length === 1, 2000, "made once read")
            compare(mock.madeEvents[0].edit.title, "Atelier")
        }

        // A title typed, the field left, then opened again and emptied: closing makes nothing
        // (review 9 R9-3; before, the title typed first made the event).
        function test_a_title_typed_then_cleared_makes_nothing() {
            const host = newCard({})
            const card = host.eventCard
            const field = root.find(card, "cardTitleField")
            field.text = "Dentiste"
            card.endTitle()
            compare(card.typedTitle, "Dentiste")
            card.writeTitle()
            field.text = ""
            card.endTitle()
            compare(card.typedTitle, "", "the title forgotten")
            mock.madeEvents = []
            host.close()
            wait(20)
            compare(mock.madeEvents.length, 0, "nothing made")
        }

        // Not made (its agenda gone): said, the card stays with what was typed, and Enter tries again.
        function test_a_new_event_not_made_keeps_its_card() {
            const host = newCard({})
            const card = host.eventCard
            mock.makeProblem = "Aucun agenda ne peut recevoir cet événement."
            root.find(card, "cardTitleField").text = "Atelier"
            card.endTitle()
            card.makeNow()
            tryCompare(mock, "status", "Aucun agenda ne peut recevoir cet événement.")
            verify(card.making && card.typedTitle === "Atelier", "kept")
            mock.makeProblem = ""
            card.makeNow()
            compare(mock.madeEvents.length, 2, "asked again")
            tryVerify(() => host.ref !== null && host.ref.srcKey === "made", 5000, "the card goes on as the event's")
        }

        // « Invités… » on a new event: the form over the window, given what was typed and held;
        // nothing made by the card, which closes with the form.
        function test_guests_hand_the_fields_to_the_form() {
            const host = newCard({ day: "2096-10-01", hour: 9 })
            const card = host.eventCard
            root.find(card, "cardTitleField").text = "Repas de Noël"
            card.edits({ location: "Rue Blanche" }, { location: "Rue Blanche" })
            card.holdTie({ uri: "sioul:note/menu.md", title: "Menu", kind: "note" })
            card.edit()
            const form = card.eventFormNow()
            verify(form !== null && form.visible, "the form opened")
            const typed = form.form()
            compare([typed.title, typed.location, typed.start].join(" | "), "Repas de Noël | Rue Blanche | 2096-10-01T09:00")
            compare(typed.links, ["sioul:note/menu.md"])
            form.close()
            tryVerify(() => host.ref === null, 5000, "the card closes with the form")
            compare(mock.madeEvents.length, 0, "the form saves it, never the card")
        }

        // Gone to another agenda: the card follows its new file.
        function test_the_card_follows_the_event_to_another_agenda() {
            const host = open("light")
            mock.slow = true
            host.eventCard.change({ field: "calendar", value: "local/Loisirs" }, { calendar: "Loisirs" })
            mock.events = Object.assign({}, mock.events, { moved: mock.made("moved", { summary: "Marché", calendar: "Loisirs", when: "", when_pill: "" }) })
            mock.eventWritten("light", "moved", "")
            compare(host.ref.srcKey, "moved")
            compare(pill(host.eventCard, "eventAgenda").word, "Loisirs")
        }
    }
}
