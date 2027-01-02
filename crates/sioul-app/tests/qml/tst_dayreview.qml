// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The day's review (DayReview.qml) on a stand-in for Sioul: its note, in Markdown, formatted by
// its bar, kept as written, and the day closed from it by Ctrl+Enter. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 360
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var closed: []

        function text(key) { return key }
        function textWith(key, name, value) { return key }
        function textArgs(key, args) { return key }
        function viewFlag(name) { return false }
        function preview(markdown) { return "<p>" + markdown + "</p>" }
        function dayReview(kind) {
            return JSON.stringify({ kind: kind, date: "2027-01-02", title: "The day", lines: [], balance: [], felt: "", mix: "", memo: "Ten o’clock\u00a0: tea", close: "Close", back: [] })
        }
        function closeReview(kind, date, felt, mix, memo) {
            mock.closed = mock.closed.concat([[kind, date, felt, mix, memo]])
            return ""
        }
    }

    DayReview {
        id: review

        sioul: mock
        theme: testTheme
        window: root
    }

    TestCase {
        name: "DayReview"
        when: windowShown

        function init() {
            mock.closed = []
            review.show("night")
            tryCompare(review, "opened", true)
        }

        function cleanup() {
            review.close()
            tryCompare(review, "visible", false)
            review.view = null
        }

        function test_the_note_is_formatted_and_kept_as_written() {
            const memo = findChild(review.contentItem, "reviewMemo")
            const bar = findChild(review.contentItem, "markdownBar")
            verify(bar.visible)
            verify(bar.mapToItem(review.contentItem, bar.width, 0).x <= review.contentItem.width + 1, "within a phone's width")
            memo.forceActiveFocus()
            memo.select(14, 17)
            compare(memo.selectedText, "tea")
            keyClick(Qt.Key_B, Qt.ControlModifier)
            compare(memo.written(), "Ten o’clock\u00a0: **tea**")
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(mock.closed, [["night", "2027-01-02", "", "", "Ten o’clock\u00a0: **tea**"]])
            tryCompare(review, "visible", false)
        }

        function test_nothing_to_format_while_it_is_read() {
            const bar = findChild(review.contentItem, "markdownBar")
            review.previewing = true
            verify(!bar.visible)
            review.previewing = false
            verify(bar.visible)
        }
    }
}
