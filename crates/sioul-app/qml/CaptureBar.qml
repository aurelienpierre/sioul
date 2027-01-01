// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The capture bar under Sioul's web view of a bookmark (docs/bookmarks.md,
// "Capture"), and what drives a capture: one page, or a paginated list
// followed page after page, while the person watches.
//
// - At rest: "Capture this page" and "Capture the whole list", and the
//   bookmark it files into; "Go on from page 12" when its last capture
//   stopped before its end: the same capture, taken up from its next page.
// - Running: "Page 7", Stop. Each page loads, then 2 s of calm, then the
//   view saves it as an archive (MHTML) into Sioul's held folder; Rust reads
//   it, keeps it sealed and says what next (`capturePage`): the next
//   page's address, loaded 4 s after the save (a page every 6 to 8 s, never
//   faster); the same text as before (the step has not shown yet: saved
//   again in 2 s); a challenge; the limit; the end.
// - Paused at a challenge: the only time the person is asked anything. The
//   page is not kept; each new load, and every 5 s, it is saved again, and
//   the capture goes on by itself once the page is no longer a check.
// - At 200 pages: "Go on for 200 more".
// - A whole website ("site"): in the same view, signed in where a pinned
//   site is (the person's decision of 8 December 2026); Rust follows plain
//   page links only (`capture::site_link`); a page that fails to load is
//   skipped (`capture-skip`), never the end of the run (review of
//   8 December 2026, B8).
// - Ended: how many pages were kept and why it stopped; for a capture made
//   in a site's sign-in, a line saying agents cannot read it, and the switch.
//
// The view is given (`view`: its `url`, `save(path, format)`); the host
// calls `loaded(ok)` when a load ends and `saveDone(path, ok)` once the
// archive is written (BookmarkView.qml). This file imports no Qt WebEngine,
// so that its test runs on a stand-in view (tst_capturebar.qml).
//
// Every call to Rust (`bookmarksCall`) is made on the bookmarks' own
// thread, never the window's (each opens the sealed store), and answers by
// `bookmarksAnswered`: the bar acts in the answer (review of the bookmarks, B1).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: bar

    // Sioul's backend (backend.rs): its words and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The web view: its `url`, `save(path, format)`.
    property var view: null
    // The bookmark it files into: {id, title}.
    property var bookmark: null

    // "rest", "starting" (asked, not answered yet), "running", "paused" (a challenge), "limit", "ending" (its end asked), "ended".
    property string phase: "rest"
    // The capture's run (`captureStart`) and how it was asked ("page", "follow").
    property string run: ""
    property string how: "page"
    // Pages kept so far, and the address shown while saving.
    property int pages: 0
    // The end, as Rust says it: {pages, ended_by, ended, signed, site, open, capture}.
    property var end: null
    property string problem: ""
    // The archive asked of the view, waited for; how many asked (for its name).
    property string saving: ""
    property int saves: 0
    // A load that failed is tried once more, 10 s later.
    property bool retried: false
    // Paused because the view left the list's site (a link clicked, a sign-in's detour), not at a check.
    property bool away: false
    // The run whose end was asked, until its answer comes.
    property string ending: ""
    // A page given to Rust, its answer not come yet: no other save meanwhile (one page at a time).
    property bool giving: false
    // The bookmark's last capture, stopped before its end: {capture, page: the next one}; null when none is.
    property var leftOver: null
    // A file of that next page does not read here: the person may ask to take the page again.
    property bool damaged: false
    // The calls to Rust waiting for their answers, by ticket.
    property var waiting: ({})

    // The pace (ms): calm after a load, between a save and the next page, a
    // failed load's second try, an unchanged page, a challenge's look. Tests shorten them.
    property int settleMs: 2000
    property int paceMs: 4000
    property int retryMs: 10000
    property int sameMs: 2000
    property int challengeMs: 5000
    // A whole website's page whose load has not ended after this long is skipped
    // (a long poll, a stalled resource held the run for ever: review of 8 December 2026, M-C3).
    property int loadLimitMs: 60000
    // The runs asked of Rust so far (`open`): the answer to the last one alone is followed.
    property int opening: 0
    // A whole website's first address: the view goes to no other host while it runs (`navigationRefused`).
    property string siteAddress: ""
    // The load stopped by the limit: its stop is the skip already asked, not another.
    property bool stoppedByLimit: false

    // Read asked for the capture just made (the card opens its text).
    signal readAsked(string capture)
    // The capture ended: the page shows it in the bookmark's card.
    signal ended(var end)

    readonly property bool busy: bar.phase === "running" || bar.phase === "paused" || bar.phase === "limit"

    // A call to Rust, on the bookmarks' thread; `then(answer)` once answered.
    function call(action, args, then) {
        const ticket = bar.sioul.bookmarksCall(action, JSON.stringify(args))
        if (then)
            bar.waiting[ticket] = then
    }

    // A run asked of Rust, "capture-start" or "capture-resume"; `then(answer)` for the one asked last
    // alone. One no longer waited for (another bookmark opened meanwhile) is ended at once, so that
    // it can go on later.
    function open(action, args, then) {
        bar.opening += 1
        const round = bar.opening
        bar.phase = "starting"
        bar.call(action, args, answer => {
            const opened = JSON.parse(answer)
            if (round === bar.opening && bar.phase === "starting")
                then(opened)
            else if (opened.run)
                bar.call("capture-end", { run: opened.run, by: "closed" }, null)
        })
    }

    // Back at rest, for another bookmark: an answer still coming for the capture before is let go.
    function reset() {
        bar.opening += 1
        bar.ending = ""
        bar.phase = "rest"
        bar.problem = ""
        bar.lookLeft()
    }

    // Whether the bookmark's last capture can go on, asked at rest and once a capture ended.
    function lookLeft() {
        bar.leftOver = null
        bar.damaged = false
        if (bar.bookmark === null)
            return
        const id = bar.bookmark.id
        bar.call("capture-left", { bookmark: id }, answer => {
            const found = JSON.parse(answer || "{}")
            if (bar.bookmark !== null && bar.bookmark.id === id && !bar.busy)
                bar.leftOver = found.capture ? found : null
        })
    }

    // The last capture taken up again from its next page, loaded at the calm pace; `again`: that
    // page taken again over its files here, one of which does not read.
    function goOnFromLeft(again) {
        if (bar.busy || bar.phase === "starting" || bar.phase === "ending" || bar.view === null || bar.bookmark === null || bar.leftOver === null)
            return
        bar.open("capture-resume", { bookmark: bar.bookmark.id, capture: bar.leftOver.capture, again: again === true }, taken => {
            if (taken.step === "ended") {
                bar.over(taken)
                return
            }
            if (taken.problem !== "") {
                bar.phase = "rest"
                bar.problem = taken.problem
                bar.damaged = taken.again === true
                return
            }
            bar.siteAddress = taken.address
            bar.begin(taken.run, taken.how, taken.pages)
            // Loaded even when the view is at it: what it shows may be the browser's own page, that it did not load.
            pace.next = taken.next
            pace.restart()
        })
    }

    // A run Rust opened: the bar follows it, `pages` of it kept already.
    function begin(run, how, pages) {
        bar.problem = ""
        bar.end = null
        bar.leftOver = null
        bar.damaged = false
        bar.run = run
        bar.how = how
        bar.pages = pages
        bar.retried = false
        bar.away = false
        bar.giving = false
        bar.phase = "running"
    }

    implicitHeight: row.implicitHeight + 12
    color: bar.theme.surface
    border.color: bar.theme.line

    // Starts a capture of the page shown: "page" or "follow".
    function start(how) {
        if (bar.busy || bar.phase === "starting" || bar.phase === "ending" || bar.view === null || bar.bookmark === null)
            return
        bar.siteAddress = String(bar.view.url)
        bar.open("capture-start", { bookmark: bar.bookmark.id, how: how, address: String(bar.view.url) }, started => {
            if (started.problem !== "") {
                bar.phase = "rest"
                bar.problem = started.problem
                return
            }
            bar.begin(started.run, how, 0)
            // The page shown has loaded already: calm, then saved.
            settle.restart()
        })
    }

    // Stop: the page under way dropped, the pages before kept.
    function stop() {
        if (!bar.busy)
            return
        bar.finish("stop")
    }

    function finish(by) {
        settle.stop()
        loadLimit.stop()
        pace.stop()
        retry.stop()
        look.stop()
        bar.saving = ""
        const run = bar.run
        bar.ending = run
        bar.run = ""
        bar.phase = "ending"
        bar.call("capture-end", { run: run, by: by }, answer => {
            if (bar.ending === run)
                bar.over(JSON.parse(answer))
        })
    }

    function over(end) {
        bar.ending = ""
        bar.phase = "ended"
        bar.problem = end.step === "error" ? end.problem : ""
        bar.end = end.step === "error" ? null : end
        bar.run = ""
        bar.lookLeft()
        if (bar.end !== null)
            bar.ended(bar.end)
    }

    // The host: a load of the view began. A whole website's page gets `loadLimitMs` to end.
    function loadStarted() {
        if (bar.busy && bar.how === "site")
            loadLimit.restart()
    }

    // The host, for each main-frame navigation while a whole website runs: why the
    // view may not go there (another host, a private address), "" when it may.
    function navigationRefused(address) {
        if (!bar.busy || bar.how !== "site")
            return ""
        return bar.sioul.captureNavigationRefused(bar.siteAddress, address)
    }

    // The host: a load of the view ended (`ok`: it succeeded; a load stopped, or
    // a navigation refused, while a whole website runs, is a page that failed).
    function loaded(ok) {
        // The stop the limit asked, said after the next page began: that page keeps its limit (review of 0.2.6).
        if (!ok && bar.stoppedByLimit) {
            bar.stoppedByLimit = false
            return
        }
        loadLimit.stop()
        if (!bar.busy || bar.phase === "limit")
            return
        if (!ok) {
            if (bar.phase === "paused")
                return
            // A whole website: the page skipped, the run goes on.
            if (bar.how === "site") {
                bar.skipPage()
                return
            }
            if (bar.retried) {
                bar.finish("error")
                return
            }
            bar.retried = true
            retry.restart()
            return
        }
        bar.retried = false
        settle.restart()
    }

    // A whole website's page that did not load: skipped and counted by Rust, which says the next.
    function skipPage() {
        if (!bar.busy || bar.giving)
            return
        settle.stop()
        const run = bar.run
        bar.giving = true
        bar.call("capture-skip", { run: run }, answer => {
            bar.giving = false
            bar.stepped(run, JSON.parse(answer))
        })
    }

    // The view asked to save the page shown into the held folder.
    function save() {
        if (!bar.busy || bar.view === null || bar.giving)
            return
        bar.saves += 1
        bar.saving = bar.sioul.captureHold() + "/" + bar.run.replace(/[^0-9a-z-]/g, "-") + "-" + bar.saves + ".mhtml"
        bar.view.save(bar.saving, 2)
    }

    // The host: the archive asked is written (`ok`), or not; `written`, where the engine wrote it when it named it its own way.
    function saveDone(path, ok, written) {
        // A save no longer waited for (after Stop, a run ended) or one that failed: its file goes at once (review S5).
        if (path !== bar.saving || !bar.busy) {
            bar.call("capture-drop", { path: written || path }, null)
            return
        }
        bar.saving = ""
        if (!ok) {
            bar.call("capture-drop", { path: written || path }, null)
            bar.finish("error")
            return
        }
        const run = bar.run
        bar.giving = true
        bar.call("capture-page", { run: run, path: written || path, shown: String(bar.view.url) }, answer => {
            bar.giving = false
            bar.stepped(run, JSON.parse(answer))
        })
    }

    // What Rust said of a page given (`saveDone`), once answered.
    function stepped(run, step) {
        if (run !== bar.run) {
            // Stop asked meanwhile: the page that ended the run is its end.
            if (run === bar.ending && step.step === "ended")
                bar.over(step)
            return
        }
        if (!bar.busy)
            return
        if (step.step === "saved") {
            bar.pages = step.page
            bar.away = false
            bar.phase = "running"
            bar.pageKept()
            if (step.next) {
                pace.next = step.next
                pace.restart()
            }
        } else if (step.step === "challenge" || step.step === "elsewhere") {
            bar.phase = "paused"
            bar.away = step.step === "elsewhere"
            look.restart()
        } else if (step.step === "unchanged") {
            same.restart()
        } else if (step.step === "limit") {
            bar.pages = step.page
            bar.phase = "limit"
            bar.pageKept()
        } else if (step.step === "ended") {
            bar.over(step)
        } else {
            bar.problem = step.problem || ""
            bar.finish("error")
        }
    }

    // A page kept: a save still due of the page shown would give it twice
    // (a load that ended while it was saved, as the reload after a check
    // passed while the look saved it). The next save is the next page's.
    function pageKept() {
        settle.stop()
        same.stop()
        look.stop()
    }

    // "Go on for 200 more".
    function goOn() {
        if (bar.phase !== "limit")
            return
        const run = bar.run
        bar.call("capture-go-on", { run: run }, next => {
            if (run !== bar.run || bar.phase !== "limit")
                return
            if (next === "") {
                bar.finish("end")
                return
            }
            bar.phase = "running"
            pace.next = next
            pace.restart()
        })
    }

    // The view leaves (closed, another bookmark): a capture under way ends there, its pages kept.
    function leave() {
        bar.opening += 1
        if (bar.busy)
            bar.finish("closed")
    }

    Timer {
        id: settle

        interval: bar.settleMs
        onTriggered: bar.save()
    }
    Timer {
        id: pace

        property string next: ""

        interval: bar.paceMs
        onTriggered: {
            if (bar.phase !== "running" || bar.view === null)
                return
            // The same address, or one that differs after its # alone, would load nothing.
            const bare = address => String(address).split("#")[0]
            if (bare(bar.view.url) === bare(pace.next))
                bar.view.reload()
            else
                bar.view.url = pace.next
        }
    }
    Timer {
        id: retry

        interval: bar.retryMs
        onTriggered: {
            if (bar.busy && bar.view !== null)
                bar.view.url = String(bar.view.url)
        }
    }
    // A whole website's page that does not end loading: stopped, skipped, the run goes on.
    Timer {
        id: loadLimit

        interval: bar.loadLimitMs
        onTriggered: {
            if (!bar.busy || bar.how !== "site" || bar.phase !== "running")
                return
            if (bar.view !== null && bar.view.loading === true && typeof bar.view.stop === "function") {
                bar.stoppedByLimit = true
                bar.view.stop()
            }
            bar.skipPage()
        }
    }
    Timer {
        id: same

        interval: bar.sameMs
        onTriggered: bar.save()
    }
    // While paused: the page saved again now and then, in case the check passed without a new load.
    Timer {
        id: look

        interval: bar.challengeMs
        repeat: true
        onTriggered: {
            if (bar.phase === "paused" && bar.saving === "")
                bar.save()
        }
    }

    RowLayout {
        id: row

        anchors.fill: parent
        anchors.margins: 6
        anchors.leftMargin: bar.theme.gap
        anchors.rightMargin: bar.theme.gap
        spacing: 8

        // At rest. The last capture stopped before its end goes first; never while the page shown
        // still loads (its load's end would be taken for the next page's).
        Button {
            objectName: "captureLeft"
            visible: !bar.busy && bar.leftOver !== null
            enabled: bar.view !== null && bar.view.loading !== true
            text: bar.leftOver !== null ? bar.theme.plain(bar.sioul.textWith(bar.damaged ? "bookmarks-capture-again" : "bookmarks-capture-left", "n", String(bar.leftOver.page))) : ""
            onClicked: bar.goOnFromLeft(bar.damaged)
        }
        Button {
            objectName: "captureOne"
            visible: !bar.busy
            enabled: bar.view !== null && bar.bookmark !== null
            text: bar.sioul.text("bookmarks-capture-page")
            onClicked: bar.start("page")
        }
        Button {
            objectName: "captureList"
            visible: !bar.busy
            enabled: bar.view !== null && bar.bookmark !== null
            text: bar.sioul.text("bookmarks-capture-list")
            onClicked: bar.start("follow")
        }
        Button {
            objectName: "captureSite"
            visible: !bar.busy
            enabled: bar.view !== null && bar.bookmark !== null
            text: bar.sioul.text("bookmarks-capture-whole-site")
            onClicked: bar.start("site")
        }
        Label {
            objectName: "captureLine"
            Layout.fillWidth: true
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: bar.problem !== "" ? bar.theme.warm : (bar.phase === "paused" ? bar.theme.text : bar.theme.muted)
            text: {
                if (bar.problem !== "")
                    return bar.problem
                if (bar.phase === "running")
                    return bar.sioul.textWith("bookmarks-capture-running", "n", String(Math.max(1, bar.pages + 1)))
                if (bar.phase === "paused")
                    return bar.sioul.text(bar.away ? "bookmarks-capture-elsewhere" : "bookmarks-capture-challenge")
                if (bar.phase === "limit")
                    return bar.sioul.textWith("bookmarks-capture-limit", "n", String(bar.pages))
                if (bar.phase === "ended" && bar.end !== null)
                    return bar.sioul.textArgs("bookmarks-capture-ended", JSON.stringify({ n: bar.end.pages, title: bar.bookmark ? bar.bookmark.title : "" })) + " " + bar.end.ended
                return bar.bookmark !== null ? bar.sioul.textWith("bookmarks-capture-into", "title", bar.bookmark.title) : ""
            }
        }
        Button {
            objectName: "captureGoOn"
            visible: bar.phase === "limit"
            text: bar.sioul.text("bookmarks-capture-go-on")
            onClicked: bar.goOn()
        }
        Button {
            objectName: "captureStop"
            visible: bar.busy
            text: bar.sioul.text("bookmarks-capture-stop")
            onClicked: bar.stop()
        }
        Button {
            objectName: "captureRead"
            visible: bar.phase === "ended" && bar.end !== null && bar.end.pages > 0
            text: bar.sioul.text("bookmarks-read")
            onClicked: bar.readAsked(bar.end.capture)
        }
        // A capture made in a site's sign-in: agents cannot read it until it is opened, here, once.
        Switch {
            id: agentsSwitch

            objectName: "captureAgents"
            visible: bar.phase === "ended" && bar.end !== null && bar.end.signed === true
            text: bar.theme.plain(bar.sioul.textWith("bookmarks-capture-signed", "site", bar.end && bar.end.site ? bar.end.site : ""))
            checked: bar.end !== null && bar.end.open === true
            onToggled: {
                const asked = checked
                bar.call("capture-set", { bookmark: bar.bookmark.id, id: bar.end.capture, what: asked ? "agents-open" : "agents-closed" }, problem => {
                    if (problem !== "") {
                        bar.problem = problem
                        agentsSwitch.checked = !asked
                    }
                })
            }
        }
    }

    Connections {
        target: bar.sioul

        function onBookmarksAnswered(ticket, answer) {
            const then = bar.waiting[ticket]
            if (then === undefined)
                return
            delete bar.waiting[ticket]
            then(answer)
        }
    }
}
