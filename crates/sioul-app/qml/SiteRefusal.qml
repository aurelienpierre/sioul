// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A site that refuses Sioul's view of it (docs/sites.md, "A site that
// refuses the view"): its protection service answers the web engine 403,
// 429 or 503, the page included or only its own requests (a chat served by
// its service worker loads, then each of its calls is refused). Seen from
// the main frame's load (`loaded`, the view's loadingChanged) and from the
// site's own requests refused (`partRefused`, counted per site, past five
// in ten seconds; only their status is kept, never an address or a text).
// Said once per load, in a calm band above the view, with three steps, each
// one press: reload past the page's own cache (its service workers first),
// check from Sioul's own network door, open in the browser. A site opened
// in the browser stays so on this device, until the web engine changes
// (`outside`, Sioul's state file sites-outside.toml): the band then says so,
// with a press to open it in Sioul again. The state per site lives here,
// on the page: nothing global.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtWebEngine

Rectangle {
    id: band

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The site in view, or null.
    property var site: null
    // The sites' web engine, as its profile says it ({chromium, qt}), null until known.
    property var engine: null
    // The engine as the state file keeps it beside a site: "<Chromium> <Qt WebEngine>", "" unknown.
    readonly property string engineId: band.engine ? band.engine.chromium + " " + band.engine.qt : ""
    // Its first number, as the sentences name it: "140".
    readonly property string engineShown: band.engine ? String(band.engine.chromium).split(".")[0] : ""

    // What refuses a view: forbidden, too many requests, unavailable.
    readonly property var refusing: [403, 429, 503]
    // The site's own requests refused that mark it: this many within this long.
    readonly property int partLimit: 5
    readonly property int partWindow: 10 * 1000
    // Each site refused since its page last started, by id: {status, check}; `check`
    // null, "asking", or the check's answer ({status, service, update} or {problem}).
    property var refused: ({})
    // Each site's own requests refused lately, by id: their times alone.
    property var parts: ({})
    // The sites kept in the browser on this device, by id: the engine they were refused with.
    property var outside: ({})

    // The three steps, and the way back into Sioul, for the page to do.
    signal reloadAsked(string id)
    signal checkAsked(string id)
    signal browserAsked(string id)
    signal hereAsked(string id)

    // A main frame's load (the view's loadingChanged): a new page starts afresh; a page
    // answered 403, 429 or 503 (it comes as a failed load in the HTTP status's domain,
    // even with a body) marks its site.
    function loaded(site, info) {
        if (!site || !site.id || !info)
            return
        if (info.status === WebEngineView.LoadStartedStatus) {
            band.forget(site.id)
            return
        }
        if (info.status === WebEngineView.LoadFailedStatus && info.errorDomain === WebEngineLoadingInfo.HttpStatusCodeDomain && band.refusing.indexOf(info.errorCode) >= 0)
            band.mark(site.id, info.errorCode)
    }

    // One of the site's own requests answered `status` (its page's script, SitesPage.qml's
    // `refusedScript`): counted when it refuses, its time alone kept; past `partLimit`
    // within `partWindow`, the site is marked. `at`: now, unless a test says.
    function partRefused(site, status, at) {
        const code = Number(status)
        if (!site || !site.id || band.refusing.indexOf(code) < 0)
            return
        const now = at === undefined ? Date.now() : Number(at)
        const times = (band.parts[site.id] || []).filter(t => now - t < band.partWindow).concat([now]).slice(-band.partLimit)
        const next = Object.assign({}, band.parts)
        next[site.id] = times
        band.parts = next
        if (times.length >= band.partLimit)
            band.mark(site.id, code)
    }

    // Said once per load: a site already marked stays as it was said.
    function mark(id, status) {
        if (band.refused[id] !== undefined)
            return
        const next = Object.assign({}, band.refused)
        next[id] = { status: status, check: null }
        band.refused = next
    }

    // A site's page started again: nothing of the last one is said.
    function forget(id) {
        if (band.refused[id] === undefined && band.parts[id] === undefined)
            return
        const refused = Object.assign({}, band.refused)
        delete refused[id]
        band.refused = refused
        const parts = Object.assign({}, band.parts)
        delete parts[id]
        band.parts = parts
    }

    // The check from Sioul asked, then its answer (the backend's `site_checked`, JSON).
    function checking(id) {
        band.setCheck(id, "asking")
    }
    function checked(id, answer) {
        let said = null
        try {
            said = JSON.parse(answer)
        } catch (e) {
            said = { problem: true }
        }
        band.setCheck(id, said)
    }
    function setCheck(id, check) {
        if (band.refused[id] === undefined)
            return
        const next = Object.assign({}, band.refused)
        next[id] = { status: band.refused[id].status, check: check }
        band.refused = next
    }

    // Whether a site opens in the browser on this device: kept so with the engine
    // of now, or with any while the engine is not known yet.
    function keptOutside(id) {
        const kept = band.outside[id]
        return kept !== undefined && (band.engineId === "" || kept === band.engineId)
    }

    // "answer 403", or "answer 403 from Cloudflare" when the service is known.
    function answerOf(status, service) {
        return service ? band.sioul.textArgs("site-answer-by", JSON.stringify({ status: String(status), service: service })) : band.sioul.textArgs("site-answer", JSON.stringify({ status: String(status) }))
    }

    readonly property var said: band.site && band.site.id ? band.refused[band.site.id] || null : null
    readonly property bool outsideNow: band.site !== null && band.site.id !== undefined && band.keptOutside(band.site.id)
    readonly property var check: band.said && band.said.check && band.said.check !== "asking" ? band.said.check : null
    // The band's first line: kept in the browser, or refused.
    readonly property string sentence: !band.site ? ""
        : band.outsideNow ? band.sioul.textWith("site-outside", "site", band.site.name || "")
        : band.said ? band.sioul.textArgs("site-refused", JSON.stringify({ site: band.site.name || "", answer: band.answerOf(band.said.status, "") }))
        : ""
    // Its second line: what the check from Sioul found, with how the engine changes here.
    readonly property string checkLine: !band.check || band.outsideNow ? ""
        : band.check.problem ? band.sioul.textWith("site-check-failed", "site", band.site.name || "")
        : band.check.status >= 400 ? band.sioul.textArgs("site-check-refused", JSON.stringify({ site: band.site.name || "", answer: band.answerOf(band.check.status, band.check.service) }))
        : band.sioul.textArgs("site-check-engine", JSON.stringify({ site: band.site.name || "", answer: band.answerOf(band.check.status, ""), version: band.engineShown }))
          + " " + (band.check.update === "system" ? band.sioul.text("site-engine-update-system") : band.sioul.text("site-engine-update-sioul"))

    visible: band.sentence !== ""
    implicitHeight: band.visible ? lines.implicitHeight + 2 * band.theme.cardPadding : 0
    color: band.theme.surface
    border.color: band.theme.line
    radius: band.theme.radius

    ColumnLayout {
        id: lines

        anchors.fill: parent
        anchors.margins: band.theme.cardPadding
        spacing: band.theme.rowGap

        Label {
            objectName: "siteRefusedLine"
            Layout.fillWidth: true
            text: band.sentence
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: band.theme.text
        }
        Label {
            objectName: "siteCheckLine"
            visible: band.checkLine !== ""
            Layout.fillWidth: true
            text: band.checkLine
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: band.theme.muted
        }
        Flow {
            Layout.fillWidth: true
            spacing: band.theme.pillGap

            Button {
                objectName: "siteRefusedReload"
                visible: !band.outsideNow
                text: band.sioul.text("site-refused-reload")
                onClicked: band.reloadAsked(band.site.id)
            }
            Button {
                objectName: "siteRefusedCheck"
                visible: !band.outsideNow
                enabled: !(band.said && band.said.check === "asking")
                text: band.said && band.said.check === "asking" ? band.sioul.text("site-refused-checking") : band.sioul.text("site-refused-check")
                onClicked: {
                    band.checking(band.site.id)
                    band.checkAsked(band.site.id)
                }
            }
            Button {
                objectName: "siteRefusedBrowser"
                visible: !band.outsideNow
                text: band.sioul.text("site-refused-browser")
                onClicked: band.browserAsked(band.site.id)
            }
            Button {
                objectName: "siteOutsideHere"
                visible: band.outsideNow
                text: band.sioul.text("site-outside-here")
                onClicked: band.hereAsked(band.site.id)
            }
        }
    }
}
