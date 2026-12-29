// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The way to a place, one helper for every card that offers Directions (an
// event's place, 5 November 2026; a contact's postal address, 6 November
// 2026; a task's place, 29 December 2026): on a computer, a page, never a
// `geo:` link, which a desktop's handler may turn into a search (KDE's opens
// OpenStreetMap's search with the address encoded twice, 15eb):
// OpenStreetMap's directions to the point when it is known (the start left
// to the person), else to the address, encoded once; Apple's maps on macOS.
// On Android, a `geo:` link (RFC 5870), with its point when one is known,
// else its words, opened by the app that takes it, the page when none does
// (the system says so; nothing is looked up first). Nothing is fetched
// here, and no address leaves the device but to the app or the page you open.

pragma ComponentBehavior: Bound

import QtQuick

QtObject {
    id: directions

    // Sioul's backend (kept for the cards that give it; nothing is asked of it here).
    property var sioul: null
    // How an address is opened (the tests watch it): Qt's own, false when nothing took it.
    property var opener: url => Qt.openUrlExternally(url)

    // The links to `place` for `os` (Qt.platform.os): {geo, page}; `point`
    // ({lat, lon}) when its place is known, else null. The page: OpenStreetMap's
    // directions to the point (`route=;lat,lon`, the start left empty) or to the
    // address encoded once; Apple's maps on macOS.
    function uris(point, place, os) {
        const words = encodeURIComponent(place)
        const at = point ? point.lat + "," + point.lon : ""
        const geo = point ? "geo:" + at + "?q=" + words : "geo:0,0?q=" + words
        const apple = os === "osx" || os === "macos"
        const page = apple ? "https://maps.apple.com/?daddr=" + (point ? at : words) : point ? "https://www.openstreetmap.org/directions?route=%3B" + point.lat + "%2C" + point.lon : "https://www.openstreetmap.org/directions?to=" + words
        return { geo: geo, page: page }
    }

    // Directions pressed: on Android, the `geo:` link when an app takes it,
    // else the page; on a computer, the page. `point`: {lat, lon}, or anything
    // else when not known. What was opened, "" for no place.
    function open(point, place, os) {
        if ((place || "").trim() === "")
            return ""
        const known = point && point.lat !== undefined && point.lon !== undefined ? point : null
        const system = os === undefined ? Qt.platform.os : os
        const links = directions.uris(known, place.trim(), system)
        if (system === "android" && directions.opener(links.geo))
            return links.geo
        directions.opener(links.page)
        return links.page
    }
}
