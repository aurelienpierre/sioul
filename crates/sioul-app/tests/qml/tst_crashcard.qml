// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Porch's card of the last time Sioul stopped (CrashCard.qml), on a
// stand-in for Sioul: shown only while a report is named, its place in the
// sentence; Copy puts the whole report on the clipboard and says so; Open
// opens its link; the ✕ says it was seen and puts the card away. A stand-in
// without the report's function shows no card. Made-up paths. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 700
    height: 500

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string report: JSON.stringify({ path: "/var/state/sioul/log/crash-20261213-094200.txt", url: "file:///var/state/sioul/log/crash-20261213-094200.txt", text: "Sioul stopped.\nPage: ui-mail\n" })
        property var copied: []
        property int seen: 0

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + name + "=" + value
        }
        function crashReport() {
            return mock.report
        }
        function crashReportSeen() {
            mock.seen += 1
            mock.report = "null"
        }
        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
    }

    // A backend of before, without the report's function.
    QtObject {
        id: older

        function text(key) {
            return key
        }
    }

    CrashCard {
        id: card

        width: 600
        sioul: mock
        theme: testTheme
    }

    CrashCard {
        id: none

        y: 300
        width: 600
        sioul: older
        theme: testTheme
    }

    TestCase {
        name: "CrashCard"
        when: windowShown

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                walk(kids[i], test, found)
            if (item.contentItem && item.contentItem !== item && kids.indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, found)
            return found
        }
        function named(name) {
            return walk(card, i => i.objectName === name, [])[0]
        }

        function test_1_the_report_is_named_with_its_place() {
            verify(card.visible)
            compare(named("crashSaid").text, "crash-said path=/var/state/sioul/log/crash-20261213-094200.txt")
            verify(!named("crashCopied").visible)
            verify(!none.visible, "no card from a backend without the report")
        }

        function test_2_copy_puts_the_whole_report_on_the_clipboard() {
            mouseClick(named("crashCopy"))
            compare(mock.copied, ["Sioul stopped.\nPage: ui-mail\n"])
            verify(named("crashCopied").visible)
        }

        function test_3_the_close_puts_it_away_for_good() {
            mouseClick(named("cardClose"))
            compare(mock.seen, 1)
            verify(!card.visible)
            card.reload()
            verify(!card.visible, "not named again")
        }
    }
}
