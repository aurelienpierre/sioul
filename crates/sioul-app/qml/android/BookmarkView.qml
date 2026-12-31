// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A web bookmark's page, on Android: Qt has no Chromium there, so the page
// is given to the phone's browser and the list stays shown; nothing is
// captured on a phone (docs/bookmarks.md, "On a phone"). Same name and same
// properties, functions and signals as qml/BookmarkView.qml: QML refuses a
// whole page that gives this view a property it lacks, on the phone alone
// (tst_androidset.qml makes the pages from the phone's own set of files).

import QtQuick

Item {
    id: holder

    required property var sioul
    required property var theme
    required property var window
    property var bookmark: null
    // Unused here: no capture on a phone.
    property bool captureAtLoad: false
    readonly property var bar: null
    readonly property var view: null
    // How the browser is asked, which a test stands in for.
    property var openExternally: url => Qt.openUrlExternally(url)

    signal closeAsked
    // Never sent here.
    signal captured(var end)
    signal readAsked(string capture)

    function show(mark, captureNow) {
        holder.bookmark = mark
        holder.openExternally(mark.address)
        holder.closeAsked()
    }

    function leave() {}
}
