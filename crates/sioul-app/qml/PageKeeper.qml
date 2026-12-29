// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's pages, made and let go (docs/qt-quick.md, "How pages live"). A
// page is made the first time it shows, or the first time something asks it
// (`withPage`), and let go once it has not shown for a while (`delay`): two
// minutes on a phone, fifteen on a computer, so that a tour of every place
// does not leave every page in memory (about 55 MB of a phone's native heap
// each, measured on 28 December 2026). Always kept:
//
// - the page shown and the one shown before it;
// - a page holding words typed in it (`typed`): a field of the page whose text
//   changed while it had the keyboard, or after, until another field took the
//   keyboard (a paste from its own menu, a button that fills it), as long as it
//   exists and holds other words than before; a field of a popup opened over
//   the page, while it shows; unless the field, or an item it lies in, says its
//   words are safe without the page (`typedKept`: saved as typed or when left,
//   or held by the page's own `keepMade` and `keptState`);
// - a page with one of its popups open (a menu, a dialog, a sheet);
// - a page that says it holds something it would lose (its `keepMade`, a
//   property or a function: a voice memo recording, a site open in it, an act
//   asked and not yet answered).
//
// Let go, a page goes whole: its items, and with them their pictures, which
// QML's picture cache gives back once no item shows them (beyond 2 MB at once,
// the rest a quarter every 30 seconds: qquickpixmapcache.cpp); its script
// memory is collected a moment later (`gc()`), once for a round of pages let
// go, and then the C allocator is asked to hand the pages it freed back to the
// system (`collected`, which the window hands to Sioul: Android's and glibc's
// allocators keep freed memory otherwise). Before it goes, it may write
// what waits (its `leaving()`) and give what it showed (its `keptState()`),
// which it is given back first when made again (its `restoreState(state)`),
// before any call that made it. Its scroll and its lines are kept as at a
// start (KeptScroll.qml, the view's kept lines), its data read again from
// Sioul's views. Never while the documentation's pictures are taken
// (`releasing`), whose steps reach every page.
//
// Whatever reaches a page that may not be made asks it through `withPage`:
// made if need be (a page loaded asynchronously, its calls wait, in order),
// then the call, the page's delay started again. Setting the window's page
// first and calling the page at once works as before: the page shown is made
// before the next line (its Loader is synchronous, `make`).

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: keeper

    // The pages' Loaders, by their place in the window's stack (none until given).
    required property var loaders
    // Each page's file, by place; "" where this device has none (Bookmarks on a phone).
    property var files: []
    // What each page is made with, by place.
    property var given: index => ({})
    // The page shown, and the one shown before it: both always kept.
    property int shown: 0
    property int before: -1
    // Which pages are asked made, by place (`{3: true}`): made at once when one is added.
    property var made: ({})
    // False while the documentation's pictures are taken: every page kept.
    property bool releasing: true

    // How long a page stays made once it no longer shows. One place for both: a phone has
    // little memory and builds a page again in 190 to 340 ms (28 December 2026).
    readonly property int phoneDelay: 2 * 60 * 1000
    readonly property int computerDelay: 15 * 60 * 1000
    property int delay: Qt.platform.os === "android" ? keeper.phoneDelay : keeper.computerDelay

    // When each page made last stopped showing or was last asked (Date.now()), by place.
    property var lastSeen: ({})
    // The calls waiting for a page being made, by place, in the order they were asked.
    property var waiting: ({})
    // What a page gave as it went (`keptState()`), given back when it is made again, by place.
    property var keptStates: ({})
    // The fields typed in, by place: {field, before, over} (`over`: a popup's, over the page).
    property var typed: ({})
    // The field that had the keyboard last, watched for typing until another field takes it.
    property var watched: null
    // How many pages were let go since the window opened (the log, the tests).
    property int released: 0
    // A round of pages let go, collected (`gc()`), a second after the last one went: the window
    // asks Sioul to hand the freed memory back to the system then (`handBackMemory`), once a round.
    signal collected
    // Why each page held was last said kept in the log, by place: said again only when it changes.
    property var keptSaid: ({})
    // Pages held by their own `keepMade` given as a property: not looked at again until it
    // changes (`keepMadeChanged`), so that a page always kept (the Sites page on a computer)
    // never wakes the window, by place.
    property var quiet: ({})
    // The pages whose file failed to load, said once in the log, by place.
    property var failedSaid: ({})

    width: 0
    height: 0
    visible: false

    // The page shown until now (`onShownChanged`), -1 before the keeper is complete.
    property int was: -1

    onMadeChanged: keeper.makeAll()
    onShownChanged: {
        const was = keeper.was
        keeper.was = keeper.shown
        if (was >= 0 && was !== keeper.shown) {
            keeper.before = was
            keeper.seen(was)
        }
        keeper.schedule()
    }
    onDelayChanged: keeper.schedule()
    onReleasingChanged: keeper.schedule()

    // Each Loader's `loaded` and `statusChanged`, heard while the keeper lives (an asynchronous
    // page's calls, or a page that failed to load).
    property var listening: []
    function heardLoaded() {
        delivery.restart()
    }
    Component.onCompleted: {
        keeper.was = keeper.shown
        keeper.listening = (keeper.loaders || []).slice()
        for (const loader of keeper.listening) {
            loader.loaded.connect(keeper.heardLoaded)
            loader.statusChanged.connect(keeper.heardLoaded)
        }
    }
    Component.onDestruction: {
        for (const loader of keeper.listening) {
            try {
                loader.loaded.disconnect(keeper.heardLoaded)
                loader.statusChanged.disconnect(keeper.heardLoaded)
            } catch (gone) {
                // The Loader went first.
            }
        }
    }

    // Whether a page is made now.
    function isMade(index) {
        const loader = (keeper.loaders || [])[index]
        return loader !== undefined && loader !== null && loader.status === Loader.Ready && loader.item !== null
    }

    // The pages made now, by place (the tests, the log).
    function madeNow() {
        const now = []
        for (let i = 0; i < (keeper.loaders || []).length; i++) {
            if (keeper.isMade(i))
                now.push(i)
        }
        return now
    }

    // Asked made: made now, or as soon as its Loader has its file (an asynchronous one).
    function make(index) {
        if (keeper.made[index] === true)
            return
        const made = Object.assign({}, keeper.made)
        made[index] = true
        keeper.made = made
    }

    // Every page asked made and not yet: made from its file, with what it is given; a page let
    // go before is given back what it showed, first.
    function makeAll() {
        for (let i = 0; i < (keeper.loaders || []).length; i++) {
            const loader = keeper.loaders[i]
            if (keeper.made[i] !== true || loader.status !== Loader.Null || (keeper.files[i] || "") === "")
                continue
            const began = Date.now()
            loader.setSource(keeper.files[i], keeper.given(i))
            // How long each page takes to make, in the log (a phone's: adb logcat).
            console.info("sioul-perf: " + keeper.files[i] + " made in " + (Date.now() - began) + " ms")
            keeper.seen(i)
            if (keeper.keptStates[i] !== undefined) {
                const state = keeper.keptStates[i]
                delete keeper.keptStates[i]
                const restore = page => {
                    if (typeof page.restoreState === "function")
                        page.restoreState(state)
                }
                if (keeper.isMade(i))
                    keeper.call(i, restore)
                else
                    keeper.waiting[i] = [restore].concat(keeper.waiting[i] || [])
            }
        }
        keeper.schedule()
    }

    // `fn(page)` once the page at `index` is made: at once when it is, else once its Loader has
    // made it, after the calls asked before it. False when this device has no such page.
    function withPage(index, fn) {
        if (index < 0 || index >= (keeper.loaders || []).length || (keeper.files[index] || "") === "")
            return false
        keeper.seen(index)
        if (keeper.isMade(index) && (keeper.waiting[index] || []).length === 0) {
            keeper.call(index, fn)
            return true
        }
        keeper.waiting[index] = (keeper.waiting[index] || []).concat([fn])
        keeper.make(index)
        keeper.deliver(index)
        return true
    }

    // The calls waiting for a page made, in their order. A page whose file failed to load (its
    // Loader in error) never comes: said once in the log, its calls dropped.
    function deliver(index) {
        const loader = (keeper.loaders || [])[index]
        if (loader && loader.status === Loader.Error && (keeper.waiting[index] || []).length > 0) {
            if (keeper.failedSaid[index] !== true)
                console.warn("sioul: " + keeper.files[index] + " could not be made: the calls to it are dropped")
            keeper.failedSaid[index] = true
            delete keeper.waiting[index]
            return
        }
        if (!keeper.isMade(index))
            return
        const calls = keeper.waiting[index] || []
        delete keeper.waiting[index]
        for (const fn of calls)
            keeper.call(index, fn)
    }

    function call(index, fn) {
        try {
            fn(keeper.loaders[index].item)
        } catch (problem) {
            console.warn("sioul: a call to " + keeper.files[index] + " failed: " + problem)
        }
    }

    // An asynchronous Loader made its page (or failed to): its calls, after the making's own turn.
    Timer {
        id: delivery

        interval: 0
        onTriggered: {
            for (const index of Object.keys(keeper.waiting))
                keeper.deliver(Number(index))
        }
    }

    // A page seen or asked now: its delay starts again.
    function seen(index) {
        keeper.lastSeen[index] = Date.now()
    }

    // Kept whatever its delay: shown, shown just before, or holding something.
    function keeps(index) {
        return index === keeper.shown || index === keeper.before || !keeper.releasing
    }

    // What a page holds that it would lose, said in the log when it is kept for it ("" none).
    function holds(index) {
        const page = keeper.loaders[index].item
        if (page === null)
            return ""
        if (typeof page.keepMade === "function" ? page.keepMade() === true : page.keepMade === true)
            return "its own"
        if (keeper.typedIn(index))
            return "typed words"
        if (keeper.anyPopupOpen() && keeper.popupOpen(page))
            return "a popup open"
        if ((keeper.waiting[index] || []).length > 0)
            return "calls waiting"
        return ""
    }

    // The page let go: what it showed taken (`keptState`), what waits written (`leaving`, which
    // may also take parts down by their own way first), then its Loader emptied; its memory
    // collected a moment later. A page whose `leaving()` says false could not write what waits
    // (a save that failed, said by the page): kept, asked again a delay later. Returns whether
    // the page went.
    function release(index) {
        const loader = keeper.loaders[index]
        const page = loader.item
        if (page === null)
            return false
        let state = null
        if (typeof page.keptState === "function") {
            try {
                state = page.keptState()
            } catch (problem) {
                console.warn("sioul: " + keeper.files[index] + " kept nothing: " + problem)
            }
        }
        if (typeof page.leaving === "function") {
            let written = true
            try {
                written = page.leaving() !== false
            } catch (problem) {
                console.warn("sioul: " + keeper.files[index] + " leaving: " + problem)
            }
            if (!written) {
                console.info("sioul-perf: " + keeper.files[index] + " kept: what it holds not written")
                keeper.seen(index)
                return false
            }
        }
        if (state !== undefined && state !== null)
            keeper.keptStates[index] = state
        const made = Object.assign({}, keeper.made)
        delete made[index]
        keeper.made = made
        delete keeper.typed[index]
        delete keeper.lastSeen[index]
        delete keeper.keptSaid[index]
        delete keeper.quiet[index]
        if (keeper.watched !== null && keeper.watched.index === index)
            keeper.unwatch()
        loader.source = ""
        keeper.released += 1
        console.info("sioul-perf: " + keeper.files[index] + " let go")
        collect.restart()
        return true
    }

    // Every page past its delay and holding nothing let go; one holding something waits a delay more.
    function releaseDue() {
        const now = Date.now()
        for (let i = 0; i < (keeper.loaders || []).length; i++) {
            if (!keeper.isMade(i) || keeper.keeps(i) || keeper.quiet[i] === true)
                continue
            const last = keeper.lastSeen[i] !== undefined ? keeper.lastSeen[i] : now
            if (now - last < keeper.delay)
                continue
            const held = keeper.holds(i)
            if (held === "") {
                keeper.release(i)
            } else {
                // Said once for each reason, not at each delay.
                if (keeper.keptSaid[i] !== held) {
                    console.info("sioul-perf: " + keeper.files[i] + " kept: " + held)
                    keeper.keptSaid[i] = held
                }
                keeper.seen(i)
                if (held === "its own")
                    keeper.waitForChange(i)
            }
        }
        keeper.schedule()
    }

    // A page held by its own `keepMade` property: looked at again once it changes, not before.
    // A `keepMade` function has no such signal: the page is asked again a delay later.
    function waitForChange(index) {
        const page = keeper.loaders[index].item
        if (page === null || keeper.quiet[index] === true || typeof page.keepMade === "function" || typeof page.keepMadeChanged !== "function")
            return
        keeper.quiet[index] = true
        const wake = () => {
            page.keepMadeChanged.disconnect(wake)
            delete keeper.quiet[index]
            keeper.schedule()
        }
        page.keepMadeChanged.connect(wake)
    }

    // The next page due, its timer set; none while every page made is kept.
    function schedule() {
        const now = Date.now()
        let next = -1
        for (let i = 0; i < (keeper.loaders || []).length; i++) {
            if (!keeper.isMade(i) || keeper.keeps(i) || keeper.quiet[i] === true)
                continue
            const last = keeper.lastSeen[i] !== undefined ? keeper.lastSeen[i] : now
            const due = Math.max(0, last + keeper.delay - now)
            if (next < 0 || due < next)
                next = due
        }
        if (next < 0) {
            dueTimer.stop()
            return
        }
        // A second at least (a test's shorter delay, at least that): a burst of page changes sets it once.
        dueTimer.interval = Math.max(Math.min(1000, keeper.delay), next)
        dueTimer.restart()
    }

    Timer {
        id: dueTimer

        repeat: false
        onTriggered: keeper.releaseDue()
    }

    // A moment after a page went (its items deleted at the next turn of the event loop): the
    // script memory it held collected, then said (`collected`); a burst of pages let go restarts
    // it, so a round is collected and said once.
    Timer {
        id: collect

        interval: 1000
        onTriggered: {
            gc()
            keeper.collected()
        }
    }

    // Typing, followed: the field that has the keyboard, by the page it is in, or over (a popup).
    Connections {
        target: keeper.Window.window
        ignoreUnknownSignals: true

        function onActiveFocusItemChanged() {
            keeper.watchFocus()
        }
    }

    // A field one types in: text, a cursor, and not read only.
    function editable(item) {
        return item !== null && item !== undefined && typeof item.text === "string" && typeof item.cursorPosition === "number" && item.readOnly !== true
    }

    // The page an item is in, by place; -1 outside every page (the card host, a popup).
    function pageOf(item) {
        for (let at = item; at; at = at.parent) {
            const index = (keeper.loaders || []).indexOf(at)
            if (index >= 0)
                return index
        }
        return -1
    }

    // Whether an item lies in the window's overlay (a popup's, a drawer's).
    function inOverlay(item) {
        const overlay = keeper.Overlay.overlay
        for (let at = item; at; at = at.parent) {
            if (at === overlay)
                return true
        }
        return false
    }

    function unwatch() {
        if (keeper.watched === null)
            return
        try {
            keeper.watched.field.textChanged.disconnect(keeper.watched.heard)
        } catch (gone) {
            // The field went first: nothing left to disconnect.
        }
        keeper.watched = null
    }

    // The keyboard gone to a field: that field watched, the last one no longer. Gone to anything
    // else (a button, a field's own menu, nothing), the last field stays watched: what its menu
    // pastes or a button puts in it is heard. Its page let go, it is no longer (`release`).
    function watchFocus() {
        const window = keeper.Window.window
        const field = window ? window.activeFocusItem : null
        if (!keeper.editable(field))
            return
        if (keeper.watched !== null && keeper.watched.field === field)
            return
        keeper.unwatch()
        let index = keeper.pageOf(field)
        const over = index < 0 && keeper.inOverlay(field)
        if (over)
            index = keeper.shown
        if (index < 0)
            return
        const watch = { field: field, before: field.text, index: index, over: over }
        watch.heard = () => keeper.heard(watch)
        field.textChanged.connect(watch.heard)
        keeper.watched = watch
    }

    // The field's text changed while it had the keyboard: its page holds typed words.
    function heard(watch) {
        const list = keeper.typed[watch.index] || []
        if (!list.some(t => t.field === watch.field))
            keeper.typed[watch.index] = list.concat([{ field: watch.field, before: watch.before, over: watch.over }])
    }

    // Words typed in the page and still there: its field exists and holds other words than
    // before; a popup's field, while it shows; a field whose words are safe without the page
    // (`typedKept`) holds nothing, while it says so.
    function typedIn(index) {
        const left = (keeper.typed[index] || []).filter(t => {
            try {
                const text = t.field.text
                return typeof text === "string" && text !== t.before && (!t.over || t.field.visible === true)
            } catch (gone) {
                return false
            }
        })
        keeper.typed[index] = left
        return left.some(t => !keeper.typedKept(t.field))
    }

    // Whether a field's words are safe without its page: the field, or an item it lies in up to
    // its page, says so (`typedKept`, a property or a function): a setting's text saved when
    // left, the invoice editor's fields written by Money's own store, Notes' words saved or
    // held by its `keepMade` and given back by its `keptState`.
    function typedKept(field) {
        const loaders = keeper.loaders || []
        try {
            for (let at = field; at; at = at.parent) {
                if (loaders.indexOf(at) >= 0)
                    return false
                const kept = at.typedKept
                if (typeof kept === "function" ? at.typedKept() === true : kept === true)
                    return true
            }
        } catch (gone) {
            // The field went: nothing it says.
        }
        return false
    }

    // Any popup open over the window: the overlay shows something. Asked first, since looking
    // through a page's every object takes time, and most often nothing is open.
    function anyPopupOpen() {
        const overlay = keeper.Overlay.overlay
        if (!overlay)
            return true
        for (let i = 0; i < overlay.children.length; i++) {
            if (overlay.children[i].visible)
                return true
        }
        return false
    }

    // One of its popups open: a Popup among the objects the page holds, at any depth, those a
    // Loader made included (Later.qml's forms). Not seen, as they are in no `data` list: a popup
    // made by `createObject(parent)` (ThingCard.qml's pickers, on the Contacts page's card) and a
    // popup declared directly inside a ScrollView, a ListView or a Flickable (Qt sets its parent
    // without listing it: none such on 29 December 2026, checked over every QML file; declare a
    // page's popup beside its list, not in it). A menu drawn as a window of its own (a plain
    // `Menu`, `FieldMenu`) is not in the overlay either: `anyPopupOpen` says no for it.
    function popupOpen(item) {
        const look = object => {
            if (!object)
                return false
            if (object.opened === true && typeof object.close === "function")
                return true
            if (object instanceof Loader && object.item && look(object.item))
                return true
            const held = object.data
            if (!held)
                return false
            for (let i = 0; i < held.length; i++) {
                if (look(held[i]))
                    return true
            }
            return false
        }
        return look(item)
    }
}
