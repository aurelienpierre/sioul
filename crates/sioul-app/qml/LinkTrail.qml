// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The way back after links (docs/client.md, "Back after links"): each link that leads to
// another place leaves a step here first (`leaving`, called by every door of main.qml that
// opens one), and Back takes them one by one, the last first: the page, what it showed
// (its `keptState`, as PageKeeper.qml takes it) and the card open there, with the cards
// behind it. A page chosen by hand (the places, a key) ends the trail (`pageLeft`); a thing
// opened by hand in the page a link led to keeps it: its list comes first (`cameByLink`).
// Cards opened from a card are the card host's own steps (CardHost.qml, `previous`).

import QtQuick

QtObject {
    id: trail

    // The main window (main.qml): `page`, `shownPage`, `cardHost`, `compact`, `budgetsPage`.
    required property var window
    // The steps, the oldest first: {page, state, card, previous, older, title, arrived, byLink}.
    property var steps: []
    readonly property bool any: trail.steps.length > 0
    // What the place Back leads to was called, "" when only its page says it.
    readonly property string title: trail.any ? trail.steps[trail.steps.length - 1].title : ""
    readonly property int page: trail.any ? trail.steps[trail.steps.length - 1].page : -1
    // As many steps as anyone goes back.
    readonly property int most: 30
    // A link is opening a place, or Back is: the page changes by it, not by hand.
    property bool moving: false
    // The link being opened left a step of its own (`leaving`).
    property bool added: false
    // The title of what the last link opened, while its page shows.
    property string arrived: ""
    // The one thing the page shows was opened by the link that led here (or given back by Back
    // as one was), not by hand since: leaving it goes back along the trail, not to its list.
    property bool arrivedOpen: false
    readonly property bool cameByLink: trail.any && trail.arrivedOpen
    readonly property bool deeper: {
        const item = trail.window.shownPage
        return !!item && item.canGoBack === true
    }
    // Closed (filed away, back to its list): what opens next there opens by hand.
    onDeeperChanged: {
        if (!trail.deeper && !trail.moving)
            trail.arrivedOpen = false
    }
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
            title: card ? card.title || "" : trail.arrived, arrived: trail.arrived, byLink: trail.arrivedOpen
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
        trail.added = true
        const now = trail.here()
        const last = trail.any ? trail.steps[trail.steps.length - 1] : null
        // A link of a card whose place is known a while later (a setting): one step for it, the card's.
        if (!(last !== null && last.card && now.card === null && trail.samePlace(last, now)))
            trail.steps = trail.steps.concat([now]).slice(-trail.most)
        else
            trail.added = false
        trail.arrived = title || ""
        Qt.callLater(trail.opening)
    }
    // The doors that open their thing a turn later (a letter, a chain) have by then.
    function opening() {
        Qt.callLater(trail.settled)
    }

    // The link opened: no step when it led nowhere else (a card beside the page, a thing gone).
    function settled() {
        trail.moving = false
        if (!trail.any)
            return
        const last = trail.steps[trail.steps.length - 1]
        const host = trail.window.cardHost
        // A phone's card closed to show the page under it: that card is what Back gives.
        if (trail.samePlace(last, trail.here()) && !(last.card && !host.open)) {
            // Never the step of the link before.
            if (trail.added)
                trail.steps = trail.steps.slice(0, -1)
            trail.arrived = last.arrived
            trail.arrivedOpen = last.byLink && trail.deeper
            return
        }
        trail.arrivedOpen = trail.deeper
        // The cards behind the one still open beside the page are in the step.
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
        trail.arrivedOpen = false
    }
    // A row chosen by hand in a list beside what a link opened: its Back is its page's own.
    function byHand() {
        trail.arrivedOpen = false
    }

    // Back on a phone (its button and Android's): the card first, then what was opened by hand
    // in the page since a link led there, then the place that link left, then the page's own.
    function stepBack() {
        const host = trail.window.cardHost
        if (host.open)
            host.back()
        else if (!(trail.any && (trail.arrivedOpen || !trail.deeper) && trail.back()) && trail.deeper)
            trail.window.shownPage.back()
    }

    // Back to the last place a link left; false when there is none.
    function back() {
        // What another link still waits for no longer opens over what Back gives.
        if (trail.any && typeof trail.window.dropWaiting === "function")
            trail.window.dropWaiting()
        while (trail.any) {
            const step = trail.steps[trail.steps.length - 1]
            trail.steps = trail.steps.slice(0, -1)
            const host = trail.window.cardHost
            const sameCard = JSON.stringify(step.card) === JSON.stringify(host.ref)
            if (trail.samePlace(step, trail.here()) && sameCard)
                continue
            trail.moving = true
            // What is open now closes by its page's own way (`restore`), never by this one again.
            trail.arrivedOpen = false
            if (trail.window.mailFrom)
                trail.window.mailFrom = null
            if (trail.window.textsFrom)
                trail.window.textsFrom = null
            trail.restore(step)
            if (!sameCard && host.open)
                host.close()
            if (step.card) {
                if (!host.open)
                    host.show(step.card)
                host.previous = step.previous
                host.older = step.older
            }
            trail.arrived = step.arrived
            trail.arrivedOpen = step.byLink && trail.deeper
            Qt.callLater(trail.settledBack)
            return true
        }
        return false
    }
    function settledBack() {
        trail.moving = false
        trail.arrivedOpen = trail.arrivedOpen && trail.deeper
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
            else {
                item.tab = state.tab
                // The invoices' list: the invoice or the draft opened since closes.
                const held = item.invoices || null
                if (state.tab === 4 && held !== null && (held.invoice !== null || held.external !== null || held.draftId !== ""))
                    held.back()
            }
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
