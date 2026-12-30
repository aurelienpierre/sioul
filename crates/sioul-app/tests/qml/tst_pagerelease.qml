// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The pages let go (PageKeeper.qml; docs/qt-quick.md, "How pages live"), on six stand-in
// pages (PageStandIn.qml) with a delay of a fifth of a second: a tour of every page leaves
// the page shown and the one before it, no other; a page asked after it went is made again
// and the call reaches it, after what it gave as it went; two calls asked while a page loads
// come in their order; a page holding words typed in it, an open popup or its own reason
// stays; nothing goes while the documentation's pictures are taken. main.qml goes through
// the keeper (its text read: the window is not made in a test). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 400
    height: 300

    readonly property int count: 6
    property int page: 0

    Repeater {
        id: holders

        model: root.count

        Loader {
            required property int index

            width: 300
            height: 200
            visible: index === root.page
        }
    }

    function loaders() {
        const all = []
        for (let i = 0; i < root.count; i++)
            all.push(holders.itemAt(i))
        return all
    }

    Component {
        id: signalSpy

        SignalSpy {}
    }

    Component {
        id: keeperKind

        PageKeeper {
            shown: root.page
            delay: 200
            // Resolved here: a relative name is read from the keeper's folder (the window's, in Sioul).
            files: [0, 1, 2, 3, 4, 5].map(() => Qt.resolvedUrl("PageStandIn.qml"))
            given: index => ({ name: "page" + index })
        }
    }

    TestCase {
        name: "PageRelease"
        when: windowShown

        property var keeper: null

        function init() {
            root.page = 0
            for (let i = 0; i < root.count; i++) {
                holders.itemAt(i).asynchronous = false
                holders.itemAt(i).source = ""
            }
            keeper = createTemporaryObject(keeperKind, root, { loaders: root.loaders(), made: { 0: true } })
            verify(keeper !== null)
            keeper.makeAll()
            compare(keeper.madeNow(), [0], "the first page alone")
        }

        // Every page shown in turn, as the window's page is set: each made as it shows.
        function tour() {
            for (let i = 0; i < root.count; i++) {
                root.page = i
                keeper.make(i)
                verify(keeper.isMade(i), "page " + i + " made as it shows")
                wait(30)
            }
        }

        function test_a_tour_leaves_two_pages() {
            tour()
            tryCompare(keeper, "released", root.count - 2, 3000, "every page but two let go")
            compare(keeper.madeNow(), [root.count - 2, root.count - 1], "the page shown and the one before it")
            // Pages let go no longer hold their items.
            for (let i = 0; i < root.count - 2; i++)
                compare(holders.itemAt(i).item, null, "page " + i + " gone")
            // Back to the first: made again, and the one before it kept; the other goes after its delay.
            root.page = 0
            keeper.make(0)
            verify(keeper.isMade(0))
            tryCompare(keeper, "released", root.count - 1, 3000)
            compare(keeper.madeNow(), [0, root.count - 1])
        }

        function test_a_page_asked_after_it_went_is_made_again() {
            tour()
            tryCompare(keeper, "released", root.count - 2, 3000)
            compare(holders.itemAt(1).item, null)
            let reached = null
            verify(keeper.withPage(1, page => {
                reached = page
                page.hear("open")
            }), "this device has the page")
            verify(reached !== null, "made at once (a synchronous Loader) and called")
            compare(reached, holders.itemAt(1).item)
            compare(reached.heard, ["open"])
            compare(root.page, root.count - 1, "the page shown unchanged")
            // Asked, not shown: it goes again after its delay.
            tryCompare(keeper, "released", root.count - 1, 3000)
            compare(holders.itemAt(1).item, null)
            verify(!keeper.withPage(7, page => page.hear("nothing")), "no such page")
        }

        function test_what_a_page_gave_comes_back_before_the_call() {
            root.page = 1
            keeper.make(1)
            holders.itemAt(1).item.state = { open: "abc", tab: 2 }
            tour()
            tryCompare(keeper, "released", root.count - 2, 3000)
            keeper.withPage(1, page => page.hear("open"))
            compare(holders.itemAt(1).item.heard, ["restored:" + JSON.stringify({ open: "abc", tab: 2 }), "open"], "given back first, then the call")
        }

        function test_two_calls_while_a_page_loads_come_in_order() {
            root.page = 1
            const loader = holders.itemAt(3)
            loader.asynchronous = true
            verify(keeper.withPage(3, page => page.hear("one")))
            verify(keeper.withPage(3, page => page.hear("two")))
            compare(loader.status, Loader.Loading, "made asynchronously")
            compare(keeper.waiting[3].length, 2, "both wait while the page loads")
            tryCompare(loader, "status", Loader.Ready, 3000)
            tryVerify(() => loader.item.heard.length === 2, 3000)
            compare(loader.item.heard, ["one", "two"])
            // A third, once made: at once.
            keeper.withPage(3, page => page.hear("three"))
            compare(loader.item.heard, ["one", "two", "three"])
        }

        function test_words_typed_keep_their_page() {
            root.page = 1
            keeper.make(1)
            const page = holders.itemAt(1).item
            page.field.forceActiveFocus()
            verify(page.field.activeFocus)
            keyClick(Qt.Key_A)
            keyClick(Qt.Key_B)
            compare(page.field.text, "ab")
            tour()
            // The others let go first: never a fixed wait, which a slow machine fails (24 November 2026).
            tryCompare(keeper, "released", root.count - 3, 3000)
            verify(keeper.isMade(1), "the page with typed words kept")
            compare(holders.itemAt(1).item.field.text, "ab", "its words there")
            compare(keeper.madeNow(), [1, root.count - 2, root.count - 1])
            // The words taken back (the field as it was): it goes.
            holders.itemAt(1).item.field.text = ""
            tryVerify(() => !keeper.isMade(1), 3000, "let go once nothing typed is left")
        }

        // Words put in a field after the keyboard left it for something that is not a field (a
        // paste from the field's own menu, a button that fills it): heard, the page kept; once
        // another field took the keyboard, the first is no longer heard.
        function test_words_put_in_a_field_the_keyboard_left_keep_its_page() {
            root.page = 1
            keeper.make(1)
            const page = holders.itemAt(1).item
            page.field.forceActiveFocus()
            page.button.forceActiveFocus()
            verify(!page.field.activeFocus && page.button.activeFocus, "the keyboard on the button")
            page.field.text = "pasted"
            verify(keeper.typedIn(1), "heard after the keyboard left it")
            // Back to the same field: what it held before the paste still counts as before.
            page.field.forceActiveFocus()
            verify(keeper.typedIn(1), "still typed once the field has the keyboard again")
            tour()
            wait(600)
            verify(keeper.isMade(1), "the page kept for its words")
            holders.itemAt(1).item.field.text = ""
            tryVerify(() => !keeper.isMade(1), 3000, "let go once the words are taken back")
            // Another field takes the keyboard: the first one no longer heard.
            root.page = 2
            keeper.make(2)
            const next = holders.itemAt(2).item
            next.field.forceActiveFocus()
            next.other.forceActiveFocus()
            next.field.text = "set by the page itself"
            verify(!keeper.typedIn(2), "a field the keyboard left for another is not heard")
        }

        // A page, or a field, that keeps its typed words itself (saved as typed or when left, or
        // held by its own `keepMade` and `keptState`) says so: its words then hold nothing.
        function test_words_a_page_keeps_itself_do_not_hold_it() {
            root.page = 1
            keeper.make(1)
            const page = holders.itemAt(1).item
            page.field.forceActiveFocus()
            keyClick(Qt.Key_A)
            verify(keeper.typedIn(1), "typed")
            page.typedKept = true
            verify(!keeper.typedIn(1), "the page keeps them itself")
            tour()
            tryVerify(() => !keeper.isMade(1), 3000, "let go with its words safe")
        }

        function test_a_popup_s_typed_words_hold_while_it_shows() {
            root.page = 1
            keeper.make(1)
            const page = holders.itemAt(1).item
            page.popup.open()
            tryCompare(page.popup, "opened", true)
            page.popupField.forceActiveFocus()
            keyClick(Qt.Key_C)
            compare(page.popupField.text, "c")
            verify(keeper.typedIn(1), "typed over the page shown")
            page.popup.close()
            tryCompare(page.popup, "visible", false)
            verify(!keeper.typedIn(1), "closed: its words hold nothing")
        }

        function test_an_open_popup_keeps_its_page() {
            root.page = 2
            keeper.make(2)
            holders.itemAt(2).item.popup.open()
            tryCompare(holders.itemAt(2).item.popup, "opened", true)
            tour()
            wait(600)
            verify(keeper.isMade(2), "kept while its popup is open")
            holders.itemAt(2).item.popup.close()
            tryVerify(() => !keeper.isMade(2), 3000, "closed: let go")
        }

        // A form a Loader made the first time it was asked (Later.qml), open over another page.
        function test_a_form_made_later_and_open_keeps_its_page() {
            root.page = 2
            keeper.make(2)
            const later = holders.itemAt(2).item.later
            later.active = true
            later.item.open()
            tryCompare(later.item, "opened", true)
            tour()
            wait(600)
            verify(keeper.isMade(2), "kept while its form is open")
            holders.itemAt(2).item.later.item.close()
            tryVerify(() => !keeper.isMade(2), 3000, "closed: let go")
        }

        function test_a_page_s_own_reason_keeps_it() {
            root.page = 2
            keeper.make(2)
            holders.itemAt(2).item.keepMade = true
            tour()
            // Said once, then not looked at again until its `keepMade` changes (a page always kept,
            // as the Sites page on a computer, never wakes the window).
            tryVerify(() => keeper.quiet[2] === true, 3000, "waits for its reason to change")
            compare(keeper.keptSaid[2], "its own", "said once")
            verify(keeper.isMade(2), "kept for its own reason")
            compare(holders.itemAt(2).item.heard, [], "never asked to leave")
            holders.itemAt(2).item.keepMade = false
            tryVerify(() => !keeper.isMade(2), 3000)
            verify(keeper.quiet[2] === undefined && keeper.keptSaid[2] === undefined, "forgotten once let go")
        }

        // A page whose file fails to load never comes: its calls are dropped, said once, never
        // kept for ever.
        function test_a_page_that_fails_to_load_drops_its_calls() {
            const files = keeper.files.slice()
            files[5] = Qt.resolvedUrl("NoSuchPage.qml")
            keeper.files = files
            let called = false
            verify(keeper.withPage(5, () => called = true))
            tryVerify(() => keeper.waiting[5] === undefined, 3000, "its calls dropped")
            verify(!called, "never called")
            verify(keeper.failedSaid[5] === true, "said once")
        }

        // A page whose `leaving()` could not write what waits (a save that failed) stays, asked
        // again a delay later; once written, it goes.
        function test_a_page_that_could_not_write_what_waits_stays() {
            root.page = 1
            keeper.make(1)
            const page = holders.itemAt(1).item
            page.written = false
            tour()
            wait(600)
            verify(keeper.isMade(1), "kept: what it holds not written")
            verify(page.heard.indexOf("leaving") >= 0, "asked to write")
            holders.itemAt(1).item.written = true
            tryVerify(() => !keeper.isMade(1), 3000, "written: let go")
        }

        function test_a_page_leaving_writes_what_waits() {
            root.page = 1
            keeper.make(1)
            const page = holders.itemAt(1).item
            let heard = []
            page.heardChanged.connect(() => heard = page.heard)
            tour()
            tryVerify(() => !keeper.isMade(1), 3000)
            compare(heard, ["leaving"], "its leaving() called before it went")
        }

        function test_nothing_goes_while_pictures_are_taken() {
            keeper.releasing = false
            tour()
            wait(600)
            compare(keeper.madeNow().length, root.count, "every page kept")
            keeper.releasing = true
            tryCompare(keeper, "released", root.count - 2, 3000)
        }

        function test_the_delays_are_named_once() {
            compare(keeper.phoneDelay, 2 * 60 * 1000, "a phone: two minutes")
            compare(keeper.computerDelay, 15 * 60 * 1000, "a computer: fifteen")
        }

        // A page's own text, read as the window's is.
        function source(file) {
            const request = new XMLHttpRequest()
            request.open("GET", Qt.resolvedUrl("../../qml/" + file), false)
            request.send()
            return request.responseText
        }

        // What keeps a page (its `keepMade`, a property on one line or a function), as written.
        function keepMadeOf(text) {
            const property = text.search(/readonly property bool keepMade:/)
            if (property >= 0)
                return text.slice(property, text.indexOf("\n", property))
            const fn = text.search(/function keepMade\(\)/)
            return fn < 0 ? "" : text.slice(fn, text.indexOf("\n    }\n", fn))
        }

        // Every act a page asked and whose answer it works on or says keeps it until that answer
        // (and every unsaved or playing thing the page alone holds): read in the pages' text, most
        // of which need the whole window to be made. A page given a new act of that shape adds
        // its term to its `keepMade` and its line here.
        function test_acts_waiting_for_their_answer_keep_their_page() {
            const waits = {
                "ContactsPage.qml": ["keepsAsked", "pending"],
                "PorchPage.qml": ["held", "conflictsAsked", "actsOff.waiting", "replyHeld()", "puttingBack", "letterPending", "shareActs.pending", "calls.soundPlaying()"],
                "MailPage.qml": ["\"opening\"", "\"asking\"", "bringing"],
                "NotesPage.qml": ["recording", "dirty", "making", "noteAsked", "deleteAsked", "soundPlaying"],
                "ParametersPage.qml": ["joining", "asking", "puttingBack", "bringingBack", "starting", "sending", "shareActs.pending", "onItsWay()"],
                "LettersPage.qml": ["datedPending", "forAsked"],
                "TextsPage.qml": ["draft.text", "attaching"],
                "android/SitesPage.qml": ["removeToken"],
                "SitesPage.qml": ["true"],
                "AccountsPage.qml": ["keySetup.state", "importing", "lookingFor", "publishing", "removing"],
                "HealthPage.qml": ["fetchedPending"],
                "PapersPage.qml": ["renewalPending"],
                "ProjectsPage.qml": ["paidPending"],
                "SuppliesPage.qml": ["codeAsked"],
                "ClientsPage.qml": ["pending", "rowDialog.visible", "noteDialog.visible", "fileView.writing"],
                "TasksPage.qml": ["taskActs.waiting"],
                "BookmarksPage.qml": ["waiting"],
                "BudgetsPage.qml": ["unsaved()"]
            }
            for (const file of Object.keys(waits)) {
                const kept = keepMadeOf(source(file))
                verify(kept !== "", file + " says what keeps it")
                for (const term of waits[file])
                    verify(kept.indexOf(term) >= 0, file + ": " + term + " keeps the page")
            }
        }

        // A sound playing keeps its page: the player says so, and Notes and the Porch's calls ask it.
        function test_a_sound_playing_keeps_its_page() {
            verify(/readonly property bool playing: media\.playbackState === MediaPlayer\.PlayingState/.test(source("AudioPlayer.qml")), "the player says it sounds")
            verify(/readonly property bool soundPlaying: soundLoader\.item !== null && soundLoader\.item\.playing === true/.test(source("NotesPage.qml")), "Notes asks its sound note's player")
            const calls = source("CallsSection.qml")
            verify(/readonly property bool sounding: voicemail\.item !== null && voicemail\.item\.playing === true/.test(calls), "each call's voicemail")
            verify(/function soundPlaying\(\)/.test(calls), "the calls asked by the Porch")
        }

        // A round of pages let go is collected once, a second after the last one went, and said
        // (`collected`): the window then asks Sioul once to hand the freed memory back.
        function test_a_round_of_pages_let_go_is_collected_and_said_once() {
            const said = signalSpy.createObject(root, { target: keeper, signalName: "collected" })
            tour()
            tryCompare(keeper, "released", root.count - 2, 3000)
            // One round: the pages went within a second of each other (a slower machine may split it).
            tryVerify(() => said.count >= 1, 3000, "collected once the pages went")
            verify(said.count <= root.count - 2, "never more than once a page")
            const round = said.count
            wait(1300)
            compare(said.count, round, "nothing more while no page goes")
            said.destroy()
        }

        // The window's text (main.qml is not made in a test): its pages go through the keeper.
        function test_the_window_makes_its_pages_through_the_keeper() {
            const request = new XMLHttpRequest()
            request.open("GET", Qt.resolvedUrl("../../qml/main.qml"), false)
            request.send()
            const main = request.responseText
            verify(/PageKeeper \{\s*id: pageKeeper/.test(main), "the keeper")
            verify(/releasing: sioul\.grabFolder\(\) === "" \|\| window\.grabAsInUse/.test(main), "nothing let go while pictures are taken")
            verify(/onCollected: sioul\.handBackMemory\(\)/.test(main), "the freed memory handed back once collected")
            // The step lists run as the window is used let pages go, "release" among them, which checks it.
            const asInUse = main.slice(main.indexOf("readonly property bool grabAsInUse:"), main.indexOf("\n", main.indexOf("readonly property bool grabAsInUse:")))
            for (const list of ["memory", "rest", "idle", "speed", "release"])
                verify(asInUse.indexOf("\"" + list + "\"") >= 0, list + " runs as in use")
            verify(/"release": grabber\.releaseSteps/.test(main), "the step list that checks the pages let go")
            verify(/property alias made: pageKeeper\.made/.test(main), "one map of the pages made")
            verify(!/window\.made\s*=(?!=)/.test(main), "no page made around the keeper")
            verify(!/\.setSource\(window\.pageFiles/.test(main), "no page made around the keeper")
            verify(/function showClosing\(closing\) \{\s*window\.withPage\(1, /.test(main), "the closing screen asks Tasks through the keeper")
            // A new contact's card never needs the Contacts page.
            const newContact = main.slice(main.indexOf("function newContactWith("), main.indexOf("\n    }\n", main.indexOf("function newContactWith(")))
            verify(newContact.indexOf("contactsPage") < 0 && newContact.indexOf("cardHost.startNew(\"contact\"") >= 0, newContact)
        }
    }
}
