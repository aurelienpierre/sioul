// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's keys that go somewhere (docs/qt-quick.md, "The keyboard's
// focus"): Ctrl+1 to Ctrl+9 the first nine places as the column shows them
// (PlaceOrder.qml), Ctrl+0 Settings; Ctrl+Page Up and Ctrl+Page Down the place
// above and below; Ctrl+Tab and Ctrl+Shift+Tab the next tab of the page and
// the one before, around the ends; Ctrl+F the page's search; F6 and Shift+F6
// the next region and the one before: the places, the page's head, the page,
// the card, the status line.
//
// The digits are read by the key's place too (`byPlace`, asked by the frame,
// BackFrame.qml, for a key nothing took): on a BÉPO or an AZERTY keyboard, the
// digit row gives signs without Shift. Nothing here acts while a popup is
// open: Qt holds a window's shortcuts back then.
//
// A page says its search by an item holding `pageSearch` (ViewHead.qml has
// one); its tabs are its first row of Tabs.qml that shows. tst_windowkeys.qml
// checks it all.

import QtQuick

Item {
    id: keys

    // The window: `page` (which one is shown) and `shownPage` (its item, or null).
    required property var host
    // The places in the column's order (PlaceOrder.qml).
    required property var order
    // The tabs the window's bar holds in the page's place (a phone's agenda), or null.
    property Item tabsInBar: null
    // The regions around the page, in the order they are read; null, or an item not shown, is passed over.
    property Item placesRegion: null
    property Item cardRegion: null
    property Item statusRegion: null
    // The card lies over the whole page (a phone): the page is no region then.
    property bool covered: false

    // Settings, the page Ctrl+0 opens.
    readonly property int settingsPage: 12
    // Every page of the column, from the top: the places, then the foot's own.
    readonly property var column: keys.order.shown.map(place => place.page).concat([11, 19, keys.settingsPage])

    // Where each region's keyboard was, by the region's name.
    property var lastIn: ({})

    // The digit key `n`: a place, or Settings.
    function digit(n: int) {
        const page = n === 0 ? keys.settingsPage : keys.order.pageAt(n - 1)
        if (page >= 0)
            keys.host.page = page
    }

    // The digit whose key has this scan code, -1 for any other key: evdev's codes, 8 more
    // on X11 and Wayland; Windows has the same ones as evdev. A Mac's codes are not given to QML.
    function digitAt(scanCode: int, system: string): int {
        if (system === "osx" || system === "macos")
            return -1
        const code = scanCode - (system === "windows" || system === "android" ? 0 : 8)
        return code >= 2 && code <= 11 ? (code - 1) % 10 : -1
    }

    // A key nothing took: Ctrl with a key of the digit row, whatever it writes. True when it was one.
    function byPlace(event: var): bool {
        if ((event.modifiers & ~Qt.KeypadModifier) !== Qt.ControlModifier)
            return false
        const n = keys.digitAt(event.nativeScanCode, Qt.platform.os)
        if (n < 0)
            return false
        keys.digit(n)
        return true
    }

    // The place above (-1) or below (1) in the column; nothing past its ends.
    function step(by: int) {
        const at = keys.column.indexOf(keys.host.page)
        const to = at < 0 ? (by > 0 ? 0 : keys.column.length - 1) : at + by
        if (to >= 0 && to < keys.column.length)
            keys.host.page = keys.column[to]
    }

    // The first item under `from`, itself included, that shows and that `wanted` takes, level by level; null for none.
    function find(from: var, wanted: var): var {
        let level = from ? [from] : []
        while (level.length > 0) {
            const next = []
            for (const item of level) {
                if (!item || !item.visible)
                    continue
                if (wanted(item))
                    return item
                for (let i = 0; i < item.children.length; ++i)
                    next.push(item.children[i])
            }
            level = next
        }
        return null
    }

    // The page's tabs, after (1) or before (-1) the one shown.
    function tab(by: int) {
        const isRow = item => item.tabRepeater !== undefined && item.model.length > 1
        const row = keys.find(keys.tabsInBar, isRow) || keys.find(keys.host.shownPage, isRow)
        if (row)
            row.step(by)
    }

    // The page's search, its words chosen to be written over.
    function search() {
        const holder = keys.find(keys.host.shownPage, item => item.pageSearch !== undefined && item.pageSearch !== null && item.pageSearch.visible && item.pageSearch.enabled)
        if (!holder)
            return
        holder.pageSearch.forceActiveFocus(Qt.ShortcutFocusReason)
        holder.pageSearch.selectAll()
    }

    function inside(item: var, region: var): bool {
        for (let at = item; at; at = at.parent)
            if (at === region)
                return true
        return false
    }

    // The regions that show, in the order they are read: { name, item, less }, `less` a part
    // of it that is a region of its own (the page's head).
    function regions(): var {
        const page = keys.covered ? null : keys.host.shownPage || null
        const head = keys.find(page, item => item.toolsLine !== undefined && item.pageSearch !== undefined)
        return [
            { name: "places", item: keys.placesRegion, less: null },
            { name: "head", item: head, less: null },
            { name: "page", item: page, less: head },
            { name: "card", item: keys.cardRegion, less: null },
            { name: "status", item: keys.statusRegion, less: null }
        ].filter(region => region.item && region.item.visible && region.item.width > 0 && region.item.height > 0)
    }

    function holds(region: var, item: var): bool {
        return keys.inside(item, region.item) && !(region.less && keys.inside(item, region.less))
    }

    // Where the keyboard goes in a region: where it was there last, else its first control; null for none.
    function entry(region: var): var {
        const was = keys.lastIn[region.name]
        try {
            if (was && was.visible && was.enabled && keys.holds(region, was))
                return was
        } catch (gone) {
            // A row that left its list since.
        }
        let at = region.item
        for (let i = 0; i < 400; ++i) {
            at = at.nextItemInFocusChain(true)
            if (!at || !keys.inside(at, region.item))
                return null
            if (keys.holds(region, at))
                return at
        }
        return null
    }

    // The keyboard to the next region (1) or the one before (-1), around the ends; one with nothing to reach is passed over.
    function region(by: int) {
        const all = keys.regions()
        const now = keys.Window.activeFocusItem
        const from = all.findIndex(region => keys.holds(region, now))
        if (from >= 0)
            keys.lastIn[all[from].name] = now
        for (let i = 1; i <= all.length; ++i) {
            const at = from < 0 ? (by > 0 ? i - 1 : all.length - i) : ((from + by * i) % all.length + all.length) % all.length
            const item = at === from ? null : keys.entry(all[at])
            if (item) {
                item.forceActiveFocus(Qt.ShortcutFocusReason)
                return
            }
        }
    }

    Shortcut {
        sequence: "Ctrl+1"
        onActivated: keys.digit(1)
    }
    Shortcut {
        sequence: "Ctrl+2"
        onActivated: keys.digit(2)
    }
    Shortcut {
        sequence: "Ctrl+3"
        onActivated: keys.digit(3)
    }
    Shortcut {
        sequence: "Ctrl+4"
        onActivated: keys.digit(4)
    }
    Shortcut {
        sequence: "Ctrl+5"
        onActivated: keys.digit(5)
    }
    Shortcut {
        sequence: "Ctrl+6"
        onActivated: keys.digit(6)
    }
    Shortcut {
        sequence: "Ctrl+7"
        onActivated: keys.digit(7)
    }
    Shortcut {
        sequence: "Ctrl+8"
        onActivated: keys.digit(8)
    }
    Shortcut {
        sequence: "Ctrl+9"
        onActivated: keys.digit(9)
    }
    Shortcut {
        sequence: "Ctrl+0"
        onActivated: keys.digit(0)
    }
    Shortcut {
        sequence: "Ctrl+PgUp"
        onActivated: keys.step(-1)
    }
    Shortcut {
        sequence: "Ctrl+PgDown"
        onActivated: keys.step(1)
    }
    Shortcut {
        sequence: "Ctrl+Tab"
        onActivated: keys.tab(1)
    }
    Shortcut {
        sequence: "Ctrl+Shift+Tab"
        onActivated: keys.tab(-1)
    }
    Shortcut {
        sequences: [StandardKey.Find]
        onActivated: keys.search()
    }
    Shortcut {
        sequence: "F6"
        onActivated: keys.region(1)
    }
    Shortcut {
        sequence: "Shift+F6"
        onActivated: keys.region(-1)
    }
}
