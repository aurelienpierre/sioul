// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The way back after links (docs/client.md, "Back after links"): each link that leads to
// another place leaves a step here first (`leaving`, called by every door of main.qml that
// opens one), and Back takes them one by one, the last first: the page, what it showed
// (its `keptState`, as PageKeeper.qml takes it) and the card open there, with the cards
// behind it. A page chosen by hand (the places, a key) ends the trail (`pageLeft`). Cards
// opened from a card are the card host's own steps (CardHost.qml, `previous`).

import QtQuick

QtObject {
    id: trail

    // The main window (main.qml): `page`, `shownPage`, `cardHost`, `compact`, `budgetsPage`.
    required property var window
    // The steps, the oldest first: {page, state, card, previous, older, title}.
    property var steps: []
    readonly property bool any: trail.steps.length > 0
    // What the place Back leads to was called, "" when only its page says it.
    readonly property string title: trail.any ? trail.steps[trail.steps.length - 1].title : ""
    readonly property int page: trail.any ? trail.steps[trail.steps.length - 1].page : -1
    // As many steps as anyone goes back.
    readonly property int most: 30
    // A link is opening a place, or Back is: the page changes by it, not by hand.
    property bool moving: false
    // The title of what the last link opened, while its page shows.
    property string arrived: ""
    // The page already showed one thing as the link arrived (a phone's `canGoBack`).
    property bool arrivedOpen: false
    readonly property int money: 9

    // What the page shows, to be given back: none for a page that says nothing.
    function stateOf(page, item) {
        if (!item)
            return null
        // Money opens on its Overview each time it is shown.
        if (page === trail.money) {
            const tab = item.invoices || null
            const open = tab === null || item.tab !== 4 ? null : tab.invoice !== null ? tab.invoice.number : tab.external !== null ? tab.external.address || null : null
            return { open: item.openId, tab: item.tab, invoice: open, draft: tab !== null && item.tab === 4 ? tab.draftId : "" }
        }
        return typeof item.keptState === "function" ? item.keptState() : null
    }

    function here() {
        const host = trail.window.cardHost
        // The card open, or the one this opening just closed on a phone (`CardHost.leave`).
        const shown = host.open ? host.ref : host.leftRef
        // A new thing's form is not given back: leaving it made the thing, or nothing.
        const card = shown && shown.making !== true ? shown : null
        return {
            page: trail.window.page, state: trail.stateOf(trail.window.page, trail.window.shownPage),
            card: card, previous: host.open ? host.previous : null, older: host.open ? host.older : [],
            title: card ? card.title || "" : trail.arrived
        }
    }

    function samePlace(a, b) {
        return a.page === b.page && JSON.stringify(a.state) === JSON.stringify(b.state)
    }

    // A link leaves this place for another: `title`, what it leads to. Called before anything
    // changes; once for each link, whatever doors it goes through.
    function leaving(title) {
        if (trail.moving) {
            if (title)
                trail.arrived = title
            return
        }
        trail.moving = true
        trail.steps = trail.steps.concat([trail.here()]).slice(-trail.most)
        trail.arrived = title || ""
        Qt.callLater(trail.settled)
    }

    // The link opened: no step when it led nowhere else (a card beside the page, a thing gone).
    function settled() {
        trail.moving = false
        const item = trail.window.shownPage
        trail.arrivedOpen = item !== null && item.canGoBack === true
        if (!trail.any)
            return
        const last = trail.steps[trail.steps.length - 1]
        if (trail.samePlace(last, trail.here())) {
            trail.steps = trail.steps.slice(0, -1)
            return
        }
        // The cards behind the one still open beside the page are in the step.
        const host = trail.window.cardHost
        if (host.open && host.ref === last.card) {
            host.previous = null
            host.older = []
        }
    }

    // The page changed: by hand, the trail ends.
    function pageLeft() {
        if (!trail.moving)
            trail.clear()
    }
    function clear() {
        trail.steps = []
        trail.arrived = ""
    }

    // Back to the last place a link left; false when there is none.
    function back() {
        while (trail.any) {
            const step = trail.steps[trail.steps.length - 1]
            trail.steps = trail.steps.slice(0, -1)
            const host = trail.window.cardHost
            const sameCard = JSON.stringify(step.card) === JSON.stringify(host.ref)
            if (trail.samePlace(step, trail.here()) && sameCard)
                continue
            trail.moving = true
            trail.restore(step)
            if (!sameCard && host.open)
                host.close()
            if (step.card) {
                if (!host.open)
                    host.show(step.card)
                host.previous = step.previous
                host.older = step.older
            }
            trail.arrived = step.title
            Qt.callLater(trail.settledBack)
            return true
        }
        return false
    }
    function settledBack() {
        trail.moving = false
        const item = trail.window.shownPage
        trail.arrivedOpen = item !== null && item.canGoBack === true
    }

    function restore(step) {
        trail.window.page = step.page
        const item = trail.window.shownPage
        const state = step.state
        if (!item || !state || JSON.stringify(trail.stateOf(step.page, item)) === JSON.stringify(state))
            return
        if (step.page === trail.money) {
            if (state.invoice)
                item.openInvoice(state.invoice)
            else if (state.draft)
                item.openInvoiceDraft(state.draft)
            else
                item.tab = state.tab
            item.openId = state.open
            return
        }
        // It showed its list: what was opened in it since closes first.
        if (!(state.open || state.person || state.path || state.link || state.duplicates) && item.canGoBack === true)
            item.back()
        if (typeof item.restoreState === "function")
            item.restoreState(state)
    }
}
