// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The notes of a task or an event, read (Description.qml), on a stand-in for
// Sioul that draws them as Rust does (description::description_html, whose
// own tests show that no HTML and no picture come through): a link opens
// outside Sioul, and only once where it leads is said; nothing but the web,
// an address or a number opens. Run by tools/qml-test.sh.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 400

    Theme {
        id: testTheme
    }

    // A stand-in for Sioul: its sentences are their keys; the notes drawn as
    // Rust draws "Join [the call](https://meet.example.org/abc) or write".
    QtObject {
        id: mock

        property var drawn: []
        property bool tickable: false
        // What Rust drew, when a test gives it.
        property string given: ""

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function descriptionHtml(markdown, tickable) {
            mock.drawn.push(markdown)
            mock.tickable = tickable
            if (mock.given !== "")
                return mock.given
            if (tickable)
                return "<table><tr><td><a href=\"sioul-check:3\">\u2610</a></td><td>Carte Vitale, renewed on <a href=\"https://ameli.example.org/\">ameli</a> before the appointment at the counter of the office</td></tr></table>"
            return "<p>Join <a href=\"https://meet.example.org/abc\">the call</a> or <a href=\"mailto:desk@example.org?subject=Hi\">write</a></p>\n"
        }
    }

    // The window: a new message to an address.
    QtObject {
        id: stand

        property var written: []

        property var things: []

        function writeTo(address) {
            stand.written.push(address)
        }
        function openThing(item) {
            stand.things.push(item.uri)
        }
    }

    ColumnLayout {
        width: root.width

        Description {
            id: notes

            Layout.fillWidth: true
            sioul: mock
            theme: testTheme
            window: stand
            markdown: "Join [the call](https://meet.example.org/abc) or [write](mailto:desk@example.org?subject=Hi)"
        }
    }

    SignalSpy {
        id: checked

        target: notes
        signalName: "check"
    }

    TestCase {
        name: "Description"
        when: windowShown

        function init() {
            notes.pointed = ""
            notes.tickable = false
            stand.written = []
            checked.clear()
            // A box's menu a test left open (its choice made by `check`, not by a tap) is closed,
            // so that the next test's taps reach the words beneath it.
            const menu = findChild(notes, "descriptionBoxMenu")
            verify(menu !== null, "the box's menu")
            menu.close()
            tryVerify(() => !menu.visible, 2000, "the box's menu closed")
        }

        // TODO 16af, the owner's word: a tap on an item's words, away from its tiny box (on any of
        // its wrapped lines), ticks it; a tap on a link inside the item says the link, ticks nothing.
        function test_a_tap_on_an_item_s_words_ticks_its_box() {
            notes.tickable = true
            waitForRendering(notes)
            const tap = findChild(notes, "descriptionBoxTap")
            verify(tap !== null, "the tap on the words")
            const words = tap.parent
            const text = words.getText(0, words.length)
            const tapAt = index => {
                const place = words.positionToRectangle(index)
                mouseClick(words, place.x + 1, place.y + place.height / 2)
            }
            tapAt(text.indexOf("Vitale") + 2)
            tryCompare(checked, "count", 1, 3000, "a tap on its words ticks it")
            compare([checked.signalArguments[0][0], checked.signalArguments[0][1]], [3, "toggle"])
            wait(700)
            // Its last line, wrapped under the first at this width.
            tapAt(text.indexOf("office") + 2)
            tryCompare(checked, "count", 2, 3000, "a tap on its wrapped line ticks it too")
            wait(700)
            tapAt(text.indexOf("ameli") + 2)
            wait(900)
            compare(checked.count, 2, "the link inside the item ticks nothing")
            compare(notes.pointed, "https://ameli.example.org/", "the link said, as any link")
            notes.tickable = false
        }

        // Your own list: a box ticks at once, by its line; its menu says the three states (docs/tasks.md, "Checklists").
        function test_a_box_ticks_its_item() {
            notes.follow("sioul-check:3")
            compare(checked.count, 0, "notes not yours: nothing ticks")
            notes.tickable = true
            verify(mock.tickable, "asked of Rust with its boxes")
            verify(notes.drawn.indexOf("sioul-check:3") >= 0, notes.drawn)
            // The box's own anchor: a link in the item's words keeps its line.
            const at = notes.drawn.indexOf('href="sioul-check:3"')
            const box = notes.drawn.slice(at, notes.drawn.indexOf("</a>", at))
            verify(box.indexOf("underline") < 0, "a box without a line under it: " + box)
            verify(box.indexOf(String(testTheme.text)) >= 0, "in the words' colour: " + box)
            notes.follow("sioul-check:3")
            compare(checked.count, 1)
            compare([checked.signalArguments[0][0], checked.signalArguments[0][1]], [3, "toggle"])
            compare(notes.pointed, "", "a box is never said as a link")
            verify(!notes.boxMenu("https://example.org"), "only a box has the menu")
            verify(!notes.boxMenu("sioul-check:x"))
            verify(notes.boxMenu("sioul-check:7"))
            compare(notes.menuLine, 7)
            notes.check(notes.menuLine, "skipped")
            compare([checked.signalArguments[1][0], checked.signalArguments[1][1]], [7, "skipped"])
            notes.tickable = false
        }

        function test_drawn_from_rust_read_only() {
            const words = notes.drawn
            verify(words.indexOf("meet.example.org/abc") >= 0, words)
            verify(words.indexOf("color:" + testTheme.accent) >= 0, "links in the theme's colour")
            verify(mock.drawn.indexOf(notes.markdown) >= 0, "the Markdown went to Rust")
            const asked = mock.drawn.length
            notes.markdown = "  "
            verify(notes.drawn.indexOf("meet.example.org") < 0, "empty notes draw nothing")
            compare(mock.drawn.length, asked, "nor ask Rust")
            notes.markdown = "Join [the call](https://meet.example.org/abc) or [write](mailto:desk@example.org?subject=Hi)"
        }

        function test_a_link_says_where_it_leads_then_opens() {
            const opened = []
            notes.opener = url => opened.push(url)
            const line = findChild(notes, "descriptionLink")
            verify(line !== null && !line.visible)
            // A first tap says where it leads; it opens at the second.
            notes.follow("https://meet.example.org/abc")
            compare(opened, [])
            verify(line.visible)
            compare(line.text, "ui-link https://meet.example.org/abc")
            notes.follow("https://meet.example.org/abc")
            compare(opened, ["https://meet.example.org/abc"])
            // Under the pointer it is said already: one click opens it.
            notes.pointed = "https://example.org/other"
            notes.follow("https://example.org/other")
            compare(opened.length, 2)
            notes.opener = url => Qt.openUrlExternally(url)
        }

        function test_nothing_else_opens() {
            const opened = []
            notes.opener = url => opened.push(url)
            for (const url of ["javascript:alert(1)", "file:///etc/passwd", "data:text/html,x", "smb://host/share", "other.md", "sioul:", "sioul-check:3"]) {
                notes.follow(url)
                notes.follow(url)
                compare(notes.pointed, "", url + " is not even said")
            }
            compare(opened, [])
            compare(stand.written, [])
            notes.opener = url => Qt.openUrlExternally(url)
        }

        // A thing of Sioul's opens at once, in its own view, never handed to the system.
        function test_a_link_to_a_thing_opens_it() {
            const opened = []
            stand.things = []
            notes.opener = url => opened.push(url)
            notes.follow("sioul:task/x")
            notes.follow("mid:abc@example.org")
            compare(stand.things, ["sioul:task/x", "mid:abc@example.org"])
            compare(opened, [])
            compare(notes.pointed, "")
            notes.opener = url => Qt.openUrlExternally(url)
        }

        // Words that show where a link leads: opened at the first tap. Words that hide it, or
        // show another address: said first, « Open » beside it.
        function test_words_that_show_the_address_open_at_once_data() {
            const link = (href, words) => "<p>See <a href=\"" + href + "\">" + words + "</a>.</p>"
            return [
                { tag: "whole", html: link("https://example.org/a?b=1&amp;c=2", "https://example.org/a?b=1&amp;c=2"), url: "https://example.org/a?b=1&c=2", at_once: true },
                { tag: "host", html: link("https://www.example.org/", "example.org"), url: "https://www.example.org/", at_once: true },
                { tag: "words", html: link("https://example.org/a", "the form"), url: "https://example.org/a", at_once: false },
                { tag: "another", html: link("https://elsewhere.example.net/", "https://example.org/"), url: "https://elsewhere.example.net/", at_once: false },
                { tag: "a name before the host", html: link("https://example.org@elsewhere.example.net/", "https://example.org@elsewhere.example.net/"), url: "https://example.org@elsewhere.example.net/", at_once: false },
                { tag: "twice, once hidden", html: link("https://example.org/a", "https://example.org/a") + link("https://example.org/a", "the form"), url: "https://example.org/a", at_once: false }
            ]
        }
        function test_words_that_show_the_address_open_at_once(data) {
            const opened = []
            const before = notes.markdown
            notes.opener = url => opened.push(url)
            mock.given = data.html
            notes.markdown = data.tag
            const button = findChild(notes, "descriptionLinkOpen")
            notes.follow(data.url)
            compare(opened, data.at_once ? [data.url] : [])
            compare(button.visible, !data.at_once)
            if (!data.at_once) {
                button.clicked()
                compare(opened, [data.url])
            }
            mock.given = ""
            notes.markdown = before
            notes.opener = url => Qt.openUrlExternally(url)
        }

        function test_an_address_opens_a_new_message() {
            notes.follow("mailto:desk%40example.org?subject=Hi")
            notes.follow("mailto:desk%40example.org?subject=Hi")
            compare(stand.written, ["desk@example.org"])
        }

        function test_new_notes_forget_the_link_said() {
            notes.follow("https://meet.example.org/abc")
            verify(notes.pointed !== "")
            notes.markdown = "Other notes"
            compare(notes.pointed, "")
            notes.markdown = "Join [the call](https://meet.example.org/abc) or [write](mailto:desk@example.org?subject=Hi)"
        }
    }
}
