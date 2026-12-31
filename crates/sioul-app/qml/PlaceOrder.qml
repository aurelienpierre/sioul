// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The order of the places, the one list the column of places (Places.qml)
// draws and the keys Ctrl+1 to Ctrl+9 follow (WindowKeys.qml): Porch, Health,
// Projects (the umbrella of what follows), Mail, Texts, Agenda, Tasks,
// Contacts, Notes, Papers, Sites, Bookmarks, Letters, Time, Budgets,
// Supplies, and Clients last, under the word you call them (`said`). Rules are not
// among them: their button is in the bar at the column's foot, after
// Accounts (the owner's word of 5 December 2026: Rules hold no object of
// their own, only actions between objects; Places.qml). Only the order
// the menu draws: each place keeps its page's number (`page`), which the code
// and the tour use everywhere. A place that is not here on this device is
// left out and the others keep their order: Bookmarks on a phone. Texts is
// a place on every device: a phone shows its texts there as objects to make
// things from, read from the sharing's archive, and writes them in its own
// messages app (docs/texts.md, "A text is an object").

import QtQuick

QtObject {
    id: order

    // Whether the device has calls and texts of its own (`sioul.telephony`): no place left out for it.
    property bool telephony: false
    // Whether Sioul runs on Android.
    property bool android: Qt.platform.os === "android"
    // The optional features as the backend says them (`sioul.features`, docs/features.md): the
    // places of a feature that is off are left out; nothing else ever is (it fails open).
    property string features: ""
    readonly property var hidden: {
        try {
            const hidden = JSON.parse(order.features || "{}").hidden
            return hidden && Array.isArray(hidden.places) ? hidden.places : []
        } catch (e) {
            return []
        }
    }

    // The places under a word of yours (`clients.word`, "patients"), by their name.
    readonly property var called: {
        try {
            return JSON.parse(order.features || "{}").called || {}
        } catch (e) {
            return {}
        }
    }
    // A place's name as it shows: your own word for it, else Sioul's.
    function said(name, sioul) {
        return order.called[name] || sioul.text(name)
    }

    // Every place, in the menu's order.
    readonly property var all: [
        { page: 0, name: "ui-porch", iconName: "mail-folder-inbox" },
        { page: 10, name: "ui-health", iconName: "love" },
        { page: 7, name: "ui-projects", iconName: "folder-symbolic" },
        { page: 2, name: "ui-mail", iconName: "mail-message" },
        { page: 14, name: "texts-page-title", iconName: "sioul-texts" },
        { page: 4, name: "ui-agenda", iconName: "view-calendar" },
        { page: 1, name: "ui-tasks", iconName: "view-calendar-tasks" },
        { page: 5, name: "ui-contacts", iconName: "user-properties" },
        { page: 6, name: "ui-notes", iconName: "view-pim-notes" },
        { page: 13, name: "ui-papers", iconName: "view-certificate" },
        { page: 3, name: "ui-sites", iconName: "sioul-web" },
        { page: 18, name: "ui-bookmarks", iconName: "bookmarks-organize" },
        { page: 15, name: "ui-letters", iconName: "mail-read" },
        { page: 8, name: "ui-time", iconName: "clock" },
        { page: 9, name: "ui-budgets", iconName: "wallet-open" },
        { page: 17, name: "ui-supplies", iconName: "sioul-supplies" },
        { page: 20, name: "ui-clients", iconName: "system-users" }
    ]
    // The places this device shows, in that order.
    // A phone in clear keeps no bookmarks: their place waits there for the features' word (`hidden`),
    // so that it never shows for a moment as the window opens.
    readonly property var shown: order.all.filter(place => (place.page !== 18 || order.android !== true || order.features !== "") && order.hidden.indexOf(place.name) < 0)

    // The key of the place at `index` among those shown: Ctrl+1 to Ctrl+9 (Ctrl+0 is Settings); "" past the ninth.
    function keyAt(index) {
        return index >= 0 && index < 9 ? "Ctrl+" + (index + 1) : ""
    }
    // The page of the place at `index` among those shown, -1 when there is none.
    function pageAt(index) {
        return index >= 0 && index < order.shown.length ? order.shown[index].page : -1
    }
}
