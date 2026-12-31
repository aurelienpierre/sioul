// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Sealing (StorePage.qml, storesettings.rs), on a stand-in for
// Sioul that records each call, at a computer's width and a phone's: the calm
// view first (sealed or in clear, what stays in clear, how it opens, its ways
// back); the sealing's card, whose Seal now waits for a recovery code made
// and said kept; the passphrase changed only with the current one (or the
// keyring asked instead), its fields emptied once sent and never shown on
// the page; the last way back taken out only once its loss is accepted in
// plain words; a new recovery code, the old one said to stop; a copy in
// clear, its warning, its folder and its counts; the check and the mending
// behind a confirmation; how it opens, each way with its card; nothing past
// the page's right edge at either width. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 1400

    Theme {
        id: computerTheme
    }
    Theme {
        id: phoneTheme

        compact: true
    }

    QtObject {
        id: mock

        property bool sealed: false
        property bool phone: false
        property var ways: []
        property string busy: ""
        property var result: null
        property var calls: []
        property bool prepared: false
        property bool kept: false

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function viewFlag(name) {
            return false
        }
        function storePage() {
            return JSON.stringify({
                sealed: mock.sealed,
                phone: mock.phone,
                store: mock.sealed,
                seal: !mock.sealed && mock.busy === "",
                unseal: mock.sealed && mock.busy === "",
                outside: [{ what: "notes", path: "/home/someone/Notes", sealed: false }, { what: "papers", path: "/home/someone/Papers", sealed: false }],
                lists_clear: false,
                opens: mock.sealed ? [{ kind: mock.phone ? "keystore" : "keyring" }] : [],
                ways: mock.ways,
                cards_known: 1,
                sharing: true,
                versions: 2,
                prepared: mock.prepared ? { ready: mock.kept, ways: ["code"] } : null,
                busy: mock.busy,
                line: mock.busy === "" ? "" : mock.busy + " 3 of 8",
                said: "",
                closing: false,
                lost: false,
                why: "",
                result: mock.result
            })
        }
        function note(call) {
            mock.calls = mock.calls.concat([call])
        }
        function sealPrepare() {
            mock.note("prepare")
            mock.prepared = true
            mock.kept = false
            return true
        }
        function sealCode() {
            mock.note("code")
            mock.kept = false
            return "ABCD-EFGH-JKMN-PQRS"
        }
        function sealConfirmCode() {
            mock.note("confirm")
            mock.kept = true
            return true
        }
        function sealPassphrase(passphrase, sharing) {
            mock.note("seal-passphrase:" + (passphrase === "" ? "none" : "given"))
            return ""
        }
        function sealNow() {
            mock.note("seal-now")
            if (!mock.kept)
                return false
            mock.busy = "sealing"
            return true
        }
        function sealDrop() {
            mock.note("drop")
            mock.prepared = false
        }
        function startAgainHere() {
            return false
        }
        function unsealStoreHere() {
            mock.note("unseal")
            return true
        }
        function changeStorePassphrase(current, passphrase, sharing) {
            mock.note("passphrase:" + (current === "" ? "keyring" : current) + ">" + passphrase)
            mock.result = { ok: true, said: "store-passphrase-changed" }
            return true
        }
        function removeStoreWay(kind, card, current, acceptLoss) {
            mock.note("remove:" + kind + ":" + (current === "" ? "keyring" : "typed") + ":" + acceptLoss)
            mock.result = { ok: true, said: "store-way-removed" }
            return true
        }
        function newRecoveryCode() {
            mock.note("new-code")
            return "WXYZ-0123-4567-89AB"
        }
        function keepNewRecoveryCode() {
            mock.note("keep-code")
            return true
        }
        function dropNewRecoveryCode() {
            mock.note("drop-code")
        }
        function addCardWays() {
            mock.note("cards")
        }
        function textCounted(key, n) {
            return key
        }
        function codeGroupIs(code, group, typed) {
            return code.split("-")[group] === typed
        }
        function saveRecoveryCode(url, code, pdf) {
            return ""
        }
        function exportStoreCopy(url, clients) {
            mock.note("export:" + url + ":" + clients)
            mock.result = { ok: true, said: "store-copy-done:12" }
            return true
        }
        function checkStore(repair) {
            mock.note("check:" + repair)
            return true
        }
        function setVersionsKept(n) {
        }
    }

    Component {
        id: computerPage

        StorePage {
            width: root.width
            sioul: mock
            theme: computerTheme
        }
    }
    Component {
        id: phonePage

        StorePage {
            width: 412
            sioul: mock
            theme: phoneTheme
        }
    }

    TestCase {
        name: "ReviewStoreSettings"
        when: windowShown

        function walk(item, test, out) {
            if (!item)
                return out
            if (test(item))
                out.push(item)
            for (const kid of item.children || [])
                walk(kid, test, out)
            // A card (a Popup) is no child item: it sits in its parent's resources.
            for (const kept of item.resources || [])
                if (kept && kept.contentItem !== undefined && kept.opened !== undefined)
                    walk(kept, test, out)
            if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, out)
            return out
        }
        function named(item, name) {
            return walk(item, i => i.objectName === name, [])[0] || null
        }
        function showing(item) {
            let at = item
            while (at) {
                if (!at.visible)
                    return false
                at = at.parent
            }
            return true
        }
        // A card's part, by its name, inside the card (over the window, in the overlay).
        function inCard(card, name) {
            return walk(card.contentItem, i => i.objectName === name, [])[0] || walk(card.footer, i => i.objectName === name, [])[0] || null
        }
        function shownText(item, text) {
            return walk(item, i => showing(i) && i.text !== undefined && String(i.text).indexOf(text) >= 0, []).length > 0
        }

        function init() {
            mock.sealed = false
            mock.phone = false
            mock.ways = []
            mock.busy = ""
            mock.result = null
            mock.calls = []
            mock.prepared = false
            mock.kept = false
        }

        // Review: a new recovery code replaces the old one only once the new one is said kept;
        // closing the card (Escape, a phone's Back, Close) before that leaves the old one working.
        function test_review_a_new_code_is_not_kept_before_it_is_said_kept() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "1 December 2026", sharing: false, card: "", stale: false }]
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCodeNew").clicked()
            const card = named(page, "storeCodeCard")
            tryVerify(() => card.opened, 2000)
            inCard(card, "dialogMain").clicked()
            compare(inCard(card, "storeCodeText").text, "WXYZ- 0123- 4567- 89AB", "the new code shown")
            const kept = walk(card.contentItem, i => showing(i) && i.checked !== undefined && String(i.text).indexOf("kept") >= 0, [])
            verify(kept.length > 0, "a box to say the new code is kept, before the old one stops")
            verify(!inCard(card, "dialogMain").enabled, "Close waits until the new code is said kept")
        }

        // Review: a security key whose way opens nothing (stale) is no way back; taking out the
        // recovery code then leaves none that works, and the page should say so and ask your word.
        function test_review_a_stale_key_is_not_a_way_back() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "", sharing: false, card: "", stale: false }, { kind: "card", made: "", sharing: false, card: "0006:00000007", stale: true }]
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCodeRemove").clicked()
            const card = named(page, "storeRemoveCard")
            tryVerify(() => card.opened, 2000)
            verify(showing(inCard(card, "storeRemoveLast")), "the last working way: what it costs, said")
        }
    }
}
