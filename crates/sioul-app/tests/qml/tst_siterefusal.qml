// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A site that refuses Sioul's view of it (SiteRefusal.qml, the band above a
// site's view on a computer): a main frame answered 403 is said once, with
// three steps; the site's own requests refused are counted, their status
// alone, past five in ten seconds; the check from Sioul says the engine or
// the address; a site kept in the browser stays so until the web engine
// changes. On a stand-in for Sioul whose words are their keys and
// arguments; the loads given as Qt WebEngine gives them (its enums), no page
// loaded. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import QtWebEngine
import "../../qml"

Item {
    id: root

    width: 412
    height: 600

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + name + "=" + value
        }
        function textArgs(key, args) {
            const given = JSON.parse(args)
            return key + " " + Object.keys(given).sort().map(k => k + "=" + given[k]).join(" ")
        }
    }

    Component {
        id: bandKind

        SiteRefusal {
            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    // Made up: no real site.
    readonly property var chat: ({ id: "chat", name: "Example Chat", url: "https://chat.example.org/app" })
    readonly property var mail: ({ id: "mail", name: "Example Mail", url: "https://mail.example.org/" })

    function refusedLoad(code) {
        return { status: WebEngineView.LoadFailedStatus, errorDomain: WebEngineLoadingInfo.HttpStatusCodeDomain, errorCode: code }
    }

    TestCase {
        id: test

        name: "SiteRefusal"
        when: windowShown

        function find(item, name) {
            if (item.objectName === name)
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i], name)
                if (found !== null)
                    return found
            }
            return null
        }

        function test_a_refused_main_frame_says_it_once_and_offers_three_steps() {
            const band = createTemporaryObject(bandKind, root, { site: root.chat })
            verify(!band.visible, "nothing to say before a load")
            band.loaded(root.chat, { status: WebEngineView.LoadStartedStatus, errorDomain: WebEngineLoadingInfo.NoErrorDomain, errorCode: 0 })
            band.loaded(root.chat, root.refusedLoad(403))
            verify(band.visible)
            compare(find(band, "siteRefusedLine").text, "site-refused answer=site-answer status=403 site=Example Chat")
            for (const name of ["siteRefusedReload", "siteRefusedCheck", "siteRefusedBrowser"])
                verify(find(band, name).visible, name)
            verify(!find(band, "siteOutsideHere").visible)
            // Said once per load: a second refusal of the same load changes nothing.
            band.loaded(root.chat, root.refusedLoad(429))
            compare(band.refused.chat.status, 403)
            // Another error is not a refusal: a missing page, a network away.
            band.loaded(root.mail, root.refusedLoad(404))
            band.loaded(root.mail, { status: WebEngineView.LoadFailedStatus, errorDomain: WebEngineLoadingInfo.ConnectionErrorDomain, errorCode: -102 })
            verify(band.refused.mail === undefined)
            // The next load starts afresh.
            band.loaded(root.chat, { status: WebEngineView.LoadStartedStatus, errorDomain: WebEngineLoadingInfo.NoErrorDomain, errorCode: 0 })
            verify(!band.visible)
            band.loaded(root.chat, { status: WebEngineView.LoadSucceededStatus, errorDomain: WebEngineLoadingInfo.HttpStatusCodeDomain, errorCode: 200 })
            verify(!band.visible, "a page that came says nothing")
        }

        function test_each_step_is_one_press() {
            const band = createTemporaryObject(bandKind, root, { site: root.chat })
            const reload = createTemporaryObject(spyKind, test, { target: band, signalName: "reloadAsked" })
            const check = createTemporaryObject(spyKind, test, { target: band, signalName: "checkAsked" })
            const browser = createTemporaryObject(spyKind, test, { target: band, signalName: "browserAsked" })
            band.loaded(root.chat, root.refusedLoad(503))
            waitForRendering(band)
            mouseClick(find(band, "siteRefusedReload"))
            mouseClick(find(band, "siteRefusedCheck"))
            mouseClick(find(band, "siteRefusedBrowser"))
            compare([reload.count, check.count, browser.count], [1, 1, 1])
            compare(reload.signalArguments[0][0], "chat")
            // The check asked: its button waits for the answer.
            compare(band.refused.chat.check, "asking")
            verify(!find(band, "siteRefusedCheck").enabled)
            compare(find(band, "siteRefusedCheck").text, "site-refused-checking")
        }

        function test_five_refused_resources_mark_the_site_and_keep_no_text() {
            const band = createTemporaryObject(bandKind, root, { site: root.chat })
            const start = 1000000
            for (let i = 0; i < 4; i++)
                band.partRefused(root.chat, 403, start + i * 1000)
            verify(!band.visible, "four are not enough")
            // Older than ten seconds: forgotten.
            band.partRefused(root.chat, 403, start + 15000)
            verify(!band.visible, "the first four are past their ten seconds")
            for (let i = 1; i < 4; i++)
                band.partRefused(root.chat, "403", start + 15000 + i * 500)
            verify(!band.visible)
            band.partRefused(root.chat, 200, start + 17000)
            band.partRefused(root.chat, 404, start + 17000)
            verify(!band.visible, "an answer that is no refusal is not counted")
            band.partRefused(root.chat, 403, start + 17500)
            verify(band.visible)
            compare(find(band, "siteRefusedLine").text, "site-refused answer=site-answer status=403 site=Example Chat")
            // Only numbers are kept: a status and the times.
            compare(JSON.stringify(band.refused), JSON.stringify({ chat: { status: 403, check: null } }))
            verify(band.parts.chat.length <= band.partLimit)
            for (const t of band.parts.chat)
                compare(typeof t, "number")
            // A load's start forgets them.
            band.loaded(root.chat, { status: WebEngineView.LoadStartedStatus, errorDomain: WebEngineLoadingInfo.NoErrorDomain, errorCode: 0 })
            verify(band.parts.chat === undefined && band.refused.chat === undefined)
        }

        function test_the_check_says_the_engine_or_the_address() {
            const band = createTemporaryObject(bandKind, root, { site: root.chat, engine: { chromium: "140.0.7339.207", qt: "6.11.2" } })
            band.loaded(root.chat, root.refusedLoad(403))
            band.checking("chat")
            band.checked("chat", JSON.stringify({ status: 200, service: "", update: "system" }))
            compare(find(band, "siteCheckLine").text, "site-check-engine answer=site-answer status=200 site=Example Chat version=140 site-engine-update-system")
            band.checked("chat", JSON.stringify({ status: 200, service: "", update: "sioul" }))
            verify(find(band, "siteCheckLine").text.endsWith(" site-engine-update-sioul"))
            band.checked("chat", JSON.stringify({ status: 403, service: "Cloudflare", update: "system" }))
            compare(find(band, "siteCheckLine").text, "site-check-refused answer=site-answer-by service=Cloudflare status=403 site=Example Chat")
            band.checked("chat", JSON.stringify({ problem: true }))
            compare(find(band, "siteCheckLine").text, "site-check-failed site=Example Chat")
            verify(find(band, "siteCheckLine").visible)
            // An answer for a site not refused (its page started again meanwhile) says nothing.
            band.checked("mail", JSON.stringify({ status: 200, service: "", update: "system" }))
            verify(band.refused.mail === undefined)
        }

        function test_a_site_kept_outside_opens_the_browser_until_the_engine_changes() {
            const band = createTemporaryObject(bandKind, root, { site: root.chat })
            const here = createTemporaryObject(spyKind, test, { target: band, signalName: "hereAsked" })
            band.outside = { chat: "140.0.7339.207 6.11.2" }
            verify(band.keptOutside("chat"), "the engine not known yet: kept")
            band.engine = { chromium: "140.0.7339.207", qt: "6.11.2" }
            compare(band.engineId, "140.0.7339.207 6.11.2")
            verify(band.keptOutside("chat"), "the same engine")
            verify(!band.keptOutside("mail"))
            verify(band.visible)
            compare(find(band, "siteRefusedLine").text, "site-outside site=Example Chat")
            verify(!find(band, "siteRefusedReload").visible && find(band, "siteOutsideHere").visible)
            waitForRendering(band)
            mouseClick(find(band, "siteOutsideHere"))
            compare(here.count, 1)
            band.engine = { chromium: "141.0.7390.54", qt: "6.12.0" }
            verify(!band.keptOutside("chat"), "a new engine: tried in Sioul again")
            verify(!band.visible)
        }
    }

    Component {
        id: spyKind

        SignalSpy {}
    }
}
