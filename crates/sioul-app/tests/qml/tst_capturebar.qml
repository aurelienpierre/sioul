// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The capture bar (CaptureBar.qml) on a stand-in web view and a stand-in
// Sioul that plays Rust's capture (`capturePage`): a list of four pages with
// a challenge before page 3. Each state shows its words and its buttons:
// at rest, running ("Page N"), paused at the challenge (nothing kept while
// it shows; the capture goes on by itself once a page without it loads),
// the limit ("Go on for 200 more"), ended (how many pages, why, Read, and
// the agents' switch for a sign-in's capture). Stop works in every running
// state and keeps the pages before. The pace is shortened for the test:
// the order of the steps is what is checked, never their times. The words
// are the stand-in's in English and in French, each checked shown. Every
// call goes through `bookmarksCall` and answers later by `bookmarksAnswered`,
// as Rust answers from the bookmarks' own thread. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 200

    Theme {
        id: testTheme
    }

    // Sioul, standing in: its words in the language asked, and a capture of
    // a list of `last` pages, a challenge in front of page `walled` until passed.
    QtObject {
        id: mock

        // Rust's answer to a call, said later, as the bookmarks' thread says it.
        signal bookmarksAnswered(int ticket, string answer)

        property int tickets: 0
        property string language: "en"
        readonly property var words: ({
            "en": { "bookmarks-capture-page": "Capture this page", "bookmarks-capture-list": "Capture the whole list", "bookmarks-capture-whole-site": "Capture the whole website", "bookmarks-capture-into": "Kept in", "bookmarks-capture-running": "Page", "bookmarks-capture-challenge": "The site checks that a person is here. Do what the page asks; the capture goes on by itself.", "bookmarks-capture-limit": "pages kept. Go on, or stop here.", "bookmarks-capture-go-on": "Go on for 200 more", "bookmarks-capture-stop": "Stop", "bookmarks-capture-ended": "pages kept in", "bookmarks-read": "Read", "bookmarks-capture-signed": "Made with your sign-in to", "bookmarks-capture-left": "Go on from page" },
            "fr": { "bookmarks-capture-page": "Capturer cette page", "bookmarks-capture-list": "Capturer toute la liste", "bookmarks-capture-whole-site": "Capturer tout le site", "bookmarks-capture-into": "Gardée dans", "bookmarks-capture-running": "Page", "bookmarks-capture-challenge": "Le site vérifie qu’une personne est là. Faites ce que la page demande ; la capture reprend d’elle-même.", "bookmarks-capture-limit": "pages gardées. Continuez, ou arrêtez ici.", "bookmarks-capture-go-on": "Continuer pour 200 de plus", "bookmarks-capture-stop": "Arrêter", "bookmarks-capture-ended": "pages gardées dans", "bookmarks-read": "Lire", "bookmarks-capture-signed": "Faite avec votre connexion à", "bookmarks-capture-left": "Reprendre à la page" }
        })
        property int last: 4
        property int walled: 3
        property bool passed: false
        property int limit: 200
        property bool signed: false
        property var calls: []
        property int kept: 0
        property string how: "page"
        // The address each saved archive was of, read by the stand-in "Rust".
        property var archives: ({})

        function text(key) {
            return mock.words[mock.language][key] || key
        }
        function textWith(key, name, value) {
            return mock.text(key) + " " + value
        }
        function textArgs(key, args) {
            const a = JSON.parse(args)
            return a.n + " " + mock.text(key) + " " + a.title
        }
        function bookmarksCall(action, args) {
            const a = JSON.parse(args)
            mock.tickets += 1
            const ticket = mock.tickets
            let answer = ""
            if (action === "capture-start")
                answer = mock.captureStart(a.bookmark, a.how, a.address)
            else if (action === "capture-left")
                answer = JSON.stringify(mock.left)
            else if (action === "capture-resume")
                answer = mock.captureResume(a.bookmark, a.capture, a.again)
            else if (action === "capture-page")
                answer = mock.capturePage(a.run, a.path, a.shown)
            else if (action === "capture-skip")
                answer = mock.captureSkip(a.run)
            else if (action === "capture-go-on")
                answer = mock.captureGoOn(a.run)
            else if (action === "capture-end")
                answer = mock.captureEnd(a.run, a.by)
            else if (action === "capture-set")
                answer = mock.captureSet(a.bookmark, a.id, a.what)
            else if (action === "capture-drop")
                mock.dropped = mock.dropped.concat([a.path])
            const say = () => mock.bookmarksAnswered(ticket, answer)
            if (mock.late && action !== "capture-left")
                mock.held.push(say)
            else
                Qt.callLater(say)
            return ticket
        }
        // Answers held back until asked for, in their order.
        property bool late: false
        property var held: []
        function answerLate() {
            for (const say of mock.held)
                say()
            mock.held = []
        }
        property var dropped: []
        // The last capture stopped before its end ({capture, page}); {} when none is.
        property var left: ({})
        // Why it can't be taken up again; and whether no page of it is left.
        property string refusal: ""
        property bool nothingLeft: false
        // A file of its next page does not read: refused until asked to take it again.
        property bool harmed: false
        function captureResume(bookmark, id, again) {
            mock.calls = mock.calls.concat([(again ? "again " : "resume ") + id])
            if (mock.harmed && !again)
                return JSON.stringify({ run: "", problem: "A file of page 3 can't be read.", again: true })
            if (mock.refusal !== "")
                return JSON.stringify({ run: "", problem: mock.refusal })
            mock.kept = mock.left.page - 1
            mock.how = "follow"
            if (mock.nothingLeft)
                return JSON.stringify(mock.ended("end"))
            return JSON.stringify({ run: bookmark + "/" + id, problem: "", how: "follow", pages: mock.kept, next: "https://list.example/?page=" + mock.left.page, address: "https://list.example/" })
        }
        function captureHold() {
            return "/stand-in/captures"
        }
        function captureStart(bookmark, how, address) {
            mock.calls = mock.calls.concat(["start " + how])
            mock.kept = 0
            mock.how = how
            return JSON.stringify({ run: bookmark + "/20261203-194012", problem: "", signed: mock.signed, site: "Insurer" })
        }
        function pageOf(address) {
            const m = /page=(\d+)/.exec(address)
            return m ? Number(m[1]) : 1
        }
        function ended(by) {
            return { step: "ended", capture: "20261203-194012", pages: mock.kept, ended_by: by, ended: "(" + by + ")", signed: mock.signed, site: "Insurer", open: false }
        }
        function capturePage(run, path, shown) {
            const address = mock.archives[path]
            const n = mock.pageOf(address)
            mock.calls = mock.calls.concat(["page " + n])
            if (n === mock.walled && !mock.passed)
                return JSON.stringify({ step: "challenge" })
            mock.kept += 1
            if (n >= mock.last || mock.how === "page")
                return JSON.stringify(mock.ended("end"))
            if (mock.kept >= mock.limit)
                return JSON.stringify({ step: "limit", page: mock.kept })
            return JSON.stringify({ step: "saved", page: mock.kept, next: "https://list.example/?page=" + (n + 1) })
        }
        // A whole website's page that did not load: skipped, the next one said.
        function captureSkip(run) {
            mock.calls = mock.calls.concat(["skip"])
            return JSON.stringify({ step: "saved", page: mock.kept, next: "https://list.example/?page=" + (mock.pageOf(view.url) + 1) })
        }
        function captureGoOn(run) {
            mock.limit += 200
            return "https://list.example/?page=" + (mock.kept + 1)
        }
        function captureEnd(run, by) {
            mock.calls = mock.calls.concat(["end " + by])
            return JSON.stringify(mock.ended(by))
        }
        function captureSet(bookmark, id, what) {
            mock.calls = mock.calls.concat([what])
            return ""
        }
    }

    // The web view, standing in: loading an address ends a moment later
    // (the bar is told), saving writes its archive a moment later.
    QtObject {
        id: view

        property string url: "https://list.example/"
        property var loads: []
        // Addresses whose load fails.
        property var broken: []
        // Addresses whose load never ends.
        property var hanging: []

        onUrlChanged: {
            view.loads = view.loads.concat([view.url])
            bar.loadStarted()
            if (view.hanging.indexOf(view.url) < 0)
                loadTimer.restart()
        }
        function reload() {
            view.loads = view.loads.concat(["reload " + view.url])
            bar.loadStarted()
            loadTimer.restart()
        }
        function save(path, format) {
            mock.archives[path] = view.url
            saveTimer.path = path
            saveTimer.restart()
        }
    }
    Timer {
        id: loadTimer

        interval: 10
        onTriggered: bar.loaded(view.broken.indexOf(view.url) < 0)
    }
    Timer {
        id: saveTimer

        property string path: ""

        interval: 10
        onTriggered: bar.saveDone(saveTimer.path, true)
    }

    CaptureBar {
        id: bar

        width: root.width
        sioul: mock
        theme: testTheme
        view: view
        bookmark: ({ id: "k3v9t0q2m8x4c7aa", title: "Liste" })
        settleMs: 20
        paceMs: 20
        retryMs: 20
        sameMs: 20
        challengeMs: 40
    }

    TestCase {
        name: "CaptureBar"
        when: windowShown

        function find(name) {
            return findChild(bar, name)
        }

        function init() {
            bar.leave()
            bar.reset()
            bar.problem = ""
            bar.end = null
            mock.language = "en"
            mock.calls = []
            mock.dropped = []
            mock.passed = false
            mock.limit = 200
            mock.signed = false
            mock.left = {}
            mock.refusal = ""
            mock.nothingLeft = false
            mock.walled = 3
            view.broken = []
            view.hanging = []
            bar.loadLimitMs = 60000
            bar.challengeMs = 40
            loadTimer.stop()
            saveTimer.stop()
            view.url = "https://list.example/"
            loadTimer.stop()
            view.loads = []
        }

        function shown(name) {
            const item = find(name)
            return item !== null && item.visible
        }

        function test_at_rest_in_both_languages() {
            for (const language of ["en", "fr"]) {
                mock.language = language
                compare(find("captureOne").text, mock.words[language]["bookmarks-capture-page"])
                compare(find("captureList").text, mock.words[language]["bookmarks-capture-list"])
                compare(find("captureSite").text, mock.words[language]["bookmarks-capture-whole-site"])
                verify(find("captureLine").text.indexOf("Liste") >= 0)
                verify(!shown("captureStop") && !shown("captureGoOn") && !shown("captureRead"))
            }
        }

        // "Capture the whole website" starts in the same view (signed in where
        // a pinned site is: the person's decision of 8 December 2026); a page
        // that does not load is skipped, never the end (review of 8 December 2026, B8, S7).
        function test_a_whole_site_skips_a_page_that_fails() {
            mock.walled = 0
            view.broken = ["https://list.example/?page=2"]
            find("captureSite").clicked()
            tryCompare(bar, "phase", "ended")
            compare(mock.calls, ["start site", "page 1", "skip", "page 3", "page 4"])
            compare(bar.end.ended_by, "end")
        }

        // A whole website's page whose load never ends is skipped once its time is over (M-C3).
        function test_a_whole_site_skips_a_page_that_never_loads() {
            mock.walled = 0
            bar.loadLimitMs = 100
            view.hanging = ["https://list.example/?page=2"]
            find("captureSite").clicked()
            tryCompare(bar, "phase", "ended", 5000)
            compare(mock.calls, ["start site", "page 1", "skip", "page 3", "page 4"])
        }

        function test_one_page() {
            find("captureOne").clicked()
            tryCompare(bar, "phase", "running")
            verify(shown("captureStop") && !shown("captureOne"))
            tryCompare(bar, "phase", "ended")
            compare(mock.calls, ["start page", "page 1"])
            compare(bar.end.pages, 1)
            verify(shown("captureRead") && !shown("captureAgents"))
        }

        // The list followed page after page, paused at the challenge, going on once passed, ended at its end.
        function test_a_list_through_a_challenge() {
            mock.language = "fr"
            find("captureList").clicked()
            tryCompare(bar, "phase", "paused")
            compare(find("captureLine").text, mock.words.fr["bookmarks-capture-challenge"])
            compare(mock.kept, 2)
            verify(shown("captureStop"))
            // Still a check: saved again by itself, nothing kept.
            wait(100)
            compare(bar.phase, "paused")
            compare(mock.kept, 2)
            // The person passes it; the page loads again.
            mock.passed = true
            view.url = "https://list.example/?page=3#passed"
            tryCompare(bar, "phase", "ended")
            compare(mock.kept, 4)
            compare(bar.end.ended_by, "end")
            verify(find("captureLine").text.indexOf("4 pages gardées dans Liste") === 0, find("captureLine").text)
            compare(view.loads.filter(u => u.indexOf("page=2") >= 0).length, 1, "each page loaded once")
        }

        // The page saved while it loads again once the check is passed (the
        // look's save, every 5 s while paused) is kept once: the calm after
        // that load saves it no more. Given twice, Rust answers "unchanged"
        // and the bar would go on saving it beside the next page's load.
        function test_a_save_during_the_reload_gives_the_page_once() {
            bar.challengeMs = 60000
            find("captureList").clicked()
            tryCompare(bar, "phase", "paused")
            mock.passed = true
            mock.calls = []
            view.url = "https://list.example/?page=3#passed"
            // What the look does, between the change of address and the load's end.
            bar.save()
            tryCompare(bar, "phase", "ended")
            compare(mock.calls, ["page 3", "page 4"])
            compare(mock.kept, 4)
        }

        // The last capture, stopped before its end, goes on from its next page: the same capture,
        // its pages counted on, the page shown not kept a second time.
        function test_a_stopped_capture_goes_on() {
            mock.walled = 99
            for (const language of ["en", "fr"]) {
                init()
                mock.walled = 99
                mock.language = language
                verify(!shown("captureLeft"))
                mock.left = { capture: "20261203-194012", page: 3 }
                bar.reset()
                tryVerify(() => shown("captureLeft"))
                compare(find("captureLeft").text, mock.words[language]["bookmarks-capture-left"] + " 3")
            }
            find("captureLeft").clicked()
            tryCompare(bar, "phase", "running")
            compare(bar.pages, 2)
            verify(!shown("captureLeft"))
            mock.left = {}
            tryCompare(bar, "phase", "ended")
            compare(mock.calls, ["resume 20261203-194012", "page 3", "page 4"])
            compare(view.loads, ["https://list.example/?page=3", "https://list.example/?page=4"])
            compare(bar.end.pages, 4)
            verify(!shown("captureLeft"))
        }

        // A file of its next page does not read: said, and the same button then takes that page
        // again, in its own words, only once pressed.
        function test_a_page_that_does_not_read_is_taken_again_when_asked() {
            mock.walled = 99
            mock.left = { capture: "20261203-194012", page: 3 }
            mock.harmed = true
            try {
                bar.reset()
                tryVerify(() => shown("captureLeft"))
                find("captureLeft").clicked()
                tryCompare(bar, "damaged", true)
                compare(find("captureLine").text, "A file of page 3 can't be read.")
                compare(find("captureLeft").text, "bookmarks-capture-again 3")
                compare(mock.calls, ["resume 20261203-194012"])
                // Another bookmark's capture is offered as any.
                bar.reset()
                tryVerify(() => shown("captureLeft"))
                verify(!bar.damaged)
                find("captureLeft").clicked()
                tryCompare(bar, "damaged", true)
                find("captureLeft").clicked()
                mock.left = {}
                tryCompare(bar, "phase", "ended")
                compare(mock.calls.slice(-3), ["again 20261203-194012", "page 3", "page 4"])
                verify(!bar.damaged)
            } finally {
                mock.harmed = false
            }
        }

        // The page shown is the next one already: loaded again, since it may not have loaded.
        function test_a_stopped_capture_goes_on_from_the_page_shown() {
            mock.walled = 99
            view.url = "https://list.example/?page=4"
            loadTimer.stop()
            view.loads = []
            mock.left = { capture: "20261203-194012", page: 4 }
            bar.reset()
            tryVerify(() => shown("captureLeft"))
            find("captureLeft").clicked()
            tryCompare(bar, "phase", "ended")
            compare(mock.calls, ["resume 20261203-194012", "page 4"])
            compare(view.loads, ["reload https://list.example/?page=4"])
        }

        // Another bookmark opened while the capture is being taken up: the bar follows the new one's
        // capture, and the first one's run is ended.
        function test_another_bookmark_opened_meanwhile() {
            mock.walled = 99
            mock.left = { capture: "20261203-194012", page: 3 }
            bar.reset()
            tryVerify(() => shown("captureLeft"))
            mock.late = true
            find("captureLeft").clicked()
            compare(bar.phase, "starting")
            bar.leave()
            mock.left = {}
            bar.reset()
            find("captureOne").clicked()
            mock.late = false
            mock.answerLate()
            tryCompare(bar, "phase", "ended")
            verify(mock.calls.indexOf("end closed") > 0, mock.calls)
            verify(!mock.calls.some(c => c === "page 3"), mock.calls)
            compare(bar.how, "page")
        }

        // No page left: said as an end. Refused: said, and the bar is at rest.
        function test_a_stopped_capture_with_nothing_left_or_refused() {
            mock.left = { capture: "20261203-194012", page: 3 }
            mock.nothingLeft = true
            bar.reset()
            tryVerify(() => shown("captureLeft"))
            find("captureLeft").clicked()
            tryCompare(bar, "phase", "ended")
            compare(bar.end.pages, 2)
            init()
            mock.left = { capture: "20261203-194012", page: 3 }
            mock.refusal = "The files are closed."
            bar.reset()
            tryVerify(() => shown("captureLeft"))
            find("captureLeft").clicked()
            tryCompare(bar, "problem", "The files are closed.")
            compare(bar.phase, "rest")
            verify(shown("captureOne"))
        }

        function test_the_limit_goes_on() {
            mock.limit = 2
            mock.walled = 99
            find("captureList").clicked()
            tryCompare(bar, "phase", "limit")
            verify(shown("captureGoOn") && shown("captureStop"))
            compare(find("captureGoOn").text, "Go on for 200 more")
            find("captureGoOn").clicked()
            tryCompare(bar, "phase", "ended")
            compare(mock.kept, 4)
        }

        // Stop in each running state keeps what was kept, and says so.
        function test_stop_everywhere() {
            for (const where of ["running", "paused", "limit"]) {
                init()
                mock.limit = where === "limit" ? 1 : 200
                mock.walled = where === "paused" ? 2 : 99
                find("captureList").clicked()
                tryCompare(bar, "phase", where)
                find("captureStop").clicked()
                tryCompare(bar, "phase", "ended", 5000, where)
                verify(mock.calls[mock.calls.length - 1] === "end stop", where + ": " + mock.calls)
                verify(!shown("captureStop") && shown("captureOne"), where)
            }
        }

        // A save that ends after Stop is not left in the held folder (review S5).
        function test_a_save_after_stop_is_dropped() {
            mock.walled = 99
            find("captureList").clicked()
            tryCompare(bar, "phase", "running")
            tryVerify(() => bar.saving !== "", 5000)
            const late = bar.saving
            saveTimer.stop()
            find("captureStop").clicked()
            bar.saveDone(late, true)
            tryVerify(() => mock.dropped.indexOf(late) >= 0, 5000)
            tryCompare(bar, "phase", "ended")
        }

        // A capture made in a site's sign-in: the switch, closed, and opened by one press.
        function test_a_sign_in_capture() {
            mock.signed = true
            find("captureOne").clicked()
            tryCompare(bar, "phase", "ended")
            const agents = find("captureAgents")
            verify(agents.visible && !agents.checked)
            verify(agents.text.indexOf("Insurer") > 0)
            agents.toggle()
            agents.toggled()
            compare(mock.calls[mock.calls.length - 1], "agents-open")
        }
    }
}
