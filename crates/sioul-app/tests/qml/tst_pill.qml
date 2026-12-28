// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A card's pill (Pill.qml; the event card's design, step 1): its looks (a
// frame and an arrow where it edits, none where it does not, faint while
// nothing is said), never the focus, its icon, and the name a screen reader
// hears. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 400

    Theme {
        id: testTheme
    }

    Component {
        id: pillComponent

        Pill {
            theme: testTheme
        }
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; ++i) {
            const found = find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        name: "pill"
        when: windowShown

        function test_an_editing_pill_is_framed_with_its_arrow() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Admin" })
            compare(pill.background.border.width, 1, "framed")
            verify(pill.focusPolicy === Qt.NoFocus, "never the focus")
            compare(pill.Accessible.name, "Admin")
            verify(!find(pill.contentItem, "pillIcon").visible, "no icon unless given")
        }

        function test_a_read_only_pill_has_no_frame_nor_arrow() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Kim's agenda", readOnly: true })
            compare(pill.background.border.width, 0, "no frame")
            compare(pill.background.color, Qt.rgba(0, 0, 0, 0), "nothing behind it")
            const arrow = pill.contentItem.children[pill.contentItem.children.length - 1]
            verify(!arrow.visible, "no arrow")
            verify(pill.focusPolicy === Qt.NoFocus)
        }

        function test_its_icon_and_its_faint_word() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Category", faint: true, iconName: "tag" })
            verify(find(pill.contentItem, "pillIcon").visible, "its icon")
            compare(find(pill.contentItem, "pillWord").color, testTheme.muted, "faint while nothing is said")
            pill.chosen = true
            compare(pill.background.border.width, 2, "its editor open under it")
        }

        // A category with a colour of its own tints its frame, icon and word; faint, it does not.
        function test_a_tint_colours_its_frame_icon_and_word() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Choir", iconName: "tag", tint: "#d1335f" })
            compare(pill.background.border.color, Qt.color("#d1335f"), "its frame")
            compare(find(pill.contentItem, "pillWord").color, Qt.color("#d1335f"), "its word")
            compare(find(pill.contentItem, "pillIcon").color, Qt.color("#d1335f"), "its icon")
            pill.faint = true
            compare(find(pill.contentItem, "pillWord").color, testTheme.muted, "faint: muted")
        }

        // A list's or an agenda's colour dot stands in the icon's place.
        function test_a_dot_in_the_icons_place() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Home", dot: "#00805d" })
            verify(find(pill.contentItem, "pillDot").visible, "its dot")
            verify(!find(pill.contentItem, "pillIcon").visible)
            pill.iconName = "view-calendar-tasks"
            verify(!find(pill.contentItem, "pillDot").visible, "an icon wins")
            pill.iconName = ""
            pill.tagIcon = "tag"
            verify(find(pill.contentItem, "pillIcon").visible, "a tag's own icon")
            verify(!find(pill.contentItem, "pillDot").visible)
        }

        // A domain's pill (card-unity, 24 December 2026): its icon becomes the domains' disc, a part
        // each in its domain's colour, the Week's (Theme.areaColour): one domain, a full disc of its
        // colour; two, two halves, in the order Sioul writes them (work before leisure), clockwise
        // from the top; none, or a word the theme does not know, the grey icon as before.
        function test_a_domain_s_pill_draws_its_domains_in_their_colours() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Work", iconName: "sioul-areas", domains: ["work"] })
            const mark = () => find(pill.contentItem, "pillMark")
            tryVerify(() => mark().item !== null, 2000, "its disc")
            verify(!find(pill.contentItem, "pillIcon").visible, "the disc in the icon's place")
            compare(mark().item.parts, [String(testTheme.areaColour("work"))], "one part, work's colour")
            // Drawn at the next frame: looked at until it is.
            // (The pill grabbed whole, the disc's pixels at its place: an item grabbed alone inside
            // another's padding reads the window at the wrong place.)
            const at = (x, y) => {
                const p = mark().mapToItem(pill, 0, 0)
                return grabImage(pill).pixel(Math.round(p.x) + x, Math.round(p.y) + y)
            }
            tryVerify(() => Qt.colorEqual(at(8, 3), testTheme.areaColour("work")) && Qt.colorEqual(at(8, 13), testTheme.areaColour("work")), 3000, "a full disc of work's colour")
            pill.domains = ["leisure", "work"]
            compare(mark().item.parts, [String(testTheme.areaColour("work")), String(testTheme.areaColour("leisure"))], "work first, as Sioul writes them")
            tryVerify(() => Qt.colorEqual(at(12, 8), testTheme.areaColour("work")) && Qt.colorEqual(at(3, 8), testTheme.areaColour("leisure")), 3000, "work's half on the right, leisure's on the left")
            verify(!Qt.colorEqual(testTheme.areaColour("household"), testTheme.areaColour("work")) && !Qt.colorEqual(testTheme.areaColour("admin"), testTheme.areaColour("leisure")), "four colours apart")
            pill.domains = []
            verify(!mark().active, "nothing said: no disc")
            verify(find(pill.contentItem, "pillIcon").visible, "the grey icon")
            pill.domains = ["unknown"]
            verify(!mark().active, "a word not known: no disc")
            verify(find(pill.contentItem, "pillIcon").visible)
        }

        // The owner's decision of 22 December 2026: three wedges, work, admin and leisure in that
        // order clockwise from the top, around « Ménage » at the centre; « Ménage » alone, the
        // centre alone; nothing said, nothing drawn. Drawn as vectors (28 December 2026).
        function test_household_is_the_centre_of_three_wedges() {
            const pill = createTemporaryObject(pillComponent, root, { word: "All four", iconName: "sioul-areas", domains: ["household", "leisure", "admin", "work"] })
            const mark = () => find(pill.contentItem, "pillMark")
            tryVerify(() => mark().item !== null, 2000, "its disc")
            compare(mark().item.parts, [String(testTheme.areaColour("work")), String(testTheme.areaColour("admin")), String(testTheme.areaColour("leisure"))], "three wedges, in Sioul's order")
            compare(mark().item.centre, String(testTheme.areaColour("household")), "« Ménage », the centre")
            const at = (x, y) => {
                const p = mark().mapToItem(pill, 0, 0)
                return grabImage(pill).pixel(Math.round(p.x) + x, Math.round(p.y) + y)
            }
            tryVerify(() => Qt.colorEqual(at(8, 8), testTheme.areaColour("household")), 3000, "the centre in household's colour")
            tryVerify(() => Qt.colorEqual(at(12, 4), testTheme.areaColour("work")), 3000, "work's wedge from the top, clockwise")
            pill.domains = ["household"]
            compare(mark().item.parts, [], "no wedge")
            compare(mark().item.centre, String(testTheme.areaColour("household")))
            pill.domains = ["admin", "work"]
            compare(mark().item.parts, [String(testTheme.areaColour("work")), String(testTheme.areaColour("admin"))])
            compare(mark().item.centre, "", "no centre")
            pill.domains = []
            verify(!mark().active, "nothing said: nothing drawn")
        }

        // The Week's band and a card's pill draw a domain in the same colour, the theme's.
        function test_a_domain_has_one_colour() {
            compare(testTheme.areaColour("work"), testTheme.chartColors[0])
            compare(testTheme.areaColour("admin"), testTheme.chartColors[1])
            compare(testTheme.areaColour("leisure"), testTheme.chartColors[2])
            compare(testTheme.areaColour("household"), testTheme.chartColors[4])
            compare(testTheme.areaIds, ["work", "admin", "household", "leisure"])
        }

        // A read-only pill opens nothing of its own and never takes the focus.
        function test_a_read_only_pill_takes_no_focus() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Kim", readOnly: true })
            pill.forceActiveFocus()
            verify(pill.focusPolicy === Qt.NoFocus)
            compare(pill.Accessible.name, "Kim", "the name a screen reader hears")
        }
    }
}
