// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Back after links (LinkTrail.qml, LinkBack.qml), on stand-ins for the window, its pages and
// its card host: one link then several, objects of one page, cards, a page chosen by hand,
// Money. Run by tools/qml-test.sh.

pragma ComponentBehavior: Bound

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 200

    Theme {
        id: testTheme
    }
    QtObject {
        id: mock

        property string status: ""
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
    }

    component Page: QtObject {
        property string openId: ""
        property real list: 0
        property int restored: 0
        readonly property bool canGoBack: openId !== ""
        function back() {
            openId = ""
        }
        function keptState() {
            return { open: openId, list: list }
        }
        function restoreState(state) {
            restored += 1
            if (state.open)
                openId = state.open
            list = state.list
        }
    }
    Page {
        id: projects
    }
    Page {
        id: contacts
    }
    // A page that says nothing of what it shows.
    QtObject {
        id: silent
    }
    QtObject {
        id: money

        property string openId: ""
        property int tab: 0
        readonly property bool canGoBack: money.openId !== "" || money.tab === 4 && money.invoices.invoice !== null
        property var invoices: QtObject {
            property var invoice: null
            property var external: null
            property string draftId: ""
            function back() {
                invoice = null
                external = null
            }
        }
        function openInvoice(number) {
            money.tab = 4
            money.openId = ""
            money.invoices.invoice = { number: number }
        }
    }
    QtObject {
        id: host

        property var ref: null
        property var previous: null
        property var older: []
        property var leftRef: null
        readonly property bool open: host.ref !== null
        function show(ref) {
            host.ref = ref
            host.previous = null
            host.older = []
        }
        function close() {
            host.show(null)
        }
        function back() {
            host.ref = host.previous
            host.previous = null
        }
    }
    QtObject {
        id: stand

        property bool compact: false
        property int page: 0
        property var all: ({ 0: silent, 5: contacts, 7: projects, 9: money })
        property var pageNames: ["porch", "", "", "", "", "contacts", "", "projects", "", "money"]
        readonly property var shownPage: stand.all[stand.page]
        property QtObject cardHost: host
        onPageChanged: {
            trail.pageLeft()
            // Money hidden goes back to its Overview.
            money.tab = 0
        }
        function linkBack() {
            if (host.previous !== null)
                host.back()
            else
                trail.back()
        }
        function open(page, item, id, title) {
            trail.leaving(title)
            stand.page = page
            item.openId = id
        }
    }
    LinkTrail {
        id: trail

        window: stand
    }
    LinkBack {
        id: bar

        width: 600
        sioul: mock
        theme: testTheme
        window: stand
        trail: trail
    }

    TestCase {
        name: "LinkTrail"
        when: windowShown

        function init() {
            stand.page = 0
            settle()
            projects.openId = ""
            contacts.openId = ""
            projects.list = 0
            money.openId = ""
            money.invoices.invoice = null
            host.close()
            trail.clear()
        }
        // What a link or Back opened is there.
        function settle() {
            wait(0)
            tryCompare(trail, "moving", false)
        }
        // A link followed, and the window back to rest.
        function link(page, item, id, title) {
            stand.open(page, item, id, title)
            settle()
        }
        function button() {
            return findChild(bar, "linkBack")
        }

        function test_several_links_one_by_one() {
            verify(!bar.visible)
            projects.list = 120
            link(7, projects, "house", "Move house")
            compare(button().words, "link-back-to porch")
            link(5, contacts, "noa", "Noa")
            compare(button().words, "link-back-to Move house")
            // The same page, another object.
            link(5, contacts, "sam", "Sam")
            compare(button().words, "link-back-to Noa")
            button().clicked()
            settle()
            compare([stand.page, contacts.openId], [5, "noa"])
            button().clicked()
            settle()
            compare([stand.page, projects.openId, projects.list], [7, "house", 120])
            button().clicked()
            settle()
            compare(stand.page, 0)
            verify(!bar.visible)
            verify(!trail.back(), "nothing further back")
        }

        // The list it was left at: what was opened in it since closes.
        function test_back_to_a_list() {
            stand.page = 7
            link(7, projects, "house", "")
            trail.back()
            compare([stand.page, projects.openId], [7, ""])
        }

        function test_a_link_that_leads_nowhere_leaves_no_step() {
            stand.page = 7
            trail.leaving("")
            settle()
            verify(!trail.any)
            // A card alone beside the page: its own Back.
            trail.leaving("")
            host.show({ kind: "task", title: "Form" })
            settle()
            verify(!trail.any)
        }

        function test_a_page_chosen_by_hand_ends_it() {
            link(7, projects, "house", "")
            verify(trail.any)
            stand.page = 5
            verify(!trail.any)
        }

        // A card and those behind it come back with their page; a new thing's form does not.
        function test_the_cards_come_back() {
            const task = { kind: "task", title: "Form" }
            const event = { kind: "event", title: "Dentist" }
            host.show(event)
            host.previous = task
            link(5, contacts, "noa", "Noa")
            compare(host.ref.title, "Dentist", "beside the page on a computer")
            compare(host.previous, null)
            compare(button().words, "link-back-to Dentist")
            host.show({ kind: "call", title: "A call" })
            button().clicked()
            settle()
            compare([stand.page, host.ref.title, host.previous.title], [0, "Dentist", "Form"])
            host.show({ kind: "task", title: "New", making: true })
            link(5, contacts, "noa", "Noa")
            host.close()
            trail.back()
            verify(!host.open)
        }

        // A phone's card closes as the place opens: shown again by Back.
        function test_on_a_phone() {
            stand.compact = true
            host.leftRef = { kind: "task", title: "Form" }
            link(5, contacts, "noa", "Noa")
            host.leftRef = null
            verify(!bar.visible, "its bar's own arrow")
            trail.back()
            compare([stand.page, host.ref.title], [0, "Form"])
            stand.compact = false
        }

        // A card's link whose page is known a while later: one Back gives the card.
        function test_a_place_known_later_leaves_one_step() {
            stand.compact = true
            host.leftRef = { kind: "task", title: "Form" }
            trail.leaving("")
            settle()
            host.leftRef = null
            link(5, contacts, "noa", "Noa")
            compare(trail.steps.length, 1)
            trail.back()
            compare([stand.page, host.ref.title], [0, "Form"])
            stand.compact = false
        }

        // A card's link to the page under it, then another card's link there: the first card stays Back's.
        function test_the_first_card_is_not_lost() {
            stand.compact = true
            host.leftRef = { kind: "task", title: "Form" }
            trail.leaving("")
            settle()
            host.leftRef = null
            trail.leaving("")
            host.show({ kind: "call", title: "A call" })
            settle()
            compare(trail.steps.length, 1)
            trail.stepBack()
            verify(!host.open)
            trail.stepBack()
            compare(host.ref.title, "Form")
            stand.compact = false
        }

        // On a phone, what you open yourself where a link led goes back to its list first.
        function test_opened_by_hand_goes_to_its_list() {
            stand.compact = true
            link(7, projects, "", "")
            projects.openId = "house"
            // A link that leads nowhere changes nothing of it.
            trail.leaving("")
            settle()
            trail.stepBack()
            compare([stand.page, projects.openId], [7, ""])
            trail.stepBack()
            settle()
            compare(stand.page, 0)
            // Opened by the link, closed, another opened by hand.
            link(7, projects, "house", "")
            projects.openId = ""
            projects.openId = "garden"
            trail.stepBack()
            compare([stand.page, projects.openId], [7, ""])
            trail.stepBack()
            compare(stand.page, 0)
            settle()
            // Opened by the link: straight back.
            link(7, projects, "house", "")
            trail.stepBack()
            compare(stand.page, 0)
            settle()
            stand.compact = false
        }

        // Money opens on its Overview each time: its invoice, its budget, shown again.
        function test_money() {
            stand.page = 9
            money.openInvoice("2027-1")
            link(5, contacts, "noa", "Noa")
            money.invoices.invoice = null
            trail.back()
            compare([stand.page, money.tab, money.invoices.invoice.number], [9, 4, "2027-1"])
            // Left at the invoices' list: the one a link opened closes.
            settle()
            trail.clear()
            stand.page = 9
            money.tab = 4
            money.invoices.back()
            trail.leaving("")
            money.openInvoice("2027-2")
            settle()
            trail.back()
            compare([money.tab, money.invoices.invoice], [4, null])
            // The same after a third page, and for an invoice an extension brought.
            settle()
            link(5, contacts, "noa", "Noa")
            trail.leaving("")
            stand.page = 9
            money.tab = 4
            money.invoices.external = { address: "sioul:external-invoice/a" }
            settle()
            trail.back()
            settle()
            trail.back()
            compare([stand.page, money.tab, money.invoices.external], [9, 4, null])
            settle()
            trail.clear()
            stand.page = 9
            money.tab = 1
            money.openId = "home"
            link(5, contacts, "noa", "Noa")
            trail.back()
            compare([money.tab, money.openId], [1, "home"])
        }

        function test_as_many_steps_as_anyone_goes_back() {
            for (let i = 0; i < 40; i++)
                link(5, contacts, "c" + i, "")
            compare(trail.steps.length, 30)
        }
    }
}
