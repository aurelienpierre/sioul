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
        // In clear, a log of the rules' acts that lost lines.
        property bool mend: false
        property string behind: ""
        // How many more readings of the page find the logs still looked at.
        property int looks: 0
        property bool phone: false
        property var ways: []
        property string busy: ""
        property var result: null
        property var calls: []
        property bool prepared: false
        property bool kept: false
        // A phone whose store did not open, its key lost.
        property bool lost: false
        // What the writing of a code answers.
        property var saved: ({ ok: true, said: "store-way-code-saved" })
        // A sealing the person stopped for now (phonestore.rs).
        property bool stopped: false

        // The tick box's words as long as a phone finds them, larger text and all.
        property bool longWords: false

        // A key's own words, in a test of how they fit.
        property var words: ({})

        function text(key) {
            return mock.words[key] !== undefined ? mock.words[key] : mock.longWords && key === "store-first-code-kept" ? "I have written it down, ".repeat(8) : key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textCounted(key, n) {
            return key + ":" + n
        }
        // As storekey::code_group_is reads a group typed back, loosely.
        function codeGroupIs(code, group, typed) {
            const plain = s => String(s || "").replace(/[^a-z0-9]/gi, "").toUpperCase().replace(/O/g, "0").replace(/[IL]/g, "1")
            return plain(typed) !== "" && plain(code.split("-")[group]) === plain(typed)
        }
        function viewFlag(name) {
            return false
        }
        // A phone's clipboard, and its window kept from captures (Secrets.java).
        property bool marks: false
        property string copied: ""
        property bool guarded: false
        function copySecret(code) {
            if (mock.marks)
                mock.copied = code
            return mock.marks
        }
        function secretShown(on) {
            mock.guarded = on
        }
        function storePage() {
            const looking = mock.looks > 0
            mock.looks = Math.max(0, mock.looks - 1)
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
                mend: mock.mend && !looking,
                behind: mock.behind,
                looking: looking,
                prepared: mock.prepared ? { ready: mock.kept, ways: ["code"] } : null,
                busy: mock.busy,
                line: mock.busy === "" ? "" : mock.busy + " 3 of 8",
                said: "",
                closing: false,
                lost: mock.lost,
                way_back: mock.lost && mock.busy === "",
                why: "",
                stoppable: mock.busy === "sealing",
                go_on: mock.stopped && mock.busy === "",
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
            // Another each time, as made.
            return mock.calls.filter(c => c === "code").length % 2 === 1 ? "ABCD-EFGH-JKMN-PQRS" : "TVWX-0123-4567-89YZ"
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
            mock.note("again")
            return false
        }
        function openAgainHere(way, typed) {
            mock.note("open:" + way + ":" + typed)
            mock.result = { ok: false, said: "store-wrong-code" }
            return true
        }
        function sealStop() {
            mock.note("stop")
            mock.busy = ""
            mock.stopped = true
        }
        function sealGoOn() {
            mock.note("go-on")
            mock.busy = "sealing"
            mock.stopped = false
            return true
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
        function saveRecoveryCode(url, code, pdf) {
            mock.note("save:" + url + ":" + code + ":" + pdf)
            return JSON.stringify(mock.saved)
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
        // `storesettings::versions`: two files, one taken out since.
        function storeVersions(json) {
            const asked = JSON.parse(json)
            mock.note("versions:" + asked.verb + ":" + (asked.path || asked.filter || "") + ":" + (asked.id || ""))
            switch (asked.verb) {
            case "list":
                return JSON.stringify({ more: "", files: [
                    { path: "config/config.toml", name: "config.toml", folder: "config", when: "10:20", count: "2 versions", there: true },
                    { path: "data/documents/plan.md", name: "plan.md", folder: "data/documents", when: "09:00", count: "One version", there: false }
                ].filter(f => f.path.indexOf(asked.filter) >= 0) })
            case "versions":
                return JSON.stringify({ versions: [{ id: "7", when: "10:10", size: "2 KB" }, { id: "5", when: "09:10", size: "1 KB" }] })
            case "read":
                return JSON.stringify({ text: "theme = \"dark\"" })
            }
            return JSON.stringify({ said: "store-versions-back" })
        }
    }

    Component {
        id: fieldMenu

        FieldMenu {}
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

    FontLoader {
        id: dyslexic

        source: "../../fonts/OpenDyslexic-Regular.otf"
    }

    Component {
        id: codeAlone

        RecoveryCode {
            width: 412
            sioul: mock
            theme: phoneTheme
            code: "ABCD-EFGH-JKMN-PQRS"
        }
    }

    TestCase {
        name: "StorePage"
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
        // The code's two groups typed back, as whoever holds a true copy does.
        function typeBack(card) {
            const shown = inCard(card, "storeCodeText").parent
            const groups = shown.code.split("-")
            inCard(card, "storeCodeMidst").text = groups[shown.asked].toLowerCase()
            inCard(card, "storeCodeLast").text = groups[groups.length - 1]
        }
        function shownText(item, text) {
            return walk(item, i => showing(i) && i.text !== undefined && String(i.text).indexOf(text) >= 0, []).length > 0
        }

        function init() {
            mock.sealed = false
            mock.phone = false
            mock.longWords = false
            mock.ways = []
            mock.busy = ""
            mock.result = null
            mock.calls = []
            mock.prepared = false
            mock.kept = false
            mock.stopped = false
            mock.mend = false
            mock.behind = ""
            mock.lost = false
            mock.saved = { ok: true, said: "store-way-code-saved" }
        }

        // A phone's sealing under way: Stop for now while it runs; stopped, Go on, which
        // offers Stop for now again (TODO §1 item 8).
        function test_a_sealing_stops_for_now_and_goes_on() {
            mock.sealed = true
            mock.phone = true
            mock.busy = "sealing"
            const page = createTemporaryObject(phonePage, root)
            verify(showing(named(page, "storeStop")), "Stop for now while it seals")
            verify(!showing(named(page, "storeGoOn")))
            named(page, "storeStop").clicked()
            compare(mock.calls, ["stop"])
            page.look()
            verify(!showing(named(page, "storeStop")))
            verify(showing(named(page, "storeGoOn")), "stopped: Go on")
            named(page, "storeGoOn").clicked()
            compare(mock.calls, ["stop", "go-on"])
            page.look()
            verify(showing(named(page, "storeStop")), "going on: Stop for now again")
            verify(!showing(named(page, "storeGoOn")))
        }

        // In clear: said, what stays in clear named with its folders, the sealing offered,
        // no ways back nor copy nor check (there is nothing sealed to act on).
        function test_the_calm_view_in_clear() {
            const page = createTemporaryObject(computerPage, root)
            compare(named(page, "storeState").text, "store-state-clear")
            verify(shownText(page, "/home/someone/Notes"), "the notes' folder, in clear")
            verify(showing(named(page, "storeSealOpen")), "the sealing offered")
            verify(!showing(named(page, "storeUnsealOpen")))
            for (const part of ["storeWays", "storeCopy", "storeCheck", "storeOpens"])
                verify(!showing(named(page, part)), part + ": nothing sealed, nothing to show")
        }

        // The sealing: Seal now waits for a code made and said kept; a code made again is to be
        // said kept again; Cancel lets the prepared sealing go.
        function test_seal_now_waits_for_the_recovery_code_said_kept() {
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            compare(mock.calls, ["prepare"])
            const main = inCard(card, "dialogMain")
            verify(!main.enabled, "no code yet: Seal now waits")
            inCard(card, "storeSealCodeMake").clicked()
            compare(inCard(card, "storeCodeText").text, "ABCD- EFGH- JKMN- PQRS", "the code shown once, in the card")
            verify(showing(inCard(card, "storeCodeCopy")) && showing(inCard(card, "storeCodeSave")) && showing(inCard(card, "storeCodePrint")))
            verify(!main.enabled, "shown, not said kept")
            const kept = inCard(card, "storeSealCodeKept")
            verify(!kept.enabled, "not said kept before it is read from the person's copy")
            // One group wrong, or the end that a cut code lacks: not kept.
            typeBack(card)
            inCard(card, "storeCodeLast").text = "PQRT"
            verify(!kept.enabled && showing(inCard(card, "storeCodeProveNot")), "the last group wrong, said")
            inCard(card, "storeCodeLast").text = ""
            verify(!kept.enabled, "the last group missing")
            typeBack(card)
            verify(kept.enabled && !showing(inCard(card, "storeCodeProveNot")))
            kept.toggle()
            kept.toggled()
            verify(main.enabled, "said kept: Seal now")
            inCard(card, "storeCodeLast").text = "PQRT"
            verify(!main.enabled, "changed since: not kept")
            inCard(card, "storeSealCodeMake").clicked()
            verify(!main.enabled && !kept.enabled, "a new code: to be read back and said kept again")
            compare(inCard(card, "storeCodeLast").text, "")
            typeBack(card)
            kept.toggle()
            kept.toggled()
            main.clicked()
            compare(mock.calls, ["prepare", "code", "confirm", "code", "confirm", "seal-passphrase:none", "seal-now"])
            tryVerify(() => !card.opened, 2000, "the card closes; the progress shows on the page")
            tryVerify(() => showing(named(page, "storeProgress")), 2000)
        }

        // On a phone, a recovery code is read whole in the card that shows it: its long tick box
        // wraps, and nothing of the block goes past the card's sections (the code's end was cut).
        function test_the_recovery_code_is_read_whole_on_a_phone() {
            mock.phone = true
            mock.longWords = true
            const page = createTemporaryObject(phonePage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            inCard(card, "storeSealCodeMake").clicked()
            wait(50)
            const room = card.contentItem.availableWidth
            for (const name of ["storeCodeText", "storeSealCodeKept"]) {
                const item = inCard(card, name)
                verify(showing(item), name)
                const end = item.mapToItem(card.contentItem, 0, 0).x + item.width
                verify(end <= room + 0.5, name + " ends at " + Math.round(end) + " in " + Math.round(room))
            }
            card.close()
        }

        // A code said written only once it was read back: then nothing is typed; a writing that
        // failed says why, never « it is in the file », and the groups are still asked.
        function test_a_code_not_written_is_never_said_written_data() {
            return [{ tag: "text", pdf: false }, { tag: "page", pdf: true }]
        }
        function test_a_code_not_written_is_never_said_written(data) {
            mock.phone = true
            const page = createTemporaryObject(phonePage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            inCard(card, "storeSealCodeMake").clicked()
            verify(showing(inCard(card, "storeSealPhoneCode")), "where a phone takes the code, said")
            const shown = inCard(card, "storeCodeText").parent
            const kept = inCard(card, "storeSealCodeKept")
            const url = "content://com.android.externalstorage.documents/document/primary%3ADownload%2Fx.pdf"
            mock.saved = { ok: false, said: "store-way-code-not-saved-why" }
            data.pdf ? shown.printed(url) : shown.save(url)
            compare(mock.calls[mock.calls.length - 1], "save:" + url + ":ABCD-EFGH-JKMN-PQRS:" + (data.pdf ? "JVBERi0=" : ""), "handed whole, by its own address")
            compare(inCard(card, "storeCodeSaid").text, "store-way-code-not-saved-why")
            verify(!kept.enabled && showing(inCard(card, "storeCodeMidst")), "still to be read back")
            mock.saved = { ok: true, said: "store-way-code-saved" }
            data.pdf ? shown.printed(url) : shown.save(url)
            verify(kept.enabled, "written and read back")
            verify(!showing(inCard(card, "storeCodeMidst")), "nothing to type")
            compare(inCard(card, "storeCodeProve").text, "store-code-proven-file")
            // Written again over it, and failed: no copy is known to be left.
            mock.saved = { ok: false, said: "store-way-code-not-saved-why" }
            data.pdf ? shown.printed(url) : shown.save(url)
            verify(!kept.enabled && showing(inCard(card, "storeCodeMidst")), "asked back again")
            compare(inCard(card, "storeCodeProve").text, "store-code-prove")
            mock.saved = { ok: true, said: "store-way-code-saved" }
            data.pdf ? shown.printed(url) : shown.save(url)
            verify(kept.enabled, "written once more")
            inCard(card, "storeSealCodeMake").clicked()
            verify(!kept.enabled, "another code: that file holds the one before")
            card.close()
        }

        // In French and in a wide font, a button longer than the phone's page takes another line:
        // every word shows, inside the button's own frame, which stays within the page.
        function test_a_long_button_wraps_in_a_wide_font() {
            mock.phone = true
            mock.ways = [{ kind: "code", made: "1 Dec 2026" }]
            mock.words = { "store-code-new": "Faire un nouveau code de récupération…" }
            try {
                const page = createTemporaryObject(phonePage, root)
                const button = named(page, "storeCodeNew")
                tryCompare(button, "text", "Faire un nouveau code de récupération…")
                button.font.family = dyslexic.font.family
                button.font.pixelSize = 22
                waitForRendering(page)
                verify(button.implicitWidth > page.width, "longer than the page: " + button.implicitWidth)
                verify(button.mapToItem(page, button.width, 0).x <= page.width + 0.5)
                const words = walk(button, i => i.truncated !== undefined && String(i.text).indexOf("Faire") === 0, [])[0]
                verify(words !== undefined, "its words")
                verify(!words.truncated && words.lineCount > 1 && words.contentWidth <= words.width + 0.5, "whole: " + words.lineCount + " lines")
                const at = words.mapToItem(button, 0, 0).y
                verify(at >= button.topInset && at + words.contentHeight <= button.height - button.bottomInset + 0.5, "inside its frame")
            } finally {
                mock.words = {}
            }
        }

        // On the printed page every text says its size, in points, none too small to be read.
        function test_the_printed_code_reads_on_paper() {
            const shown = createTemporaryObject(codeAlone, root)
            shown.printed("content://x/code.pdf")
            let page = ""
            for (let i = 0; i < shown.resources.length; ++i)
                if (Array.isArray(shown.resources[i].written) && shown.resources[i].written.length === 1)
                    page = shown.resources[i].written[0]
            verify(page.indexOf("ABCD- EFGH") > 0, page)
            const sizes = []
            for (const open of page.match(/<(p|h\d)[^>]*>/g)) {
                const size = /font-size: (\d+)pt/.exec(open)
                verify(size !== null, "no size of its own: " + open)
                sizes.push(Number(size[1]))
            }
            compare(sizes, [18, 12, 20])
        }

        // No line of the code ends inside a group, whatever the phone's width.
        function test_a_code_is_copied_marked_and_kept_from_captures() {
            mock.phone = true
            mock.marks = true
            const page = createTemporaryObject(phonePage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            verify(!mock.guarded, "nothing shows yet")
            inCard(card, "storeSealCodeMake").clicked()
            verify(mock.guarded, "while it shows")
            inCard(card, "storeCodeCopy").clicked()
            compare(mock.copied, "ABCD-EFGH-JKMN-PQRS", "by Android's marked copy")
            compare(inCard(card, "storeCodeSaid").text, "ui-copied")
            // Selected and copied from the text itself, by its menu: marked too.
            mock.copied = ""
            const text = inCard(card, "storeCodeText")
            text.selectAll()
            const menu = fieldMenu.createObject(text, { field: text })
            menu.itemAt(1).triggered()
            compare(mock.copied, "ABCD-EFGH-JKMN-PQRS", "the menu's Copy")
            menu.destroy()
            card.close()
            tryVerify(() => !mock.guarded, 2000, "no longer once the card is closed")
            mock.marks = false
        }

        // A phone's code that may lack its end is said, until a new one is kept.
        function test_a_code_that_may_be_cut_is_said() {
            mock.sealed = true
            mock.phone = true
            mock.ways = [{ kind: "code", made: "3 December 2026", sharing: false, card: "", cut: true }]
            const page = createTemporaryObject(phonePage, root)
            verify(showing(named(page, "storeCodeCut")))
            compare(named(page, "storeCodeCut").text, "store-code-may-be-cut")
            mock.ways = [{ kind: "code", made: "31 December 2026", sharing: false, card: "", cut: false }]
            page.look()
            verify(!showing(named(page, "storeCodeCut")), "a new one made")
        }

        function test_the_code_s_lines_end_between_groups() {
            const page = createTemporaryObject(phonePage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            card.code = "ABCD-EFGH-JKMN-PQRS-TVWX-YZ01-2345-6789-ABCD-EFGH-JKMN-PQRS-TVWX"
            const text = inCard(card, "storeCodeText")
            for (let width = 200; width <= 420; width += 7) {
                text.width = width
                verify(text.contentWidth <= width, "nothing hidden at " + width)
                for (let group = 0; group < 13; ++group)
                    compare(text.positionToRectangle(group * 6).y, text.positionToRectangle(group * 6 + 4).y, "group " + group + " on one line at " + width)
            }
            card.close()
        }

        // Starting again on a phone puts what is sealed out of reach: asked first.
        function test_starting_again_is_asked_first() {
            mock.phone = true
            mock.lost = true
            mock.calls = []
            const page = createTemporaryObject(phonePage, root)
            named(page, "storeStartAgain").clicked()
            const ask = named(page, "storeStartAgainAsk")
            tryVerify(() => ask.opened, 2000)
            compare(ask.sentence, "store-phone-start-again-sentence")
            compare(mock.calls.indexOf("again"), -1, "nothing done before the answer")
            ask.reject()
            compare(mock.calls.indexOf("again"), -1, "nothing done when refused")
            named(page, "storeStartAgain").clicked()
            tryVerify(() => ask.opened, 2000)
            ask.accept()
            verify(mock.calls.indexOf("again") >= 0, "done once accepted")
        }
        // Android lost the key: the code is typed on the page, whole in view, and a wrong one
        // stays there to be corrected; a passphrase only where one was kept.
        function test_a_way_back_is_typed_on_a_phone() {
            mock.phone = true
            const page = createTemporaryObject(phonePage, root)
            verify(!showing(named(page, "storeWayBack")), "nothing sealed: nothing asked")
            mock.lost = true
            page.look()
            const open = named(page, "storeBackCodeOpen")
            verify(showing(open) && !open.enabled)
            verify(!showing(named(page, "storeBackPassphrase")), "no passphrase kept")
            named(page, "storeBackCode").text = "ABCD EFGH"
            verify(open.enabled)
            open.clicked()
            compare(mock.calls, ["open:code:ABCD EFGH"])
            verify(showing(named(page, "storeBackSaid")))
            compare(named(page, "storeBackSaid").text, "store-wrong-code")
            compare(named(page, "storeBackCode").text, "ABCD EFGH", "still there, to correct")
            mock.ways = [{ kind: "passphrase", made: "", sharing: false, card: "", stale: false }]
            page.look()
            named(page, "storeBackPassphrase").text = "four long words of mine"
            named(page, "storeBackPassphraseOpen").clicked()
            compare(mock.calls[1], "open:passphrase:four long words of mine")
        }

        // The sealing's passphrase, typed twice: a slip keeps Seal now off.
        function test_the_sealing_s_passphrase_is_typed_twice() {
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            inCard(card, "storeSealCodeMake").clicked()
            typeBack(card)
            const kept = inCard(card, "storeSealCodeKept")
            kept.toggle()
            kept.toggled()
            const main = inCard(card, "dialogMain")
            verify(main.enabled, "no passphrase: optional")
            inCard(card, "storeSealPassphrase").text = "four long words of mine"
            verify(!main.enabled && showing(inCard(card, "storeSealPassphraseAgain")), "asked again")
            inCard(card, "storeSealPassphraseAgain").text = "four long words of nine"
            verify(!main.enabled && showing(inCard(card, "storeSealPassphraseMismatch")))
            inCard(card, "storeSealPassphraseAgain").text = "four long words of mine"
            verify(main.enabled)
            main.clicked()
            compare(mock.calls.slice(-2), ["seal-passphrase:given", "seal-now"])
            compare(inCard(card, "storeSealPassphraseAgain").text, "")
        }

        function test_letting_the_sealing_go_writes_nothing() {
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeSealOpen").clicked()
            const card = named(page, "storeSealCard")
            tryVerify(() => card.opened, 2000)
            inCard(card, "dialogCancel").clicked()
            tryVerify(() => !card.opened, 2000)
            compare(mock.calls, ["prepare", "drop"])
        }

        // Sealed: how it opens, with its card; the ways back; the passphrase changed only once the
        // current one is typed (or the keyring asked), the new one twice; its fields emptied once
        // sent, and the passphrase nowhere on the page.
        function test_the_passphrase_changes_with_a_proof() {
            mock.sealed = true
            mock.ways = [{ kind: "passphrase", made: "1 December 2026", sharing: false, card: "", stale: false }, { kind: "code", made: "1 December 2026", sharing: false, card: "", stale: false }]
            const page = createTemporaryObject(computerPage, root)
            compare(named(page, "storeState").text, "store-state-sealed")
            verify(showing(named(page, "storeOpens:keyring")), "how it opens: the keyring, in a list")
            named(page, "storeOpensDetails").clicked()
            const opens = named(page, "storeOpensCard")
            tryVerify(() => opens.opened, 2000)
            verify(shownText(opens.contentItem, "store-opens-keyring-details"))
            opens.close()
            named(page, "storePassphraseChange").clicked()
            const card = named(page, "storePassphraseCard")
            tryVerify(() => card.opened, 2000)
            const main = inCard(card, "dialogMain")
            const current = inCard(card, "storePassphraseCurrent")
            verify(showing(current), "the current one asked first")
            inCard(card, "storePassphraseNew").text = "a long new passphrase"
            inCard(card, "storePassphraseAgain").text = "a long new passphrase"
            verify(!main.enabled, "no proof yet")
            current.text = "the old long one"
            verify(main.enabled)
            inCard(card, "storePassphraseAgain").text = "a long new passphrasf"
            verify(!main.enabled, "the two differ")
            verify(showing(inCard(card, "storePassphraseMismatch")))
            inCard(card, "storePassphraseAgain").text = "a long new passphrase"
            main.clicked()
            compare(mock.calls, ["passphrase:the old long one>a long new passphrase"])
            compare(current.text, "", "emptied once sent")
            compare(inCard(card, "storePassphraseNew").text, "")
            compare(inCard(card, "storePassphraseAgain").text, "")
            tryVerify(() => showing(inCard(card, "storePassphraseSaid")), 2000)
            verify(!shownText(page, "a long new passphrase") && !shownText(card.contentItem, "a long new passphrase"), "never shown")
            // Forgotten: the keyring answers instead.
            card.close()
            mock.calls = []
            mock.result = null
            named(page, "storePassphraseChange").clicked()
            tryVerify(() => card.opened, 2000)
            walk(card.contentItem, i => i.objectName === "storePassphraseKeyring", [])[0].checked = true
            verify(!showing(inCard(card, "storePassphraseCurrent")))
            inCard(card, "storePassphraseNew").text = "another long passphrase"
            inCard(card, "storePassphraseAgain").text = "another long passphrase"
            inCard(card, "dialogMain").clicked()
            compare(mock.calls, ["passphrase:keyring>another long passphrase"])
        }

        // The last way back: what it costs said plainly, and Take out waits for your word.
        function test_the_last_way_back_goes_only_on_your_word() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "1 December 2026", sharing: false, card: "", stale: false }]
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCodeRemove").clicked()
            const card = named(page, "storeRemoveCard")
            tryVerify(() => card.opened, 2000)
            verify(showing(inCard(card, "storeRemoveLast")), "the last one: what it costs")
            const main = inCard(card, "dialogMain")
            verify(!main.enabled, "waits for your word")
            inCard(card, "storeRemoveAccept").checked = true
            verify(main.enabled)
            main.clicked()
            compare(mock.calls, ["remove:code:keyring:true"])
        }

        function test_a_way_back_that_is_not_the_last_goes_without_that_word() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "", sharing: false, card: "", stale: false }, { kind: "card", made: "", sharing: false, card: "0006:00000007", stale: true }]
            const page = createTemporaryObject(computerPage, root)
            verify(shownText(page, "store-way-card-stale-short"), "a stale key said")
            named(page, "storeCardRemove").clicked()
            const card = named(page, "storeRemoveCard")
            tryVerify(() => card.opened, 2000)
            verify(!showing(inCard(card, "storeRemoveLast")))
            inCard(card, "dialogMain").clicked()
            compare(mock.calls, ["remove:card:keyring:false"])
        }

        // A new recovery code: the old one said to stop first, then the new one shown once.
        function test_a_new_recovery_code_says_the_old_one_stops() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "1 December 2026", sharing: false, card: "", stale: false }]
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCodeNew").clicked()
            const card = named(page, "storeCodeCard")
            tryVerify(() => card.opened, 2000)
            verify(shownText(card.contentItem, "store-code-old-stops"))
            inCard(card, "dialogMain").clicked()
            compare(mock.calls, ["new-code"])
            compare(inCard(card, "storeCodeText").text, "WXYZ- 0123- 4567- 89AB")
            // Closed before it is said kept: let go, the old one still opens.
            card.close()
            tryVerify(() => !card.opened, 2000)
            compare(mock.calls, ["new-code", "drop-code"], "never kept unseen")
            compare(inCard(card, "storeCodeText").text, "", "gone with its card")
            // Made again, said kept, then kept: only then does the old one stop.
            named(page, "storeCodeNew").clicked()
            tryVerify(() => card.opened, 2000)
            inCard(card, "dialogMain").clicked()
            const main = inCard(card, "dialogMain")
            verify(!main.enabled, "kept only once said kept")
            const kept = inCard(card, "storeCodeKept")
            verify(!kept.enabled, "the old one stops only for a new one read from the person's copy")
            typeBack(card)
            kept.toggle()
            verify(main.enabled)
            main.clicked()
            tryVerify(() => !card.opened, 2000)
            compare(mock.calls, ["new-code", "drop-code", "new-code", "keep-code"], "kept, and not let go after")
        }

        // A security key that opens nothing (stale) is no way back: taking out the last working one
        // asks your word (review of store-settings).
        function test_a_stale_key_leaves_the_last_working_way() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "", sharing: false, card: "", stale: false }, { kind: "card", made: "", sharing: false, card: "0006:00000007", stale: true }]
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCodeRemove").clicked()
            const card = named(page, "storeRemoveCard")
            tryVerify(() => card.opened, 2000)
            verify(showing(inCard(card, "storeRemoveLast")), "what it costs, said")
            verify(!inCard(card, "dialogMain").enabled, "not before your word")
            card.close()
        }

        // A copy in clear: the warning, a folder first, the clients' files when ticked, the counts said.
        function test_a_copy_in_clear() {
            mock.sealed = true
            mock.ways = [{ kind: "code", made: "", sharing: false, card: "", stale: false }]
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCopyOpen").clicked()
            const card = named(page, "storeCopyCard")
            tryVerify(() => card.opened, 2000)
            verify(showing(inCard(card, "storeCopyWarning")), "not sealed, said plainly")
            const main = inCard(card, "dialogMain")
            verify(!main.enabled, "a folder first")
            card.folder = "file:///media/safe/copy"
            inCard(card, "storeCopyClients").checked = true
            verify(main.enabled)
            main.clicked()
            compare(mock.calls, ["export:file:///media/safe/copy:true"])
            tryVerify(() => showing(inCard(card, "storeCopySaid")), 2000)
            compare(inCard(card, "storeCopySaid").text, "store-copy-done:12")
        }

        // The earlier versions: the files, one's versions, a version read, then put back; said in the
        // card, and a removed file says it is.
        function test_the_earlier_versions_are_read_and_put_back() {
            mock.sealed = true
            const page = createTemporaryObject(phonePage, root)
            named(page, "storeVersionsShow").clicked()
            const card = named(page, "storeVersionsCard")
            tryVerify(() => card.opened, 2000)
            const all = name => walk(card.contentItem, i => i.objectName === name && i.visible, [])
            tryVerify(() => card.read, 2000)
            compare(all("storeVersionsFile").length, 2)
            verify(all("storeVersionsFile")[1].Accessible.name.indexOf("store-versions-gone") > 0, "the one taken out")
            compare(all("storeVersionsBack").length, 0, "no version before a file is chosen")
            all("storeVersionsFile")[0].clicked()
            tryVerify(() => all("storeVersionsBack").length === 2, 2000)
            all("storeVersionsSee")[1].clicked()
            tryVerify(() => all("storeVersionsWords").length === 1, 2000)
            compare(all("storeVersionsWords")[0].text, "theme = \"dark\"")
            all("storeVersionsBack")[1].clicked()
            tryVerify(() => showing(inCard(card, "storeVersionsSaid")), 2000)
            verify(mock.calls.indexOf("versions:restore:config/config.toml:5") > 0, JSON.stringify(mock.calls))
            compare(card.openPath, "config/config.toml", "its versions, read again")
            const filter = inCard(card, "storeVersionsFilter")
            filter.text = "plan"
            card.list()
            tryVerify(() => all("storeVersionsFile").length === 1, 2000)
        }

        // The check at once; the mending behind a confirmation.
        function test_the_check_and_the_mending() {
            mock.sealed = true
            const page = createTemporaryObject(computerPage, root)
            named(page, "storeCheckNow").clicked()
            compare(mock.calls, ["check:false"])
            named(page, "storeCheckRepair").clicked()
            compare(mock.calls, ["check:false"], "nothing mended before the confirmation")
            const ask = walk(page, i => i.confirmed !== undefined && i.ask !== undefined, [])[0]
            tryVerify(() => ask.opened, 2000)
            ask.accept()
            compare(mock.calls, ["check:false", "check:true"])
        }

        // Files read as an earlier version: said above the check's own words, which stay.
        function test_files_read_as_an_earlier_version_are_said() {
            mock.sealed = true
            mock.behind = "2 files are read as an earlier version."
            const page = createTemporaryObject(computerPage, root)
            const said = () => named(page, "storeCheck").notes.filter(n => n).map(n => n.text)
            compare(said()[0], mock.behind)
            compare(said().length, 2)
            mock.behind = ""
            const plain = createTemporaryObject(computerPage, root)
            compare(named(plain, "storeCheck").notes.filter(n => n).length, 1)
        }

        // In clear, while the rules' record lost lines: the mending alone, behind its own
        // confirmation; no check of every file, there being no store.
        function test_the_rules_record_mended_in_clear() {
            mock.mend = true
            const page = createTemporaryObject(computerPage, root)
            verify(showing(named(page, "storeCheck")) && !showing(named(page, "storeCheckNow")))
            compare(named(page, "storeCheck").notes[0].text, "store-mend-help")
            named(page, "storeCheckRepair").clicked()
            compare(mock.calls, [], "nothing mended before the confirmation")
            const ask = walk(page, i => i.confirmed !== undefined && i.ask !== undefined, [])[0]
            tryVerify(() => ask.opened, 2000)
            ask.accept()
            compare(mock.calls, ["check:true"])
        }

        // The logs are read off the window's thread: the page asks again until that is done, then
        // offers the mending; nothing asked any more after that.
        function test_the_mending_is_offered_once_the_logs_are_read() {
            mock.mend = true
            mock.looks = 2
            const page = createTemporaryObject(computerPage, root)
            verify(!showing(named(page, "storeCheck")), "not known yet")
            tryVerify(() => showing(named(page, "storeCheck")), 5000)
            compare(mock.looks, 0)
            mock.looks = 5
            wait(700)
            compare(mock.looks, 5, "not asked again")
            mock.looks = 0
        }

        // The page at a computer's width and at a phone's, sealed and in clear: nothing shown past
        // its right edge (words wrap); on a phone, Android's keystore is how it opens.
        function test_nothing_passes_the_right_edge_data() {
            return [{ tag: "computer, in clear", phone: false, sealed: false }, { tag: "computer, sealed", phone: false, sealed: true }, { tag: "phone, in clear", phone: true, sealed: false }, { tag: "phone, sealed", phone: true, sealed: true }]
        }
        function test_nothing_passes_the_right_edge(data) {
            mock.phone = data.phone
            mock.sealed = data.sealed
            mock.ways = data.sealed ? [{ kind: "passphrase", made: "1 December 2026", sharing: true, card: "", stale: false }, { kind: "card", made: "", sharing: false, card: "0006:00000007", stale: true }] : []
            const page = createTemporaryObject(data.phone ? phonePage : computerPage, root)
            wait(50)
            const edge = page.width
            const over = walk(page, i => showing(i) && i.width > 0 && i.mapToItem(page, 0, 0).x + i.width > edge + 0.5, [])
            compare(over.map(i => (i.objectName || i.text || String(i)) + " ends at " + Math.round(i.mapToItem(page, 0, 0).x + i.width)).join("; "), "", "nothing past " + edge)
            if (data.sealed)
                verify(showing(named(page, data.phone ? "storeOpens:keystore" : "storeOpens:keyring")))
        }
    }
}
