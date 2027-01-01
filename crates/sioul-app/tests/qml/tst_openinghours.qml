// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An office's opening hours in the window (OpeningHours.qml,
// OpeningHoursForm.qml, OpeningHoursLookup.qml) and the map's search
// service's setting (SettingRow.qml), on a stand-in for Sioul that answers
// through calls, as the backend does, and as late, empty or odd as it can,
// never kinder than the program: it reads hours as the core does for what
// the tests type (a rule it cannot count leaves the whole value uncounted;
// ";" in a day is a new rule), and speaks French words when asked to. The
// section shows nothing before the card is read, then what is true now and
// the hours; a card that is not an office's offers no lookup but the link
// that says it is one; two quick presses of "Call back…" make one task; the
// lookup sends only the words shown, once per press, ignores an answer for
// another card or an earlier press, says who is asked and when nobody can
// be; the form fills its week from the short form and makes the short form
// from its days, keeps a day it cannot count in its field, and Save reads
// the day typed last even when its press does not take the focus; the
// public holidays' tick follows 24/7. Everything within the edge at 412
// points, and in a 372-point column in French with a long name; beside a
// card's numbers in that column, read at once or answered after, in English
// and in French, its buttons on one row or two, the frame holds them and the
// section its frame (the card itself on a phone: tst_contactcard.qml). The
// rules themselves are the core's (opening.rs, hourslookup.rs). Fiction
// only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 1200
    height: 1600

    // The window's card host (CardHost.qml), as far as a section put away leaves it its acts.
    readonly property QtObject cardHost: QtObject {
        property var left: []
        function actsLeft(tokens) {
            left = left.concat(tokens)
        }
    }

    Theme {
        id: testTheme
    }

    // An invented town hall's section, as `contactHours` writes it.
    readonly property var hall: ({
        name: "Example town hall", card: "org", read_only: false, mark: false,
        open: { value: "Mo-Fr 09:00-12:00,14:00-17:00; PH off", short: "mo-fr 09:00-12:00, 14:00-17:00", lines: ["Monday to Friday: 9:00–12:00, 14:00–17:00"], holidays_off: true, unread: false, doubt: "", rest: [], source: "Typed by you on 20 November 2026", stale: false, now: "Open until 12:00" },
        phone: null, note: "Closed in August", numbers: ["01 23 45 67 89"],
        asked: { name: "Example town hall", place: "99999 Exempleville", france: true },
        sources: "the directory and OpenStreetMap", map: "", map_name: "OpenStreetMap", holidays_known: true, offline: false
    })

    // The French words of the section, as the program's are, for the narrow column (fr/sioul.ftl).
    readonly property var french: ({
        "hours-title": "Horaires d’ouverture",
        "hours-none": "Pas encore d’horaires d’ouverture sur cette fiche.",
        "hours-add": "Ajouter des horaires d’ouverture",
        "hours-change": "Modifier",
        "hours-look-up": "Les chercher…",
        "hours-call-back": "Rappeler…",
        "hours-mark-office": "C’est un bureau, une boutique ou un cabinet",
        "hours-mark-why": "Sioul ne cherche des horaires que pour un bureau, une boutique ou un cabinet : le nom d’une personne n’est jamais envoyé nulle part.",
        "hours-holidays": "Fermé les jours fériés.",
        "hours-holidays-unknown": "Fermé les jours fériés, mais Sioul n’en connaît encore aucun : abonnez-vous à leur agenda dans Paramètres ▸ Heures, sous Vacances et jours fériés.",
        "hours-phone-title": "Au téléphone",
        "hours-read-only": "Le carnet de cette fiche ne peut qu’être lu : ses horaires ne peuvent pas y être écrits ici."
    })

    QtObject {
        id: mock

        signal contactsChanged
        signal hoursFound(string key, string found)
        signal answered(string key, string answer)
        // An act of the forms' thread answered (`thing_written`), by its token.
        signal thingWritten(string token, string answer)

        // The status line (an act's problem, once its card or lookup moved on).
        property string status: ""

        // What the next ask of `contact-hours` answers: "" while the card is not read yet (said "null").
        property string section: ""
        // The asks made (`ask`), and the old synchronous reader's calls, never to be made.
        property var asks: []
        property int readsHere: 0
        property bool frenchWords: false
        property bool englishWords: false
        property var asked: []
        property var picked: []
        property var added: []
        property var saved: []
        property int calls: 0
        property int marks: 0

        function text(key) { return mock.frenchWords && root.french[key] !== undefined ? root.french[key] : mock.englishWords && root.english[key] !== undefined ? root.english[key] : key }
        function textWith(key, name, value) { return mock.text(key) + ":" + name + "=" + value }
        function textArgs(key, args) { return key + ":" + args }
        function contactHours(key) { mock.readsHere++; return mock.section }
        // The section as `offices::contact_hours` writes it, asked off the window's thread and
        // said by `answered`, here at once; "null" for a card not read or gone.
        function ask(kind, json) {
            mock.asks = mock.asks.concat([kind + " " + json])
            if (kind !== "contact-hours")
                return ""
            const answer = mock.section !== "" ? mock.section : "null"
            mock.answered(kind + " " + json, answer)
            return answer
        }
        function lookUpHours(key, asked) { mock.asked = mock.asked.concat([asked]) }
        // An office's hours' acts, made by the forms' thread (`hoursAct` → `offices::act`): each
        // {token, act, args} recorded, then answered a moment later as `offices::act` answers
        // ({kind "hours", act, key} and what the act gives); held (`holdActs`), answered by the
        // test (`answerAct`).
        property var acts: []
        property bool holdActs: false
        function hoursAct(token, act, json) {
            const args = JSON.parse(json)
            mock.acts = mock.acts.concat([{ token: token, act: act, args: args }])
            if (act === "call-back")
                mock.calls++
            else if (act === "mark")
                mock.marks++
            else if (act === "pick")
                mock.picked = mock.picked.concat([JSON.stringify(args.found)])
            else if (act === "add")
                mock.added = mock.added.concat([args.what + "=" + args.value])
            else if (act === "save")
                mock.saved = mock.saved.concat([JSON.stringify(args.typed)])
            if (mock.holdActs)
                return
            const answer = mock.actAnswer(act)
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(Object.assign({ kind: "hours", act: act, key: args.key }, answer))))
        }
        function actAnswer(act) {
            return act === "call-back" ? { uid: "call-" + mock.calls } : act === "pick" ? { ok: true, changed: true, ticked: 0, offers: { phone: "+33 1 98 76 54 32", address: "" } } : act === "save" ? { ok: true, changed: true, ticked: 0 } : { ok: true }
        }
        function answerAct(at, answer) {
            const asked = mock.acts[at]
            mock.thingWritten(asked.token, JSON.stringify(Object.assign({ kind: "hours", act: asked.act, key: asked.args.key }, answer || mock.actAnswer(asked.act))))
        }

        // As the core reads them, for what these tests type: days (English or French
        // two letters, a range), then hours ("9-12", "09:00-12:00", "9h"), going
        // forward in a day; "PH off"; "24/7". A rule it cannot count leaves the whole
        // value uncounted, kept whole in `rest`.
        function readHours(text) {
            const keys = { mo: 0, tu: 1, we: 2, th: 3, fr: 4, sa: 5, su: 6, lu: 0, ma: 1, me: 2, je: 3, ve: 4, di: 6 }
            const time = t => {
                const m = /^(\d{1,2})(?:[:h](\d{2}))?h?$/.exec(t.trim())
                if (!m || Number(m[1]) > 24 || (m[2] && Number(m[2]) > 59))
                    return null
                return (m[1].length === 1 ? "0" : "") + m[1] + ":" + (m[2] || "00")
            }
            const week = [[], [], [], [], [], [], []]
            const none = { written: "", short: "", lines: [], days: ["", "", "", "", "", "", ""], rest: text.trim() === "" ? [] : [text.trim()], holidays_off: true, holidays_said: false, doubt: "" }
            let said = false
            let open = false
            for (const raw of text.split(";")) {
                const rule = raw.trim()
                if (rule === "")
                    continue
                if (/^ph (off|closed)$/i.test(rule)) {
                    said = true
                    continue
                }
                if (rule === "24/7") {
                    for (let d = 0; d < 7; d++)
                        week[d] = ["00:00-24:00"]
                    said = true
                    open = true
                    continue
                }
                const space = rule.indexOf(" ")
                if (space < 0)
                    return JSON.stringify(none)
                const daysWord = rule.slice(0, space).toLowerCase()
                const span = daysWord.split("-")
                const from = keys[span[0]]
                const to = keys[span[span.length - 1]]
                if (from === undefined || to === undefined || span.length > 2)
                    return JSON.stringify(none)
                const ranges = []
                let last = ""
                for (const part of rule.slice(space + 1).split(",")) {
                    const ends = part.trim().split("-")
                    const start = ends.length === 2 ? time(ends[0]) : null
                    const end = ends.length === 2 ? time(ends[1]) : null
                    if (start === null || end === null || start >= end || start < last)
                        return JSON.stringify(none)
                    ranges.push(start + "-" + end)
                    last = end
                }
                for (let d = from; ; d = (d + 1) % 7) {
                    week[d] = ranges.slice()
                    if (d === to)
                        break
                }
            }
            if (week.every(d => d.length === 0))
                return JSON.stringify(none)
            const days = week.map(d => d.join(", "))
            const names = ["mo", "tu", "we", "th", "fr", "sa", "su"]
            const parts = []
            for (let d = 0; d < 7; d++) {
                if (days[d] === "")
                    continue
                let e = d
                while (e + 1 < 7 && days[e + 1] === days[d])
                    e++
                parts.push((e === d ? names[d] : names[d] + "-" + names[e]) + " " + days[d])
                d = e
            }
            return JSON.stringify({ written: parts.join("; "), short: parts.join("; "), lines: parts, days: days, rest: [], holidays_off: !open, holidays_said: said, doubt: "" })
        }
    }

    Component {
        id: sectionComponent

        OpeningHours {
            sioul: mock
            theme: testTheme
            window: root
            key: "/books/hall.vcf"
        }
    }

    Component {
        id: lookupComponent

        OpeningHoursLookup {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: formComponent

        OpeningHoursForm {
            sioul: mock
            theme: testTheme
        }
    }

    // A narrow column, as a phone's card is: the section inside it.
    Component {
        id: columnComponent

        Column {
            width: 372

            // Under More, as on a card that is not an office's: 12 points in.
            OpeningHours {
                x: 12
                width: parent.width - 12
                sioul: mock
                theme: testTheme
                window: root
                key: "/books/hall.vcf"
            }
        }
    }

    // The words of the section's buttons, as the program's are (en/sioul.ftl), for the frame's measure.
    readonly property var english: ({
        "hours-title": "Opening hours",
        "hours-change": "Change",
        "hours-look-up": "Look them up…",
        "hours-call-back": "Call back…",
        "hours-phone-title": "By phone",
        "hours-holidays": "Closed on public holidays."
    })

    // As a card places it beside its numbers (ContactsPage.qml): in a Loader that fills a
    // phone's column, the card's next row under it.
    Component {
        id: placedComponent

        ColumnLayout {
            readonly property alias loader: placed
            readonly property alias next: next

            width: 372
            spacing: 10

            Loader {
                id: placed

                Layout.fillWidth: true

                sourceComponent: Component {
                    OpeningHours {
                        sioul: mock
                        theme: testTheme
                        window: root
                        key: "/books/hall.vcf"
                    }
                }
            }
            Button {
                id: next

                text: "next"
            }
        }
    }

    // Every item under `item` that passes `test`, a popup's content and a scroll view's included.
    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        for (let i = 0; i < (item.children || []).length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0) {
            if (test(item.contentItem))
                out.push(item.contentItem)
            root.all(item.contentItem, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name)[0]
    }

    // Every visible item within `width` of `within`.
    function inside(within, width) {
        for (const item of root.all(within, c => c.visible && c.width > 0 && c.text !== undefined)) {
            const x = item.mapToItem(within, 0, 0).x
            if (x < -1 || x + item.width > width + 1)
                return item.text + " at " + x + " + " + item.width
        }
        return ""
    }

    TestCase {
        id: test

        name: "OpeningHours"
        when: windowShown

        function init() {
            mock.section = ""
            mock.frenchWords = false
            mock.englishWords = false
            mock.asked = []
            mock.picked = []
            mock.added = []
            mock.saved = []
            mock.calls = 0
            mock.marks = 0
            mock.acts = []
            mock.holdActs = false
            mock.status = ""
            mock.asks = []
            mock.readsHere = 0
        }

        // Typed as a person types: the field given the focus, then each key.
        function type(field, text) {
            mouseClick(field)
            field.selectAll()
            keyClick(Qt.Key_Delete)
            for (const c of text)
                keyClick(c)
        }

        // The card's section is asked off the window's thread (`contact-hours`, by its key), at open
        // and at each change of the contacts; an answer for another card is never taken, a later one
        // for this card replaces what shows, a card gone shows nothing; nothing is read on the
        // window's thread (implementer 68's note).
        function test_the_section_is_asked_off_the_window_s_thread() {
            const section = createTemporaryObject(sectionComponent, root, { width: 600 })
            const key = "contact-hours " + JSON.stringify({ key: "/books/hall.vcf" })
            verify(mock.asks.indexOf(key) >= 0, "asked as it opens: " + mock.asks.join(", "))
            compare(section.shown, null)
            mock.section = JSON.stringify(root.hall)
            const before = mock.asks.length
            mock.contactsChanged()
            verify(mock.asks.length > before, "asked again when the contacts change")
            compare(root.named(section, "openingHoursNote").text, "Closed in August")
            mock.answered("contact-hours " + JSON.stringify({ key: "/books/other.vcf" }), JSON.stringify(Object.assign({}, root.hall, { note: "Another card" })))
            compare(section.shown.note, "Closed in August", "another card's answer")
            mock.answered(key, JSON.stringify(Object.assign({}, root.hall, { note: "Closed on Fridays" })))
            compare(root.named(section, "openingHoursNote").text, "Closed on Fridays", "a later answer for this card")
            mock.answered(key, "null")
            compare(section.shown, null, "the card gone")
            compare(mock.readsHere, 0, "nothing read on the window's thread")
        }

        // Before the card is read, nothing; once the contacts change, its hours and what is true now.
        function test_the_section_reads_the_card_when_it_changes() {
            for (const width of [1000, 412]) {
                init()
                const section = createTemporaryObject(sectionComponent, root, { width: width })
                waitForRendering(section)
                compare(section.shown, null, "the backend has not answered")
                verify(!root.named(section, "openingHoursChange").visible)
                mock.section = JSON.stringify(root.hall)
                mock.contactsChanged()
                waitForRendering(section)
                compare(root.named(section, "openingHoursNow").text, "Open until 12:00")
                compare(root.named(section, "openingHoursNote").text, "Closed in August")
                verify(root.named(section, "openingHoursLookUp").visible && root.named(section, "openingHoursChange").visible && root.named(section, "openingHoursCallBack").visible)
                verify(!root.named(section, "openingHoursMark").visible, "an office's card says it is one")
                compare(root.inside(section, width), "", "within " + width)
                // Call back: one press, the task made by the backend; a second press at once makes nothing.
                let answer = null
                section.calledBack.connect(a => answer = a)
                mouseClick(root.named(section, "openingHoursCallBack"))
                mouseClick(root.named(section, "openingHoursCallBack"))
                compare(mock.calls, 1, "two quick presses: one task")
                tryVerify(() => answer !== null, 2000, "answered by the forms' thread")
                compare(answer.uid, "call-1")
            }
        }

        // Hours from the State's directory (15 December 2026): both their dates in the source line, its
        // page and the office's site beside it; another source's hours under them, followed with one
        // press as a lookup's pick; several offices offered quietly, one press each. Within a phone's
        // 412 points, nothing past the edge; a card with none of these shows none of them.
        function test_the_directory_s_hours_say_their_source_and_links() {
            const section = createTemporaryObject(sectionComponent, root, { width: 412 })
            const directory = Object.assign({}, root.hall.open, { source: "State's directory (Service-Public.gouv.fr / DILA): changed there on 5 August 2025, checked by Sioul on 14 December 2026", page: "https://lannuaire.service-public.gouv.fr/example/ex-1", site: "https://mairie.example.org" })
            const typed = Object.assign({}, root.hall.open, { page: "", site: "" })
            const other = { view: Object.assign({}, directory, { lines: ["Monday: 9:00–12:00"] }), follow: { source: "service-public.gouv.fr", name: "Example town hall", hours: "Mo 09:00-12:00; PH off", reference: "ex-1", updated: "2025-08-05" } }
            mock.section = JSON.stringify(Object.assign({}, root.hall, { open: directory, other: null, choices: [] }))
            section.reload()
            waitForRendering(section)
            verify(root.named(section, "openingHoursSource").text.indexOf("5 August 2025") >= 0)
            verify(root.named(section, "openingHoursPage").visible && root.named(section, "openingHoursSite").visible)
            verify(!root.named(section, "openingHoursOther").visible && !root.named(section, "openingHoursChoices").visible)
            compare(root.inside(section, 412), "", "within a phone's width")
            // Hours typed, the directory's beside them: shown, and followed with one press.
            mock.section = JSON.stringify(Object.assign({}, root.hall, { open: typed, other: other, choices: [] }))
            section.reload()
            waitForRendering(section)
            verify(!root.named(section, "openingHoursPage").visible, "typed hours have no page")
            verify(root.named(section, "openingHoursOther").visible)
            verify(root.named(section, "openingHoursOtherLine").text.indexOf("Monday: 9:00–12:00") >= 0)
            mouseClick(root.named(section, "openingHoursFollowOther"))
            compare(mock.picked.length, 1)
            compare(JSON.parse(mock.picked[0]).reference, "ex-1")
            compare(root.inside(section, 412), "", "within a phone's width")
            // Several offices: the choice, one press each, no notice.
            const choices = [{ name: "Mairie annexe Nord", lines: ["Monday: 9:00–12:00"], reference: "n-1" }, { name: "Mairie annexe Sud", lines: [], reference: "s-1" }]
            mock.section = JSON.stringify(Object.assign({}, root.hall, { open: null, note: "", other: null, choices: choices }))
            section.reload()
            waitForRendering(section)
            verify(root.named(section, "openingHoursChoices").visible)
            mouseClick(root.named(section, "openingHoursChoice1"))
            compare(JSON.parse(mock.picked[1]).reference, "s-1")
            compare(root.inside(section, 412), "", "within a phone's width")
            // A card that can only be read: no choice offered, nothing followed.
            mock.section = JSON.stringify(Object.assign({}, root.hall, { read_only: true, open: typed, other: other, choices: choices }))
            section.reload()
            verify(!root.named(section, "openingHoursChoices").visible && !root.named(section, "openingHoursFollowOther").visible)
        }

        // A card that is not an office's: no lookup, the one link that says it is one. A card only
        // read: neither changed nor looked up. With no calendar of public holidays, said where to add one.
        function test_what_a_card_does_not_offer() {
            const section = createTemporaryObject(sectionComponent, root, { width: 600 })
            mock.section = JSON.stringify(Object.assign({}, root.hall, { card: "", open: null, note: "", asked: null, mark: true }))
            section.reload()
            waitForRendering(section)
            verify(!root.named(section, "openingHoursLookUp").visible, "a person's name is never sent")
            verify(root.named(section, "openingHoursChange").visible)
            const mark = root.named(section, "openingHoursMark")
            verify(mark.visible)
            // Why no lookup: in the link's tooltip, no help sentence on the card (no help text on cards).
            compare(mark.Accessible.description, mock.text("hours-mark-why"))
            compare(root.all(section, c => c.visible && c.text === mark.Accessible.description).length, 0, "no sentence of its own")
            let answer = null
            section.marked.connect(a => answer = a)
            mouseClick(mark)
            compare(mock.marks, 1)
            tryVerify(() => answer !== null && answer.ok === true, 2000, "answered by the forms' thread")
            mock.section = JSON.stringify(Object.assign({}, root.hall, { read_only: true }))
            section.reload()
            verify(!root.named(section, "openingHoursLookUp").visible && !root.named(section, "openingHoursChange").visible && !root.named(section, "openingHoursMark").visible)
            // A card with no hours yet offers to add them, with no sentence saying it has none.
            mock.section = JSON.stringify(Object.assign({}, root.hall, { open: null, note: "" }))
            section.reload()
            compare(root.all(section, c => c.visible && c.text === mock.text("hours-none")).length, 0, "no empty field said")
            compare(root.named(section, "openingHoursChange").text, "hours-add")
            // No calendar of public holidays: said, and where to add one.
            mock.section = JSON.stringify(Object.assign({}, root.hall, { holidays_known: false }))
            section.reload()
            verify(root.all(section, c => c.visible && c.text === "hours-holidays-unknown").length === 1)
            // The card gone: nothing.
            mock.section = ""
            section.reload()
            compare(section.shown, null)
        }

        // On a phone, in French, with a long name: the section within a 372-point column (review 9).
        function test_the_section_fits_a_phone_in_french() {
            mock.frenchWords = true
            const column = createTemporaryObject(columnComponent, root, {})
            const section = column.children[0]
            // The section's words in a larger font than the stand-in's default, as a phone's may be.
            for (const label of root.all(section, c => c.font !== undefined && c.font.pixelSize !== undefined && c.font.pixelSize > 0 && c.font.pixelSize < 17))
                label.font.pixelSize = 17
            const long = "Mairie annexe d’Exempleville-sur-Exemple, accueil des démarches"
            mock.section = JSON.stringify(Object.assign({}, root.hall, { name: long, card: "", open: null, note: "", asked: null, mark: true, holidays_known: false }))
            section.reload()
            waitForRendering(column)
            verify(section.x + section.width <= 372)
            compare(root.inside(column, 372), "", "nothing past the column's edge")
            const mark = root.named(section, "openingHoursMark")
            verify(mark.visible && mark.mapToItem(column, 0, 0).x + mark.width <= 372, "the link within the column: " + mark.width)
            mock.section = JSON.stringify(Object.assign({}, root.hall, { name: long, holidays_known: false }))
            section.reload()
            waitForRendering(column)
            compare(root.inside(column, 372), "")
        }

        // Beside a card's numbers on a phone (the card's Loader in its column), read when the section
        // is made or answered after, as the backend may: in English and in French, its buttons on one
        // row or wrapped to two (a phone's larger words), its last row of buttons lies within its
        // frame, the section holds its frame, and the card's next row starts under it.
        function test_the_frame_holds_its_buttons_on_a_phone() {
            // The health cover's card of the pictures: open now, by phone, a free line.
            const office = Object.assign({}, root.hall, {
                phone: Object.assign({}, root.hall.open, { value: "Mo-Th 09:00-12:00; PH off", lines: ["Monday to Thursday: 9:00–12:00"], now: "Closed: opens Monday at 9:00" }),
                note: "Closed between Christmas and New Year."
            })
            const runs = []
            for (const words of ["en", "fr"]) {
                for (const late of [false, true]) {
                    for (const size of [0, 22])
                        runs.push({ words: words, late: late, size: size })
                }
            }
            for (const run of runs) {
                const words = run.words
                const late = run.late
                const size = run.size
                init()
                mock.englishWords = words === "en"
                mock.frenchWords = words === "fr"
                mock.section = late ? "" : JSON.stringify(office)
                const column = createTemporaryObject(placedComponent, root, {})
                const section = column.loader.item
                const buttons = ["openingHoursLookUp", "openingHoursChange", "openingHoursCallBack"].map(n => root.named(section, n))
                if (size > 0) {
                    for (const button of buttons)
                        button.font.pixelSize = size
                }
                waitForRendering(column)
                if (late) {
                    compare(section.shown, null, "not answered yet")
                    mock.section = JSON.stringify(office)
                    mock.contactsChanged()
                }
                waitForRendering(column)
                const said = words + (late ? ", answered after" : ", answered at once") + (size > 0 ? ", words of " + size : "")
                let frame = section.body.parent
                while (frame && frame.availableWidth === undefined)
                    frame = frame.parent
                verify(frame, "the section's frame")
                verify(buttons.every(b => b.visible), said)
                if (size > 0)
                    verify(buttons[2].y > buttons[0].y, said + ": the row wraps, as on a phone")
                for (const button of buttons) {
                    const bottom = button.mapToItem(frame, 0, button.height).y
                    verify(bottom <= frame.height - frame.bottomPadding + 0.5, said + ": " + button.text + " ends at " + bottom + " in a frame of " + frame.height)
                    verify(button.mapToItem(section.body, 0, button.height).y <= section.body.height + 0.5, said + ": " + button.text + " within the frame's column")
                }
                const frameEnd = frame.mapToItem(section, 0, frame.height).y
                verify(frameEnd <= section.height + 0.5, said + ": the section of " + section.height + " holds its frame, ending at " + frameEnd)
                verify(column.next.y >= column.loader.y + frameEnd - 0.5, said + ": the card's next row at " + column.next.y + ", under the frame's end at " + (column.loader.y + frameEnd))
                compare(root.inside(column, 372), "", said + ": nothing past the column's edge")
            }
        }

        // The words shown are what is sent, once per press; an answer for another card or an earlier
        // press says nothing; nothing found is said.
        function test_a_lookup_sends_what_it_shows_and_waits() {
            for (const width of [1000, 412]) {
                init()
                const holder = createTemporaryObject(lookupComponent, root, {})
                holder.begin("/books/hall.vcf", root.hall)
                holder.width = width
                tryVerify(() => holder.opened && holder.contentItem.width <= width, 2000)
                waitForRendering(holder.contentItem)
                const words = root.named(holder.contentItem, "openingHoursLookupWords")
                compare(words.text, "Example town hall")
                compare(mock.asked.length, 0, "nothing sent before the press")
                type(words, "Mairie de Exempleville")
                mouseClick(root.named(holder.footer, "openingHoursLookupGo"))
                compare(mock.asked.length, 1)
                const sent = JSON.parse(mock.asked[0])
                compare([sent.name, sent.place, sent.france], ["Mairie de Exempleville", "99999 Exempleville", true])
                compare(sent.reference, "", "no place of the map's: asked by its words")
                // Another card's answer, late: ignored; an earlier press's too.
                mock.hoursFound("/books/other.vcf", JSON.stringify({ press: sent.press, found: [{ name: "Elsewhere" }], failed: [] }))
                mock.hoursFound("/books/hall.vcf", JSON.stringify({ press: sent.press - 1, found: [{ name: "Earlier" }], failed: [] }))
                compare(holder.step, "asking")
                // Nothing found, one source away: both said, nothing to pick.
                mock.hoursFound("/books/hall.vcf", JSON.stringify({ press: sent.press, found: [], failed: ["OpenStreetMap did not answer"] }))
                compare(holder.step, "answered")
                verify(root.named(holder.contentItem, "openingHoursLookupNone").visible)
                compare(root.named(holder.contentItem, "openingHoursLookupPick0"), undefined)
                // A second answer after it: ignored, the list stays.
                mock.hoursFound("/books/hall.vcf", JSON.stringify({ press: sent.press, found: [{ name: "Late" }], failed: [] }))
                compare(holder.found.length, 0)
                holder.close()
            }
        }

        // A place made from the map (places §4): « Les chercher à nouveau… », asked by its reference alone.
        function test_a_place_from_the_map_is_asked_again_by_its_reference() {
            init()
            const bakery = Object.assign({}, root.hall, { reference: "W125551910" })
            mock.section = JSON.stringify(bakery)
            const section = createTemporaryObject(sectionComponent, root, { width: 1000 })
            mock.contactsChanged()
            waitForRendering(section)
            compare(root.named(section, "openingHoursLookUp").text, mock.text("hours-look-up-again"))
            const holder = createTemporaryObject(lookupComponent, root, {})
            holder.begin("/books/hall.vcf", bakery)
            holder.width = 1000
            tryVerify(() => holder.opened, 2000)
            waitForRendering(holder.contentItem)
            holder.ask()
            compare(mock.asked.length, 1)
            compare(JSON.parse(mock.asked[0]).reference, "W125551910")
            holder.close()
        }

        // Who is asked, as it is: the map set to None, the directory alone; nobody, Look up off.
        function test_the_lookup_says_who_is_asked() {
            const holder = createTemporaryObject(lookupComponent, root, {})
            holder.begin("/books/hall.vcf", Object.assign({}, root.hall, { sources: "the directory", map: "off" }))
            tryVerify(() => holder.opened, 2000)
            compare(root.named(holder.contentItem, "openingHoursLookupSends").text, "hours-lookup-sends-directory:sources=the directory")
            verify(root.named(holder.contentItem, "openingHoursLookupMapStopped").visible)
            holder.close()
            holder.begin("/books/hall.vcf", Object.assign({}, root.hall, { sources: "", map: "waiting" }))
            tryVerify(() => holder.opened, 2000)
            compare(root.named(holder.contentItem, "openingHoursLookupSends").text, "hours-lookup-nobody")
            verify(!root.named(holder.footer, "openingHoursLookupGo").enabled)
            holder.ask()
            compare(mock.asked.length, 0, "nobody to ask: nothing sent")
            holder.close()
            // The map asked: named, with what goes along.
            holder.begin("/books/hall.vcf", root.hall)
            tryVerify(() => holder.opened, 2000)
            compare(root.named(holder.contentItem, "openingHoursLookupSends").text, "hours-lookup-sends:" + JSON.stringify({ sources: "the directory and OpenStreetMap", map: "OpenStreetMap" }))
            holder.close()
        }

        // Picked: the backend writes the hours; the number the card lacks is offered, written only on its press.
        function test_a_pick_offers_what_the_card_lacks() {
            const holder = createTemporaryObject(lookupComponent, root, {})
            holder.begin("/books/hall.vcf", root.hall)
            holder.width = 412
            tryVerify(() => holder.opened, 2000)
            mouseClick(root.named(holder.footer, "openingHoursLookupGo"))
            const press = JSON.parse(mock.asked[0]).press
            const office = { source: "service-public.gouv.fr", name: "Mairie - Exempleville", address: "Place de l'Exemple\n99999 Exempleville", phone: "+33 1 98 76 54 32", hours: "Mo-Fr 09:00-17:00; PH off", note: "", lines: ["Monday to Friday: 9:00–17:00"], source_name: "the directory" }
            const bare = { source: "openstreetmap.org", name: "Example post office", address: "", phone: "", hours: "", note: "", lines: [], source_name: "OpenStreetMap" }
            mock.hoursFound("/books/hall.vcf", JSON.stringify({ press: press, found: [office, bare], failed: [] }))
            waitForRendering(holder.contentItem)
            verify(root.named(holder.contentItem, "openingHoursLookupPick0").visible)
            verify(!root.named(holder.contentItem, "openingHoursLookupPick1").visible, "no hours there: nothing to take")
            verify(!root.named(holder.contentItem, "openingHoursLookupElsewhere").visible, "hours found: no other map")
            compare(root.inside(holder.contentItem, holder.contentItem.width), "")
            compare(mock.added.length, 0)
            mouseClick(root.named(holder.contentItem, "openingHoursLookupPick0"))
            compare(mock.picked.length, 1)
            tryCompare(holder, "step", "picked")
            const add = root.named(holder.contentItem, "openingHoursLookupAddPhone")
            verify(add.visible)
            compare(mock.added.length, 0, "never written by itself")
            mouseClick(add)
            compare(mock.added, ["phone=+33 1 98 76 54 32"])
            tryVerify(() => !add.visible, 2000, "added once answered")
            holder.close()
        }

        // No hours in any answer: Google's page offered, with the words asked, opened on a press alone.
        function test_without_hours_google_s_page_is_offered() {
            const holder = createTemporaryObject(lookupComponent, root, {})
            holder.begin("/books/hall.vcf", root.hall)
            holder.width = 412
            tryVerify(() => holder.opened, 2000)
            const elsewhere = root.named(holder.contentItem, "openingHoursLookupElsewhere")
            verify(!elsewhere.visible, "nothing answered yet")
            mouseClick(root.named(holder.footer, "openingHoursLookupGo"))
            const press = JSON.parse(mock.asked[mock.asked.length - 1]).press
            const bare = { source: "openstreetmap.org", name: "Example post office", address: "", phone: "", hours: "", note: "", lines: [], source_name: "OpenStreetMap" }
            mock.hoursFound("/books/hall.vcf", JSON.stringify({ press: press, found: [bare], failed: [] }))
            tryVerify(() => elsewhere.visible, 2000)
            elsewhere.what = "Crêperie & fils"
            elsewhere.where = "3 Rue Haute\n99999 Exempleville"
            compare(elsewhere.url, "https://www.google.com/maps/search/?api=1&query=Cr%C3%AAperie%20%26%20fils%2C%203%20Rue%20Haute%2C%2099999%20Exempleville")
            verify(root.named(elsewhere, "mapsElsewhereSends").text.indexOf("Crêperie & fils, 3 Rue Haute, 99999 Exempleville") > 0, "what goes, said")
            waitForRendering(holder.contentItem)
            compare(root.inside(holder.contentItem, holder.contentItem.width), "")
            holder.close()
        }

        // The section's acts are made by the forms' thread (`hoursAct`), never the window's: each
        // said only on its answer; a second press while one is asked makes nothing; a refusal said
        // where the act was (« Rappeler… » and « C'est un bureau… » to the card, a pick in the
        // status line); an answer heard once the section shows another card says its problem in
        // the status line and nothing on that card (implementer 81, the window's thread).
        // A section put away while one of its acts is asked (its card closed: a phone unloads it)
        // leaves that act's token to the window's card host, which says its problem (review 81
        // R81-N3); an answered one is left to nobody.
        function test_a_section_put_away_while_asked_leaves_its_act_to_the_card_host() {
            mock.holdActs = true
            mock.acts = []
            root.cardHost.left = []
            mock.section = JSON.stringify(root.hall)
            const section = sectionComponent.createObject(root, { width: 600 })
            section.reload()
            waitForRendering(section)
            section.callBack()
            section.mark()
            compare(mock.acts.length, 2)
            mock.answerAct(1)
            section.destroy()
            tryVerify(() => root.cardHost.left.length === 1, 2000, "left to the card host")
            compare(root.cardHost.left[0], mock.acts[0].token, "the act still asked, alone")
            mock.holdActs = false
        }

        function test_the_section_s_acts_wait_for_their_answer_once_each() {
            mock.holdActs = true
            mock.section = JSON.stringify(root.hall)
            const section = createTemporaryObject(sectionComponent, root, { width: 600 })
            section.reload()
            waitForRendering(section)
            let called = null
            section.calledBack.connect(a => called = a)
            mouseClick(root.named(section, "openingHoursCallBack"))
            compare(mock.acts.length, 1)
            compare([mock.acts[0].act, mock.acts[0].args.key], ["call-back", "/books/hall.vcf"])
            compare(called, null, "nothing said before the answer")
            wait(1100)
            mouseClick(root.named(section, "openingHoursCallBack"))
            compare(mock.acts.length, 1, "a second press while one is asked: nothing, even past a second")
            mock.answerAct(0, { error: "task-no-list-yet" })
            compare(called.error, "task-no-list-yet", "its refusal said")
            // A pick of the directory's hours: one act; refused, said in the status line, read again.
            const typed = Object.assign({}, root.hall.open, { page: "", site: "" })
            const other = { view: Object.assign({}, typed, { lines: ["Monday: 9:00–12:00"] }), follow: { source: "service-public.gouv.fr", name: "Example town hall", hours: "Mo 09:00-12:00; PH off", reference: "ex-1", updated: "2025-08-05" } }
            mock.section = JSON.stringify(Object.assign({}, root.hall, { open: typed, other: other, choices: [] }))
            section.reload()
            waitForRendering(section)
            mouseClick(root.named(section, "openingHoursFollowOther"))
            mouseClick(root.named(section, "openingHoursFollowOther"))
            compare(mock.acts.length, 2, "one pick while it is asked")
            compare([mock.acts[1].act, mock.acts[1].args.found.reference], ["pick", "ex-1"])
            const asks = mock.asks.length
            mock.answerAct(1, { error: "hours-read-only" })
            compare(mock.status, "hours-read-only")
            verify(mock.asks.length > asks, "the card's section read again")
            // « C'est un bureau… »: one act; its answer said to the card.
            mock.section = JSON.stringify(Object.assign({}, root.hall, { card: "", open: null, note: "", asked: null, mark: true }))
            section.reload()
            waitForRendering(section)
            let marked = null
            section.marked.connect(a => marked = a)
            mouseClick(root.named(section, "openingHoursMark"))
            mouseClick(root.named(section, "openingHoursMark"))
            compare(mock.acts.length, 3, "one mark while it is asked")
            compare(marked, null)
            mock.answerAct(2)
            compare(marked.ok, true)
            // Asked, then the section shows another card: the answer's problem in the status line,
            // nothing said to the other card.
            mock.status = ""
            marked = null
            mouseClick(root.named(section, "openingHoursMark"))
            compare(mock.acts.length, 4)
            section.key = "/books/other.vcf"
            mock.answerAct(3, { error: "contact-gone" })
            compare(marked, null, "never said to another card")
            compare(mock.status, "contact-gone")
            compare(Object.keys(section.pending).length, 0, "every act answered")
        }

        // A lookup's pick and its additions are made by the forms' thread: the pick said once
        // answered (its step, what the card lacks), never twice; an addition's offer goes once
        // answered; a refusal said in the dialog; the answer of a lookup begun since says its
        // problem in the status line, never in the new lookup (implementer 81).
        function test_a_lookup_s_pick_and_additions_wait_for_their_answer() {
            mock.holdActs = true
            const holder = createTemporaryObject(lookupComponent, root, {})
            const office = { source: "service-public.gouv.fr", name: "Mairie - Exempleville", address: "Place de l'Exemple\n99999 Exempleville", phone: "+33 1 98 76 54 32", hours: "Mo-Fr 09:00-17:00; PH off", note: "", lines: ["Monday to Friday: 9:00–17:00"], source_name: "the directory" }
            const answered = () => {
                // The foot's row places a button shown again at its next frame (DialogFoot.qml).
                waitForRendering(holder.footer)
                mouseClick(root.named(holder.footer, "openingHoursLookupGo"))
                mock.hoursFound("/books/hall.vcf", JSON.stringify({ press: holder.press, found: [office], failed: [] }))
                waitForRendering(holder.contentItem)
                compare(holder.step, "answered")
            }
            holder.begin("/books/hall.vcf", root.hall)
            holder.width = 412
            tryVerify(() => holder.opened, 2000)
            answered()
            mouseClick(root.named(holder.contentItem, "openingHoursLookupPick0"))
            holder.take(office)
            compare(mock.acts.length, 1, "one pick while it is asked")
            compare([mock.acts[0].act, mock.acts[0].args.key, mock.acts[0].args.found.name], ["pick", "/books/hall.vcf", office.name])
            compare(holder.step, "answered", "nothing said before the answer")
            mock.answerAct(0, { error: "hours-read-only" })
            compare(holder.problem, "hours-read-only", "refused: said in the dialog")
            compare(holder.step, "answered")
            mouseClick(root.named(holder.contentItem, "openingHoursLookupPick0"))
            compare(mock.acts.length, 2)
            mock.answerAct(1)
            compare(holder.step, "picked")
            const add = root.named(holder.contentItem, "openingHoursLookupAddPhone")
            verify(add.visible)
            mouseClick(add)
            holder.add("phone", office.phone)
            compare(mock.acts.length, 3, "one addition while it is asked")
            compare([mock.acts[2].act, mock.acts[2].args.what, mock.acts[2].args.value], ["add", "phone", office.phone])
            verify(add.visible, "its offer stays until the answer")
            mock.answerAct(2)
            verify(!add.visible)
            // A pick asked, then a lookup begun again: its refusal in the status line, not the new one's.
            holder.begin("/books/hall.vcf", root.hall)
            answered()
            mouseClick(root.named(holder.contentItem, "openingHoursLookupPick0"))
            compare(mock.acts.length, 4)
            holder.begin("/books/hall.vcf", root.hall)
            mock.answerAct(3, { error: "contact-gone" })
            compare(holder.step, "ask", "the new lookup untouched")
            compare(holder.problem, "")
            compare(mock.status, "contact-gone")
            holder.close()
        }

        // The week fills from the short form; a day typed makes the short form again, ";" in it
        // read as ","; a day Sioul cannot count keeps its text, said under it, and goes to the
        // free line at Save; Save reads the day typed last, its press taking no focus (review 8).
        function test_the_form_fills_its_week_and_back() {
            const form = createTemporaryObject(formComponent, root, {})
            form.edit("/books/hall.vcf", root.hall)
            form.width = 412
            tryVerify(() => form.opened && form.contentItem.width <= 412, 2000)
            waitForRendering(form.contentItem)
            const day = d => root.named(form.contentItem, "openingHoursFormDay" + d)
            compare(day(0).text, "09:00-12:00, 14:00-17:00")
            compare(day(5).text, "", "Saturday closed")
            // Saturday typed, then the next field: the short form made again.
            type(day(5), "9-12")
            keyClick(Qt.Key_Tab)
            compare(root.named(form.contentItem, "openingHoursFormShort").text, "mo-fr 09:00-12:00, 14:00-17:00; sa 09:00-12:00")
            compare(root.inside(form.contentItem, form.contentItem.width), "")
            // Monday typed with ";": read as ",", never as a rule for every day.
            type(day(0), "9-12; 14-18")
            keyClick(Qt.Key_Tab)
            compare(day(0).text, "09:00-12:00, 14:00-18:00")
            compare(day(1).text, "09:00-12:00, 14:00-17:00", "Tuesday as it was")
            // A day it cannot count: kept in its field, said under it.
            type(day(1), "9-12 and 2-5")
            keyClick(Qt.Key_Tab)
            compare(day(1).text, "9-12 and 2-5")
            verify(root.named(form.contentItem, "openingHoursFormDayDoubt1").visible)
            // Thursday typed last, then Save pressed with a press that takes no focus.
            const save = root.named(form.footer, "openingHoursFormSave")
            save.focusPolicy = Qt.NoFocus
            type(day(3), "10-12")
            mouseClick(save)
            compare(mock.saved.length, 1)
            const sent = JSON.parse(mock.saved[0])
            verify(sent.open.indexOf("th 10:00-12:00") >= 0, sent.open)
            verify(sent.open.indexOf("mo 09:00-12:00, 14:00-18:00") >= 0, sent.open)
            verify(sent.note.indexOf("9-12 and 2-5") >= 0 && sent.note.indexOf("Closed in August") === 0, sent.note)
            compare(sent.holidays_open, false)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            mock.section = JSON.stringify(root.hall)
            const form = createTemporaryObject(formComponent, root, {})
            form.edit("/books/hall.vcf", Object.assign({}, root.hall, { closed: [{ from: "2026-12-24", to: "2026-12-24" }, { from: "2026-12-28", to: "2027-01-02" }] }))
            form.width = 412
            tryVerify(() => form.opened, 2000)
            waitForRendering(form.contentItem)
            compare(FormWalk.typingLost(this, 12, () => [form.contentItem]), [])
            compare(form.closed.length, 2)
            form.close()
        }

        // Save is made by the forms' thread (`hoursAct("save")`), never the window's: the form
        // waits for its answer; a second Save while it is asked makes nothing; refused, its
        // problem is said and the form stays; saved, it closes and says so; closed meanwhile,
        // a problem goes to the status line.
        // The days closed: shown on the section, a row each in the form, one added, one taken off,
        // a day alone saved as a run of itself, a run typed the wrong way round put in order.
        function test_the_days_closed_are_rows() {
            const away = Object.assign({}, root.hall, { closed: [{ from: "2026-12-24", to: "2026-12-24" }, { from: "2026-12-28", to: "2027-01-02" }], closed_lines: ["Closed on 24", "Closed from 28 to 2"] })
            mock.section = JSON.stringify(away)
            const section = createTemporaryObject(sectionComponent, root, {})
            tryCompare(root.named(section, "openingHoursClosed1"), "text", "Closed from 28 to 2")
            mock.saved = []
            mock.holdActs = false
            const form = createTemporaryObject(formComponent, root, {})
            form.edit("/books/hall.vcf", away)
            form.width = 412
            tryVerify(() => form.opened, 2000)
            waitForRendering(form.contentItem)
            compare(root.inside(form.contentItem, form.contentItem.width), "", "within a phone's width")
            compare(root.named(form.contentItem, "openingHoursFormClosedFrom0").date, "2026-12-24")
            root.named(form.contentItem, "openingHoursFormClosedRemove0").clicked()
            compare(form.closed.length, 1)
            root.named(form.contentItem, "openingHoursFormClosedAdd").clicked()
            root.named(form.contentItem, "openingHoursFormClosedAdd").clicked()
            root.named(form.contentItem, "openingHoursFormClosedAdd").clicked()
            const typed = (name, date) => {
                const field = root.named(form.contentItem, name)
                field.date = date
                field.edited()
            }
            typed("openingHoursFormClosedFrom1", "2027-05-07")
            typed("openingHoursFormClosedFrom2", "2027-08-20")
            typed("openingHoursFormClosedTo2", "2027-08-02")
            mouseClick(root.named(form.footer, "openingHoursFormSave"))
            compare(mock.saved.length, 1)
            compare(JSON.stringify(JSON.parse(mock.saved[0]).closed), JSON.stringify([{ from: "2026-12-28", to: "2027-01-02" }, { from: "2027-05-07", to: "2027-05-07" }, { from: "2027-08-02", to: "2027-08-20" }]), "the row left empty is none")
            tryVerify(() => !form.opened, 2000)
            mock.section = ""
        }

        function test_the_form_s_save_waits_for_its_answer_once() {
            mock.holdActs = true
            mock.acts = []
            mock.status = ""
            const form = createTemporaryObject(formComponent, root, {})
            const saved = { count: 0 }
            form.saved.connect(() => saved.count++)
            form.edit("/books/hall.vcf", root.hall)
            tryVerify(() => form.opened, 2000)
            waitForRendering(form.contentItem)
            const save = root.named(form.footer, "openingHoursFormSave")
            mouseClick(save)
            mouseClick(save)
            compare(mock.acts.length, 1, "one while it is asked")
            compare(mock.acts[0].act, "save")
            compare(mock.acts[0].args.key, "/books/hall.vcf")
            verify(form.opened, "open until it is answered")
            mock.thingWritten("another", JSON.stringify({ kind: "hours", act: "save", key: "/books/hall.vcf", error: "x" }))
            verify(form.opened && form.problem === "", "another asker's answer")
            mock.answerAct(0, { error: "hours-read-only" })
            compare(form.problem, "hours-read-only", "said in the form")
            verify(form.opened, "the form stays")
            mouseClick(save)
            compare(mock.acts.length, 2, "asked again")
            mock.answerAct(1)
            tryVerify(() => !form.opened, 2000, "saved: closed")
            compare(saved.count, 1)
            // Closed while asked: its problem goes to the status line.
            form.edit("/books/hall.vcf", root.hall)
            form.open()
            tryVerify(() => form.opened, 2000)
            mouseClick(save)
            form.close()
            tryVerify(() => !form.opened, 2000)
            mock.answerAct(2, { error: "contact-gone" })
            compare(mock.status, "contact-gone", "said in the status line")
            compare(saved.count, 1, "nothing more said saved")
            mock.holdActs = false
        }

        // A Save asked, the form put away and opened on another card (review 83 R83-4): the new
        // card's Save goes at once, the first answer neither closes nor fills it, and a problem of
        // the first goes to the status line; the new one's answer closes it.
        function test_a_form_opened_again_leaves_the_save_asked_before() {
            mock.holdActs = true
            mock.acts = []
            mock.status = ""
            const form = createTemporaryObject(formComponent, root, {})
            const saved = { count: 0 }
            form.saved.connect(() => saved.count++)
            form.edit("/books/hall.vcf", root.hall)
            tryVerify(() => form.opened, 2000)
            waitForRendering(form.contentItem)
            const save = root.named(form.footer, "openingHoursFormSave")
            mouseClick(save)
            compare(mock.acts.length, 1, "the first Save asked")
            form.close()
            tryVerify(() => !form.opened, 2000)
            form.edit("/books/other.vcf", root.hall)
            tryVerify(() => form.opened, 2000)
            mouseClick(save)
            compare(mock.acts.length, 2, "the new card's Save asked at once")
            compare(mock.acts[1].args.key, "/books/other.vcf")
            mock.answerAct(0, { error: "contact-gone" })
            compare(mock.status, "contact-gone", "the first's problem said in the status line")
            verify(form.opened && form.problem === "", "the form opened since neither closed nor filled")
            compare(saved.count, 0)
            mock.answerAct(1)
            tryVerify(() => !form.opened, 2000, "its own answer closes it")
            compare(saved.count, 1)
            compare(Object.keys(form.leftSaving).length, 0, "nothing left waiting")
            mock.holdActs = false
        }

        // "Open on public holidays": as the card says it; 24/7 ticks it; kept in what is saved (review 4).
        function test_the_public_holidays_tick() {
            const form = createTemporaryObject(formComponent, root, {})
            form.edit("/books/hall.vcf", Object.assign({}, root.hall, { open: Object.assign({}, root.hall.open, { holidays_off: false }) }))
            tryVerify(() => form.opened, 2000)
            waitForRendering(form.contentItem)
            const tick = root.named(form.contentItem, "openingHoursFormHolidays")
            verify(tick.checked)
            mouseClick(tick)
            verify(!tick.checked)
            type(root.named(form.contentItem, "openingHoursFormShort"), "24/7")
            keyClick(Qt.Key_Tab)
            verify(tick.checked, "24/7: open on public holidays")
            const save = root.named(form.footer, "openingHoursFormSave")
            mouseClick(save)
            const sent = JSON.parse(mock.saved[0])
            compare([sent.open, sent.holidays_open], ["24/7", true])
        }
    }
}
