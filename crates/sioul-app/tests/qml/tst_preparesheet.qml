// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Préparer ce qu'il faut » (PrepareSheet.qml; shared supplies B4) on a
// stand-in for Sioul: what it offers is asked off the window's thread and
// taken when it comes; « Pour » lists the things chosen, one left out by its
// tick; the shopping or the list to bring, one or the other; « Qui » is you
// alone until the events' guests are ticked, each then assigned; « Liste »
// starts on the one proposed; « Préparer » sends the whole order once. The
// selection's bar offers it for the things picked (BatchBar.qml). Invented
// meals and people.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 600
    height: 700

    App.Theme {
        id: testTheme
    }

    readonly property string offered: JSON.stringify({
        things: [{ uri: "sioul:event/zz-meal", title: "Zz dinner", start: 10 }, { uri: "sioul:event/zz-class", title: "Zz cooking class", start: 20 }],
        guests: [{ address: "noe@example.org", name: "Zz Noé" }, { address: "sam@example.org", name: "" }],
        lists: [{ id: "local/tasks", name: "Tasks" }, { id: "work/home", name: "Home" }],
        list: "work/home"
    })

    QtObject {
        id: mock

        property var asked: []
        property var orders: []
        property string kept: ""

        signal answered(string key, string answer)

        function text(key) { return key }
        function ask(kind, args) {
            mock.asked = mock.asked.concat([kind + " " + args])
            return mock.kept
        }
        function prepareSuppliesAs(order) {
            mock.orders = mock.orders.concat([JSON.parse(order)])
            return ""
        }
    }

    Component {
        id: sheetComponent

        App.PrepareSheet {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: barComponent

        App.BatchBar {
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "PrepareSheet"
        when: windowShown

        function init() {
            mock.asked = []
            mock.orders = []
            mock.kept = ""
        }

        function find(item, name, seen) {
            seen = seen || []
            if (!item || seen.indexOf(item) >= 0)
                return null
            seen.push(item)
            if (item.objectName === name)
                return item
            for (const list of [item.children, item.data, item.contentData]) {
                if (!list)
                    continue
                for (let i = 0; i < list.length; ++i) {
                    const found = find(list[i], name, seen)
                    if (found)
                        return found
                }
            }
            if (item.contentItem && item.contentItem !== item)
                return find(item.contentItem, name, seen)
            if (item.footer)
                return find(item.footer, name, seen)
            return null
        }

        // Asked off the window's thread, taken when it comes; every choice made by a press.
        function test_the_sheet_sends_the_whole_order_once() {
            const sheet = createTemporaryObject(sheetComponent, root)
            sheet.begin(["sioul:event/zz-meal", "sioul:event/zz-class"])
            compare(mock.asked, ["prepare-sheet " + JSON.stringify({ for: ["sioul:event/zz-meal", "sioul:event/zz-class"] })])
            compare(sheet.offered, null, "nothing yet")
            mock.answered("prepare-sheet " + JSON.stringify({ for: ["sioul:event/zz-meal", "sioul:event/zz-class"] }), root.offered)
            compare(sheet.offered.things.length, 2)
            compare(sheet.list, "work/home", "the list proposed")
            tryVerify(() => sheet.opened)
            const guests = find(sheet, "prepareGuests")
            verify(guests && guests.visible, "the events have guests")
            verify(!find(sheet, "prepareYou").enabled && find(sheet, "prepareYou").checked, "you, always")
            find(sheet, "prepareFor:sioul:event/zz-class").toggle()
            find(sheet, "prepareFor:sioul:event/zz-class").toggled()
            find(sheet, "prepareBring").toggle()
            find(sheet, "prepareBring").toggled()
            guests.toggle()
            guests.toggled()
            sheet.accept()
            compare(mock.orders.length, 1)
            compare(mock.orders[0], { for: ["sioul:event/zz-meal"], what: "bring", guests: ["noe@example.org", "sam@example.org"], list: "work/home" })
        }

        // You alone unless the guests are ticked; a sheet asked again starts from its defaults.
        function test_you_alone_until_the_guests_are_ticked() {
            mock.kept = root.offered
            const sheet = createTemporaryObject(sheetComponent, root)
            sheet.begin(["sioul:event/zz-meal"])
            compare(sheet.offered.guests.length, 2, "the answer kept: at once")
            sheet.make()
            compare([mock.orders[0].what, mock.orders[0].guests.length, mock.orders[0].for.length], ["shopping", 0, 2])
        }

        // The selection's bar: « Préparer ce qu'il faut… » for the things picked, by their addresses.
        function test_the_selection_offers_the_sheet() {
            const bar = createTemporaryObject(barComponent, root, { things: [{ thing: "event", uid: "zz-meal", key: "k1" }, { thing: "task", uid: "zz-shop", key: "k2" }] })
            let asked = null
            bar.prepare.connect(uris => asked = uris)
            const act = find(bar, "batchPrepare")
            verify(act && act.enabled && !act.visible, "no button of its own in the row")
            verify(find(bar, "batchMore").visible, "⋮ holds it")
            find(bar, "batchMore").clicked()
            const item = find(bar, "more:batchPrepare")
            verify(item)
            tryVerify(() => item.visible, 1000, "in ⋮ once open")
            verify(!find(bar, "more:batchDelete").visible, "what has its button stays out of ⋮")
            item.triggered()
            compare(asked, ["sioul:event/zz-meal", "sioul:task/zz-shop"])
        }
    }
}
