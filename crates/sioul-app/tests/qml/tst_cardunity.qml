// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One geometry for every object's card (card-unity, 24 December 2026): the frame's own
// (CardFrame.qml), at a phone's 412 points and a computer's 1280, measured by the one
// measure every card's test uses (cardunity.js): the bar from the card's top, `cardBar`
// high, its buttons `cardPadding − cardBarInset` from the edges; the title and the body
// `cardPadding` from each side; the links' bar edge to edge, `cardFoot` high, at the very
// bottom. The task and the event are measured in tst_cards.qml, the side card in
// tst_thingcard.qml, the message in its page in tst_mailopen.qml, the note in its page in
// tst_notespage.qml, each by the same measure. A card still known wrong is listed below
// (`known`): it must measure wrong, so that the list empties as cards move onto the frame.
// Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"
import "cardunity.js" as CardUnity

Item {
    id: root

    width: 1400
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""

        signal linksChanged
        signal tiesRead

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textCounted(key, n) { return key }
        // Its ties, as Rust lists them: none, unless a test gives some.
        property var ties: []
        function related(uri) { return JSON.stringify(mock.ties) }
        function copyText(text) { return true }
    }

    // The window's part a card's host gives it.
    QtObject {
        id: shell

        property bool compact: false
        property var thingShown: null

        function openThing(item) {}
        function linkFrom(source) {}
        function openChain(source) {}
        function compose(how, key) {}
    }

    // A catalog's simple messages (as tst_formwidths.qml reads them): the card measured in the
    // words it really shows, English and French, where a longer word could move a part.
    function catalog(lang) {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + lang + "/sioul.ftl"), false)
        file.send()
        const words = {}
        let key = ""
        for (const line of file.responseText.split("\n")) {
            const said = /^([a-z0-9][a-z0-9-]*) = ?(.*)$/.exec(line)
            if (said) {
                key = said[1]
                words[key] = said[2]
            } else if (key !== "" && /^\s+[^.\s*[]/.test(line) && words[key] === "") {
                words[key] = line.trim()
            } else if (!/^\s/.test(line)) {
                key = ""
            }
        }
        return words
    }

    readonly property var french: catalog("fr")
    readonly property var english: catalog("en")

    // Sioul in the words of a language, for the message's card and the event's beside it.
    QtObject {
        id: worded

        property var words: root.english
        property string status: ""
        property string reading: ""

        signal linksChanged
        signal tiesRead

        function text(key) {
            const said = worded.words[key]
            return said === undefined ? key : said
        }
        function textWith(key, name, value) {
            return worded.text(key).replace(new RegExp("\\{ *\\$" + name + " *\\}", "g"), value)
        }
        function textCounted(key, n) { return worded.text(key) }
        function related(uri) { return "[]" }
        function copyText(text) { return true }
        function siteForSender(address) { return "null" }
        function contactFor(address) { return "" }
        // Whether a project says who helps with it (`handover::known`).
        function helperKnown() { return false }
        function ruleOffered(key) { return false }
    }

    // A message read (Reader.qml), on the frame since card-unity step 9: its subject, its text
    // none, its ties none: what its parts' places need.
    Component {
        id: messageCard

        Reader {
            sioul: worded
            theme: testTheme
            window: shell
            // No key: a key asks the backend to read the message again, which a stand-in never answers.
            reading: ({ subject: "A calm title", uri: "mid:a@example.org", parts: [], html: null, to: [], cc: [], from: "Ana", from_address: "" })
        }
    }

    // The card's place (CardHost.qml): what it came from, back and close. Its own name: a card's
    // « host: host » named the card's own property, never this (a TypeError for each card made).
    QtObject {
        id: placeHost

        property var previous: null
        readonly property var window: shell

        function back() {}
        function close() {}
    }

    // A card on the frame's one anatomy (the event's, the side card's): pilled and light.
    Component {
        id: pilledCard

        CardFrame {
            sioul: mock
            theme: testTheme
            host: placeHost
            typeKind: "event"
            title: "A calm title"
            pilled: true
            light: true
            toolSource: ({ uri: "sioul:event/a", kind: "event", key: "a", title: "A calm title" })

            Label {
                Layout.fillWidth: true
                text: "Its body"
            }
        }
    }

    // The window's Escape (main.qml's): the card closes, whatever holds the keyboard.
    property bool escapes: false
    property int escaped: 0

    Shortcut {
        sequence: "Escape"
        enabled: root.escapes
        onActivated: root.escaped += 1
    }

    // A light card that is not pilled (a call's, a date asked's): the same geometry since
    // card-unity's step 5 (its links' bar was inset by the frame's padding, 14 points).
    Component {
        id: lightCard

        CardFrame {
            sioul: mock
            theme: testTheme
            host: placeHost
            typeKind: "call"
            title: "A call"
            when: "Monday"
            light: true
            toolSource: ({ uri: "sioul:call/a", kind: "call", key: "a", title: "A call" })
        }
    }

    // A card neither light nor pilled (a phone's text's, a dose's, a meal's), with its own actions in
    // its foot and a thing to tie: its links' bar is the frame's, under its foot, never in its body.
    Component {
        id: plainCard

        CardFrame {
            sioul: mock
            theme: testTheme
            host: placeHost
            typeKind: "text"
            title: "A text"
            when: "Monday"
            toolSource: ({ uri: "sioul:text/a", kind: "text", key: "a", title: "A text" })
            toolbarName: "textActions"
            actions: [
                Button {
                    objectName: "plainAct"
                    text: "Act"
                }
            ]
        }
    }

    // Every type's side card (ThingCard.qml), each opened by itself from its type's table as
    // sheets.rs writes it (card-unity §4.1: a type added to `thingKinds` is measured with no
    // change here): the table read from the source, the card answered as `things::card` does,
    // its asked field « A calm title ».
    function sheetsOf() {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/src/sheets.rs"), false)
        file.send()
        const out = {}
        const blocks = /const [A-Z]+: Sheet = Sheet \{([\s\S]*?)\n\};/g
        let block
        while ((block = blocks.exec(file.responseText)) !== null) {
            const body = block[1]
            const kind = /kind: "([a-z-]+)"/.exec(body)[1]
            const spots = []
            const calls = /\basked\("([^"]+)", "([^"]+)"\)|\b(pill|detail)\("([^"]+)", (\w+), "([^"]+)", "([^"]*)"\)|\bblock\("([^"]+)", (\w+), "([^"]+)"\)|\bspot\("([^"]+)", Place::(\w+), (\w+), "([^"]+)", "([^"]*)", (true|false)\)/g
            let call
            while ((call = calls.exec(body)) !== null) {
                if (call[1] !== undefined)
                    spots.push({ field: call[1], place: "asked", editor: "line", word: call[2], from: "", only_new: false })
                else if (call[3] !== undefined)
                    spots.push({ field: call[4], place: call[3], editor: call[5].toLowerCase(), word: call[6], from: call[7], only_new: false })
                else if (call[8] !== undefined)
                    spots.push({ field: call[8], place: "block", editor: call[9].toLowerCase(), word: call[10], from: "", only_new: false })
                else
                    spots.push({ field: call[11], place: call[12].toLowerCase(), editor: call[13].toLowerCase(), word: call[14], from: call[15], only_new: call[16] === "true" })
            }
            out[kind] = { kind: kind, "new": /new_word: "([^"]+)"/.exec(body)[1], spots: spots.filter(s => !s.only_new).map(s => Object.assign({ on: null, off: null }, s)), presets: {}, blocks: [], reads: [], needs: "" }
        }
        return out
    }

    readonly property var sheets: root.sheetsOf()

    QtObject {
        id: thingMock

        property var words: root.english
        property string status: ""

        signal linksChanged
        signal tiesRead
        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal thingMade(string token, string answer)

        function text(key) {
            const said = thingMock.words[key]
            return said === undefined ? key : said
        }
        function textWith(key, name, value) { return thingMock.text(key) }
        function textCounted(key, n) { return thingMock.text(key) }
        function related(uri) { return "[]" }
        function copyText(text) { return true }
        // The card as `things::card` answers it: its sheet, its asked field, nothing else said.
        function ask(kind, json) {
            const asked = JSON.parse(json || "{}")
            const sheet = root.sheets[asked.kind]
            if (kind !== "thing-card" || !sheet)
                return ""
            const view = Object.assign({}, sheet, { "new": thingMock.text(sheet["new"]), spots: sheet.spots.map(s => Object.assign({}, s, { word: thingMock.text(s.word) })) })
            const record = {}
            // Its title: its field asked, or a type's title when that field is a new one's only (a
            // bookmark's address, `things::title_of`).
            record[(sheet.spots.find(s => s.place === "asked") || { field: "title" }).field] = "A calm title"
            return JSON.stringify({ kind: asked.kind, id: asked.id, uri: "sioul:" + asked.kind + "/" + asked.id, title: "A calm title", sheet: view, shown: {}, record: record, options: {}, making: false })
        }
    }

    // The window's part a side card's host reads.
    QtObject {
        id: thingShell

        readonly property var theme: testTheme
        property bool compact: false
        property var thingShown: null

        function openThing(item, fromCard) {}
        function openProject(id) {}
        function openSupply(id) {}
        function openPage(kind, id) {}
        function linkFrom(source) {}
        function openChain(source) {}
    }

    Component {
        id: thingHost

        CardHost {
            sioul: thingMock
            theme: testTheme
            window: thingShell
        }
    }

    // A frame's parts as cardunity.js measures them, all of design §4.1: the bar's exact height,
    // its ✕, the body's top under the title and its end above the links' bar, nothing past the
    // right edge (review 39 R39-6).
    function frameParts(card, more) {
        return Object.assign({ bar: card.barItem, line: card.lineItem, title: card.titleItem, body: card.bodyItem, toolbar: card.toolbarItem, close: card.barItem.closeItem, scroll: card.scrollItem, within: true }, more)
    }

    function findIn(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (const kid of item.children || []) {
            const found = root.findIn(kid, name)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? root.findIn(item.contentItem, name) : null
    }

    TestCase {
        name: "CardUnity"
        when: windowShown

        // The cards still known wrong, by name; each step of card-unity takes its own off.
        readonly property var known: []

        // Written in place in the window's own card: Escape gives the title back as it was, the card
        // still open; the next one closes it.
        function test_a_title_s_escape_gives_it_back_before_the_card_closes() {
            const card = createTemporaryObject(pilledCard, root, { width: 600, height: 800, titleWritable: true })
            const said = []
            card.titleWritten.connect(t => said.push(t))
            root.escapes = true
            root.escaped = 0
            try {
                card.writeTitle()
                keyClick(Qt.Key_A)
                keyClick(Qt.Key_Escape)
                compare([card.titleEditing, said.length, root.escaped], [false, 0, 0])
                // The window puts the keyboard back on something shown (SioulWindow.qml).
                root.forceActiveFocus()
                keyClick(Qt.Key_Escape)
                compare(root.escaped, 1)
            } finally {
                root.escapes = false
            }
        }

        function cleanup() {
            shell.compact = false
            thingShell.compact = false
            testTheme.compact = false
        }

        function measure(component, name, width) {
            const phone = width < 600
            shell.compact = phone
            testTheme.compact = phone
            const card = createTemporaryObject(component, root, { width: width, height: 800 })
            waitForRendering(card)
            tryVerify(() => card.toolbarItem !== null, 2000, name + ": its links' bar")
            const found = CardUnity.problems(card, root.frameParts(card, { linesUnder: component === plainCard }), testTheme)
            return CardUnity.verdict(name + ", " + width, found, known.indexOf(name) >= 0)
        }

        function test_the_frame_s_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_the_frame_s_card_holds_the_one_geometry(data) {
            compare(measure(pilledCard, "pilled card", data.width), "")
        }

        function test_a_light_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_a_light_card_holds_the_one_geometry(data) {
            compare(measure(lightCard, "light card", data.width), "")
        }

        function test_a_plain_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_a_plain_card_holds_the_one_geometry(data) {
            compare(measure(plainCard, "plain card", data.width), "")
        }

        // Every type of the one side card (`thingKinds`, as `things::MOVED` says them) stands on
        // the one frame, each opened by itself from its table in sheets.rs, at a phone's 412 points
        // and a computer's 1280, in English and in French (card-unity §4.1; steps 11 to 13 add
        // their types to the list, never to this test).
        function test_every_side_card_type_holds_the_one_geometry_data() {
            return [{ tag: "412 en", width: 412, lang: "en" }, { tag: "412 fr", width: 412, lang: "fr" }, { tag: "1280 en", width: 1280, lang: "en" }, { tag: "1280 fr", width: 1280, lang: "fr" }]
        }
        function test_every_side_card_type_holds_the_one_geometry(data) {
            thingMock.words = data.lang === "fr" ? root.french : root.english
            const phone = data.width < 600
            thingShell.compact = phone
            testTheme.compact = phone
            const host = createTemporaryObject(thingHost, root, { width: data.width, height: 800 })
            verify(host.thingKinds.length >= 8, "the types moved: " + host.thingKinds)
            const problems = []
            for (const kind of host.thingKinds) {
                verify(root.sheets[kind] !== undefined, kind + ": its table in sheets.rs")
                verify(host.show({ kind: kind, itemId: "x" }), kind + ": opened")
                tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === kind && host.thingCard.toolbarItem !== null, 5000, kind + ": its card")
                const card = host.thingCard
                waitForRendering(card)
                const found = CardUnity.problems(card, root.frameParts(card, {}), testTheme)
                const said = CardUnity.verdict(kind + ", " + data.tag, found, false)
                if (said !== "")
                    problems.push(said)
                verify(root.findIn(card, "thingPills") !== null, kind + ": its pills in the cards' one part")
                host.close()
            }
            compare(problems, [])
        }

        // Every type's card says its type by its icon and its word, with its « ? » after them, on a
        // computer (a report of 30 December 2026: a task's did, a message's not): the light cards
        // measured their actions' row, never their actions, and said neither at any width. Each has
        // an icon and a section of the guide of its own, never the agenda's icon for want of one.
        function test_every_card_says_its_type_and_has_its_help_data() {
            return [{ tag: "440 fr", width: 440 }, { tag: "520 fr", width: 520 }, { tag: "900 fr", width: 900 }]
        }
        function test_every_card_says_its_type_and_has_its_help(data) {
            thingMock.words = root.french
            worded.words = root.french
            const problems = []
            const look = (kind, card) => {
                const bar = card.barItem
                const [word, ask, icon] = ["cardTypeWord", "manualButton", "cardTypeIcon"].map(name => root.findIn(bar, name))
                if (!word.visible || word.text === "" || word.text.startsWith("chain-kind-"))
                    problems.push(kind + ": no word")
                if (!ask.visible || ask.place === "")
                    problems.push(kind + ": no « ? »")
                if (!icon.visible || icon.iconName === "view-calendar")
                    problems.push(kind + ": no icon of its own")
                const close = bar.closeItem
                if (close.mapToItem(card, 0, 0).x + close.width > card.width)
                    problems.push(kind + ": ✕ past the edge")
            }
            const host = createTemporaryObject(thingHost, root, { width: data.width, height: 800 })
            for (const kind of host.thingKinds) {
                verify(host.show({ kind: kind, itemId: "x" }), kind + ": opened")
                tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === kind && host.thingCard.toolbarItem !== null, 5000, kind + ": its card")
                waitForRendering(host.thingCard)
                look(kind, host.thingCard)
                host.close()
            }
            for (const [kind, component] of [["event", pilledCard], ["call", lightCard], ["text", plainCard], ["mail", messageCard]]) {
                const card = createTemporaryObject(component, root, { width: data.width, height: 800, sioul: worded })
                waitForRendering(card)
                look(kind, card)
            }
            compare(problems, [])
        }

        // On a phone the window's bar holds the « ? », and the type is its icon alone.
        function test_a_phone_keeps_the_message_s_icon_alone() {
            shell.compact = true
            testTheme.compact = true
            const card = createTemporaryObject(messageCard, root, { width: 412, height: 800 })
            waitForRendering(card)
            verify(root.findIn(card.barItem, "cardTypeIcon").visible)
            verify(!root.findIn(card.barItem, "cardTypeWord").visible)
            verify(!root.findIn(card.barItem, "manualButton").visible)
        }

        // The pictures of the network: small words on one line and two links, no button.
        function test_the_pictures_offer_is_one_quiet_line() {
            worded.words = root.english
            const card = createTemporaryObject(messageCard, root, { width: 700, height: 800, reading: { subject: "A calm title", uri: "mid:a@example.org", parts: [], html: { main: "<p>Hello</p>", remote: ["https://example.org/a.png"] }, images_sender: true, to: [], cc: [], from: "Ana", from_address: "" } })
            waitForRendering(card)
            const [line, load, always] = ["readerImages", "readerImagesLoad", "readerImagesAlways"].map(name => root.findIn(card, name))
            verify(line.visible && load.visible && always.visible)
            verify(line.height < 24, "one line of small words: " + line.height)
            compare([load.y, always.y], [0, 0])
            compare(load.Accessible.role, Accessible.Link)
        }

        // The message's card stands where the event's does (the owner's word of 24 December 2026: « Email
        // cards still have wrong margins … the same shared code »): the same frame (CardFrame), no
        // margin of its own around it (its padding 0, as the event's), and its bar, the line under
        // it, its title, its body and its links' bar at the event's places and widths, at a phone's
        // 412 points and a computer's 1280, in English and in French. The task and the event are
        // measured by the same numbers in tst_cards.qml (cardunity.js), so the three agree.
        function test_the_message_stands_where_the_event_does_data() {
            return [{ tag: "412 en", width: 412, lang: "en" }, { tag: "412 fr", width: 412, lang: "fr" }, { tag: "1280 en", width: 1280, lang: "en" }, { tag: "1280 fr", width: 1280, lang: "fr" }]
        }
        function test_the_message_stands_where_the_event_does(data) {
            worded.words = data.lang === "fr" ? root.french : root.english
            const phone = data.width < 600
            shell.compact = phone
            testTheme.compact = phone
            const event = createTemporaryObject(pilledCard, root, { width: data.width, height: 800, sioul: worded })
            const message = createTemporaryObject(messageCard, root, { width: data.width, height: 800 })
            waitForRendering(message)
            tryVerify(() => message.toolbarItem !== null && event.toolbarItem !== null, 2000, "their links' bars")
            verify(message instanceof CardFrame, "the message stands on the cards' one frame")
            const where = (card, part) => {
                const item = card[part]
                const at = item.mapToItem(card, 0, 0)
                return [part, Math.round(at.x * 10) / 10, Math.round(at.y * 10) / 10, Math.round(item.width * 10) / 10]
            }
            // Outer margins: none around either card.
            compare([message.leftPadding, message.rightPadding, message.topPadding, message.bottomPadding], [event.leftPadding, event.rightPadding, event.topPadding, event.bottomPadding], "no margin of its own around the card")
            // Inner margins and the bar's and the title's places: the event's, part by part.
            for (const part of ["barItem", "lineItem", "titleItem", "bodyItem", "toolbarItem"])
                compare(where(message, part), where(event, part), data.tag + ": " + part)
            compare(message.barItem.height, event.barItem.height, "the bar's height")
            compare(message.toolbarItem.height, event.toolbarItem.height, "the links' bar's height")
            compare(CardUnity.problems(message, root.frameParts(message, {}), testTheme), [], "the cards' one measure")
            // Its title the cards' one title, its bar the cards' one bar, named as its tests know them.
            compare([root.findIn(message, "readerSubject").parent === message.titleItem, message.barItem.objectName, message.scrollItem.contentItem.objectName], [true, "readerTop", "readerBody"])
        }

        // Review 40 R40-6: the message's ⋮ stands last before ✕, where the event's and the task's
        // do (tst_cards.qml, `test_the_task_s_more_stands_where_the_event_s_does`, by the same
        // measure), at a phone's 412 points and a computer's 1280.
        function test_the_message_s_more_stands_last_before_close_data() {
            return [{ tag: "412 en", width: 412, lang: "en" }, { tag: "412 fr", width: 412, lang: "fr" }, { tag: "1280 en", width: 1280, lang: "en" }, { tag: "1280 fr", width: 1280, lang: "fr" }]
        }
        function test_the_message_s_more_stands_last_before_close(data) {
            worded.words = data.lang === "fr" ? root.french : root.english
            const phone = data.width < 600
            shell.compact = phone
            testTheme.compact = phone
            const message = createTemporaryObject(messageCard, root, { width: data.width, height: 800 })
            waitForRendering(message)
            const more = root.findIn(message, "readerMore")
            verify(more !== null && more.visible, "its ⋮")
            const bar = message.barItem
            const end = bar.closeItem.visible ? bar.closeItem.mapToItem(message, 0, 0).x - bar.spacing : bar.mapToItem(message, bar.width, 0).x
            fuzzyCompare(more.mapToItem(message, more.width, 0).x, end, 1, "last before ✕")
            // ✕ itself inside the card (the coordinator's word of 24 December 2026).
            const close = bar.closeItem
            verify(!close.visible || close.mapToItem(message, close.width, 0).x <= message.width + 0.5, "✕ inside the card")
        }

        // Its links' bar named as the kind's tests know it, its own actions above it, `pad` from
        // each side, and nothing of the body under the links' bar.
        function test_a_plain_card_s_foot_stands_above_its_links_bar() {
            testTheme.compact = false
            const card = createTemporaryObject(plainCard, root, { width: 600, height: 700 })
            waitForRendering(card)
            compare(card.toolbarItem.objectName, "textActions")
            const act = root.findIn(card, "plainAct")
            verify(act !== null && act.visible)
            const at = act.mapToItem(card, 0, 0)
            compare(at.x, testTheme.cardPadding, "its actions `pad` from the left")
            verify(at.y + act.height <= card.toolbarItem.mapToItem(card, 0, 0).y + 0.5, "above the links' bar")
            const body = card.bodyItem.parent.parent
            verify(body.mapToItem(card, 0, body.height).y <= card.toolbarItem.mapToItem(card, 0, 0).y + 0.5, "the body ends above the links' bar")
        }

        // « Liens » with its ties' number: the number after its word on a computer, beside its icon on
        // a phone, never over either (the real profile's review, 24 December 2026), within its button.
        function test_the_ties_number_stands_clear_of_its_word_and_icon_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_the_ties_number_stands_clear_of_its_word_and_icon(data) {
            mock.ties = [{ uri: "mid:a@example.org", kind: "mail", title: "A", how: "tie", found: true }, { uri: "mid:b@example.org", kind: "mail", title: "B", how: "tie", found: true }]
            try {
                const phone = data.width < 600
                shell.compact = phone
                testTheme.compact = phone
                const card = createTemporaryObject(pilledCard, root, { width: data.width, height: 800 })
                waitForRendering(card)
                const ties = root.findIn(card, "thingTies")
                const badge = root.findIn(card, "thingTiesCount")
                verify(badge !== null && badge.visible, "its number")
                compare(badge.children[0].text, "2")
                const at = badge.mapToItem(ties, 0, 0)
                const content = ties.contentItem.implicitWidth
                verify(at.x >= (ties.width + content) / 2 - 0.5, "clear of its " + (phone ? "icon" : "word") + ": " + at.x + " < " + (ties.width + content) / 2)
                verify(at.x >= 0 && at.x + badge.width <= ties.width + 0.5 && at.y >= 0 && at.y + badge.height <= ties.height + 0.5, "within its button")
            } finally {
                mock.ties = []
            }
        }

        // The measure itself: a links' bar inset as the message's was (14 points on its sides,
        // 14 above the card's bottom) is said, part by part; one in place, nothing.
        function test_the_measure_says_what_is_off() {
            const box = Qt.createQmlObject("import QtQuick; Item { width: 412; height: 800; Item { objectName: 'bar'; width: 412 - 12; x: 6; height: 48 } Item { objectName: 'foot'; x: 14; y: 800 - 14 - 52; width: 412 - 28; height: 52 } }", root)
            const bar = box.children[0]
            const foot = box.children[1]
            testTheme.compact = true
            const said = CardUnity.problems(box, { bar: bar, toolbar: foot }, testTheme)
            compare(said, ["toolbar x = 14, not 0", "toolbar right = 398, not 412", "toolbar bottom = 786, not 800"])
            foot.x = 0
            foot.width = 412
            foot.y = 800 - 52
            compare(CardUnity.problems(box, { bar: bar, toolbar: foot }, testTheme), [])
            // The heights (review 38 R38-3): a line 8 under the bar, a title 8 under the line, as the
            // note's and the message's were; at the bar's bottom and `cardTitleGap` under it, nothing.
            const tall = Qt.createQmlObject("import QtQuick; Item { width: 412; height: 800; Item { width: 412 - 12; x: 6; height: 48 } Item { y: 56; width: 412; height: 1 } Item { x: 10; y: 65; width: 412 - 20; height: 24 } }", root)
            const [top, line, title] = [tall.children[0], tall.children[1], tall.children[2]]
            compare(CardUnity.problems(tall, { bar: top, line: line, title: title }, testTheme), ["line y = 56, not 48", "title y = 65, not 62"])
            line.y = 48
            title.y = 48 + 1 + testTheme.cardTitleGap
            compare(CardUnity.problems(tall, { bar: top, line: line, title: title }, testTheme), [])
            tall.destroy()
            // Review 39 R39-6: a bar 56 high, a body 13 points under its title, a ✕ off its place, a
            // part past the right edge: each said.
            const loose = Qt.createQmlObject("import QtQuick; Item { width: 412; height: 800; Item { x: 6; width: 400; height: 56; Item { x: 340; width: 40; height: 40 } } Item { x: 10; y: 62; width: 392; height: 24 } Item { x: 10; y: 99; width: 420; height: 100 } }", root)
            const [wide, cut, low] = [loose.children[0], loose.children[1], loose.children[2]]
            testTheme.compact = true
            const loosely = CardUnity.problems(loose, { bar: wide, close: wide.children[0], title: cut, body: low, within: true }, testTheme)
            for (const said of ["bar height = 56, not 48", "close right = 386, not 406", "body y = 99, not " + (62 + 24 + testTheme.cardTitleGap + testTheme.cardPadding / 2), "past the right edge"])
                verify(loosely.some(line => line.indexOf(said) === 0 || line.indexOf(said) >= 0), said + " in " + JSON.stringify(loosely))
            compare(CardUnity.problems(loose, { bar: wide, barWraps: true }, testTheme), [], "a bar that wraps on purpose may be higher")
            loose.destroy()
            compare(CardUnity.verdict("message", [], true), "message: measured right, but listed as still wrong: take it off the list")
            compare(CardUnity.verdict("message", ["x"], true), "")
            box.destroy()
        }
    }
}
