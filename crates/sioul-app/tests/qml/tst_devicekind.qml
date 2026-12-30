// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Android is not necessarily a phone (docs/android.md, "Tablets"), on a
// stand-in for Sioul: the places (Places.qml) list Texts on every device, a
// phone with telephony of its own too (`sioul.telephony`: since 14 December
// 2026 it shows its texts as objects, docs/texts.md); their rows are a
// finger's on a touch screen or in a narrow window, a pointer's elsewhere,
// whatever the system; the places in the menu's order (PlaceOrder.qml), their
// keys by their place in it. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1280
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property bool busy: false
        // The last routine fetch, said in the refresh button's tip (backend.rs's `synced`).
        property string synced: ""
        // Whether this system has calls and texts (devicekind.rs).
        property bool telephony: false
        // What the device is: "phone", "tablet" or "computer".
        property string deviceKind: "tablet"

        function text(key) {
            return key
        }
        function syncNow() {
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property bool ownTitleBar: false
        property int page: 0
        property bool placesOpen: false
        property string reviewDay: ""

        function sayRailTip(item, shown, ms) {
        }
        function showNewMenu() {
        }
        function togglePlaces(named) {
        }
    }

    Component {
        id: placesComponent

        Places {
            width: 220
            height: 760
            window: fakeWindow
            theme: testTheme
            sioul: mock
            named: true
        }
    }

    TestCase {
        name: "DeviceKind"
        when: windowShown

        function cleanup() {
            mock.synced = ""
            mock.telephony = false
            fakeWindow.compact = false
            testTheme.touch = false
        }

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }

        // "Mail fetched at 10:14." is a past event: the refresh button's tip says it, on a
        // line of its own, never the status line (the redesign of « now », choice 9).
        function test_the_last_fetch_is_said_by_the_refresh_button() {
            const places = createTemporaryObject(placesComponent, root)
            waitForRendering(places)
            const refresh = all(places, i => i.iconName === "view-refresh")[0]
            verify(refresh !== undefined, "the refresh button")
            compare(refresh.tip, "ui-refresh-all (F5)")
            mock.synced = "Mail fetched at 10:14."
            compare(refresh.tip, "ui-refresh-all (F5)\nMail fetched at 10:14.")
        }

        function names(places) {
            const out = []
            for (let i = 0; i < places.repeater.count; i++)
                out.push(places.repeater.itemAt(i).name)
            return out
        }

        // Texts is a place on every device (14 December 2026, the owner's words: "shown on
        // Android too"): a computer, a tablet without a SIM, which shows the phone's texts, and
        // a phone, which shows its own as objects to make things from (its messages app still
        // writes them); the places after it keep their places and keys.
        function test_texts_is_a_place_on_every_device() {
            const places = createTemporaryObject(placesComponent, root)
            verify(names(places).indexOf("texts-page-title") >= 0, "a tablet without a SIM: " + names(places))
            mock.telephony = true
            wait(50)
            compare(names(places).indexOf("texts-page-title"), 4, "with telephony, a place too")
            compare(names(places)[5], "ui-agenda", "the places after it where they were")
            compare(places.repeater.itemAt(5).keys, "Ctrl+6", "and their keys")
        }

        // The menu's order (the owner's word of 4 December 2026): Projects third, the
        // umbrella of what follows; Ctrl+1 to Ctrl+9 are the first nine places
        // as drawn, the others have no key.
        function test_the_places_in_the_menus_order() {
            const places = createTemporaryObject(placesComponent, root)
            compare(names(places).join(" "), "ui-porch ui-health ui-projects ui-mail texts-page-title ui-agenda ui-tasks ui-contacts ui-notes ui-papers ui-sites ui-bookmarks ui-letters ui-time ui-budgets ui-supplies ui-clients")
            compare(places.repeater.itemAt(0).keys, "Ctrl+1")
            compare(places.repeater.itemAt(2).keys, "Ctrl+3", "Projects")
            compare(places.repeater.itemAt(8).keys, "Ctrl+9", "Notes, the ninth")
            compare(places.repeater.itemAt(9).keys, "", "Papers, the tenth, has none: Ctrl+0 opens Settings")
        }

        // A place far down the list, Clients the last, comes into view chosen: as the drawer opens on a
        // phone and as the page changes, in a list too short for every place.
        function test_the_place_shown_comes_into_view() {
            fakeWindow.page = 0
            const places = createTemporaryObject(placesComponent, root, { height: 420 })
            tryVerify(() => places.list.interactive, 2000, "a list shorter than its places")
            compare(places.list.contentY, 0)
            const last = places.repeater.itemAt(places.repeater.count - 1)
            compare(last.name, "ui-clients")
            fakeWindow.page = 20
            tryVerify(() => last.y + last.height <= places.list.contentY + places.list.height + 0.5, 2000, "Clients in view")
            places.list.contentY = 0
            fakeWindow.placesOpen = true
            tryVerify(() => places.list.contentY > 0, 2000, "in view again as the drawer opens")
            fakeWindow.placesOpen = false
            // Made while the page was already chosen (a phone's drawer made as it first opens).
            const later = createTemporaryObject(placesComponent, root, { height: 420 })
            tryVerify(() => later.list.contentY > 0, 2000, "in view as the list is made")
            fakeWindow.page = 0
        }

        // Rules are no place of things: their button is in the bar at the column's foot, right after
        // Accounts, before Settings and Refresh (the owner's word of 5 December 2026), and opens their page.
        function test_rules_in_the_bar_after_accounts() {
            const places = createTemporaryObject(placesComponent, root)
            verify(names(places).indexOf("ui-rules") < 0, "not among the places of things")
            const foot = findChild(places, "placesFoot")
            verify(foot !== null)
            const bar = []
            for (let i = 0; i < foot.children.length; ++i) {
                const kid = foot.children[i]
                if (kid.name !== undefined && kid.visible)
                    bar.push(kid)
            }
            compare(bar.map(b => b.name).join(" "), "ui-accounts ui-rules ui-parameters ui-refresh-short")
            fakeWindow.page = 0
            bar[1].chosen()
            compare(fakeWindow.page, 19, "Rules' page opens")
            verify(bar[1].current, "shown chosen")
            fakeWindow.page = 0
        }

        // A row is a finger's on a touch screen (a tablet's, wide as it is) or in
        // a narrow window, a pointer's otherwise: never decided by the system.
        function test_a_row_follows_touch_and_room() {
            const places = createTemporaryObject(placesComponent, root)
            compare(places.row, 36, "a pointer's, wide and without touch")
            testTheme.touch = true
            compare(places.row, 44, "a tablet's touch screen, wide")
            testTheme.touch = false
            fakeWindow.compact = true
            compare(places.row, 44, "a narrow window")
        }
    }
}
