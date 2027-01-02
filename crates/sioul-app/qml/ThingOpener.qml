// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one door of every link (main.qml's `openThing`; docs/client.md, "Every link opens its
// thing"): a tie, a link in a note, a row, a notice, a finding of the palette. `open(item,
// fromCard)`: `item` {kind, uri, key, title, start, found}, any of them alone when it says
// enough; its kind is read from its address when it is not given, or is no kind known here;
// what the lists read (`looked`) is looked up by its address when nothing else names it. Each
// kind opens in its own view, on that very object. What is no longer here is said in the
// status line, never left silent; a web address goes to the browser.
// Every kind a tie can name (`chain::KINDS`) has its line in `routes`: tests/links_open.rs.

pragma ComponentBehavior: Bound

import QtQuick

QtObject {
    id: opener

    // The main window (main.qml): its `open…` functions and its pages.
    required property var window
    // Sioul's backend: `linkTarget`, `text`, `textWith`, `status`, `movedFile`.
    required property var sioul
    // A web address, a number, an address to write to: handed to the system (a test puts its own).
    property var outside: url => Qt.openUrlExternally(url)

    // What an address's first word names here, when it is not its kind's own.
    readonly property var alias: ({ "case": "project", "external-invoice": "invoice", "filed-invoice": "invoice" })
    // The kinds looked up by their address when no key came with it: whether they are still
    // here, their file, and what they became (a task made an appointment keeps its UID).
    readonly property var looked: ["task", "event", "contact", "draft", "project", "site", "budget"]
    // The kinds whose own view says what is not here.
    readonly property var saysItself: ["mail", "text", "call", "client", "person", "paper", "contract", "letter", "invoice", "movement", "supply", "bookmark", "web", "file", "other"]

    // An item named before Sioul has read its lists (a reminder tapped as Sioul starts, a thing
    // just made): {item, fromCard}, asked again until they are, the last one alone.
    property var waiting: null
    property int asks: 0
    readonly property Timer again: Timer {
        interval: 300
        onTriggered: {
            const item = opener.waiting
            opener.waiting = null
            if (item !== null)
                opener.tryOpen(item.item, item.fromCard)
        }
    }

    function decoded(words) {
        try {
            return decodeURIComponent(words)
        } catch (malformed) {
            return words
        }
    }

    // What follows `sioul:<word>/` in an address, decoded; "" for another address.
    function idIn(uri) {
        const found = /^sioul:[a-z-]+\/(.*)$/.exec(uri || "")
        return found ? opener.decoded(found[1]) : ""
    }

    // The kinds an address can name: a tie's (`chain::KINDS`). Sioul's own places and questions
    // (a dose, a meal, a day's review) are opened by their kind alone, never by an address
    // someone wrote in a note.
    readonly property var addressed: ["task", "event", "mail", "draft", "note", "contact", "person", "budget", "project", "paper", "contract", "letter", "invoice", "movement", "client", "site", "call", "bookmark", "supply", "text"]

    // The kind an address names: "other" for one Sioul does not know, "" without an address.
    function kindOf(uri) {
        if (uri.startsWith("mid:"))
            return "mail"
        if (/^https?:/i.test(uri))
            return "web"
        if (/^file:/i.test(uri))
            return "file"
        const word = (/^sioul:([a-z-]+)\//.exec(uri) || ["", ""])[1]
        const kind = opener.alias[word] || word
        return opener.addressed.indexOf(kind) >= 0 ? kind : uri === "" ? "" : "other"
    }

    // The item whole: its kind, its address and its key, each "" when nothing gives it.
    function whole(item) {
        // What follows "#" in a notice's address says what the notice is of, never which thing
        // (`notice::address::keyed`); a note's is its heading.
        const uri = /^sioul:(?!note\/)/.test(item.uri || "") ? item.uri.split("#")[0] : item.uri || ""
        const given = item.kind || ""
        const known = opener.routes[given] !== undefined || /^(mail-settings|settings):/.test(given)
        const it = Object.assign({}, item, { uri: uri, key: item.key || "", kind: known ? given : opener.kindOf(uri) })
        // A budget's line is its payment's card, else its budget.
        const line = it.kind === "budget" && (/\/\d+$/.test(uri) || opener.idIn(uri) === "")
        if (it.key === "" && uri !== "" && !line && opener.looked.indexOf(it.kind) >= 0) {
            const found = JSON.parse(opener.sioul.linkTarget("", uri) || "null")
            // Its lists not read yet.
            if (found === null)
                return Object.assign(it, { unread: true })
            // A thing not found has its id for a title.
            const title = found.found === false && found.title === opener.idIn(uri) ? "" : found.title || ""
            return Object.assign(it, { kind: found.kind || it.kind, uri: found.uri || uri, key: found.key || "", found: found.found, title: it.title || title })
        }
        return it
    }

    // Said, never silent: the thing is no longer here.
    function gone(item) {
        const title = (item.title || "").trim()
        opener.sioul.status = title !== "" ? opener.sioul.textWith("link-gone-named", "title", title) : opener.sioul.text("link-gone")
    }

    // What waits for the lists is asked no more (another page chosen meanwhile).
    function drop() {
        opener.again.stop()
        opener.waiting = null
        opener.asks = 0
    }

    function open(item, fromCard) {
        opener.drop()
        // A person named by words alone (`links::NAME_SCHEME`): nothing to open.
        if (item && /^name:/.test(item.uri || ""))
            return
        opener.tryOpen(item || ({}), fromCard)
    }

    function tryOpen(item, fromCard) {
        const it = opener.whole(item)
        // A task's card reads it by its UID, and says itself what is not here.
        if (it.kind === "task")
            it.found = true
        else if (it.unread === true && opener.asks >= 50)
            it.found = false
        else if (it.unread === true) {
            opener.asks += 1
            opener.waiting = { item: item, fromCard: fromCard }
            opener.again.restart()
            return
        }
        const unnamed = it.key === "" && ["event", "contact", "draft"].indexOf(it.kind) >= 0
        if (it.kind === "" || unnamed || it.found === false && opener.saysItself.indexOf(it.kind) < 0) {
            opener.gone(it)
            return
        }
        // A phone's card covers the page: whatever is opened from there comes from it.
        if (opener.window.compact === true && opener.window.cardHost.open === true)
            fromCard = true
        // The place left kept for Back (LinkTrail.qml).
        if (["web", "file", "other", "dose", "need", "stopped", "review"].indexOf(it.kind) < 0)
            opener.window.linkLeaves(it.title || "")
        // A place (a message, a note, a contact, a project, a page): on a phone the card over
        // the page closes first, so that the place shows, even the page already shown. A task
        // and an appointment open their card, as a call and a supply; a dose and a meal answer a
        // notification; a text closes it itself, once Back knows the card it came from; the
        // browser opens over the window. What may have a dated card is asked first: that card
        // goes over the one it came from, else its page's own door closes it.
        if (["task", "event", "call", "supply", "dose", "need", "stopped", "text", "web", "file", "other", "paper", "contract", "letter", "invoice", "budget"].indexOf(it.kind) < 0)
            opener.window.cardHost.leave()
        // A rule kept in Mail ⚙ (a row of the Rules page): "mail-settings:mail.filter".
        if (it.kind.startsWith("mail-settings:"))
            opener.window.openMailSetting(it.kind.slice("mail-settings:".length))
        // A setting, from another tab's link: "settings:attention.pause".
        else if (it.kind.startsWith("settings:"))
            opener.window.showParameters(it.kind.slice("settings:".length))
        else if (opener.routes[it.kind] !== undefined)
            opener.routes[it.kind](it, fromCard)
        else
            opener.gone(it)
    }

    // Whether a file's address is on this computer: no host, or this one's, or a drive's letter.
    function onThisComputer(url) {
        // As Qt reads it: its slashes may be written "%2F".
        const rest = url.slice("file:".length).replace(/%2f|%5c|\\/gi, "/")
        if (!rest.startsWith("//"))
            return true
        const [host, ...path] = rest.slice(2).split("/")
        return !(path.length > 1 && path[0] === "") && /^(localhost|[a-z]:)?$/i.test(host)
    }

    // The web address of words as an address book holds them: as they are, or with the "https://"
    // they lack; "" when they are no address.
    function webAddress(words) {
        const url = String(words || "").trim()
        if (/^https?:\/\/[^\s\/]/i.test(url))
            return url
        return /^[^\s:\/?#@.]+(\.[^\s:\/?#@.]+)*\.[^\s:\/?#@.\d]{2,}(:\d+)?([\/?#]\S*)?$/.test(url) ? "https://" + url : ""
    }

    // An address outside Sioul: the web, a file, a number, and nothing that starts a program.
    function openOutside(address) {
        const url = (address || "").trim()
        if (/^file:/i.test(url)) {
            // A share of another computer is reached with your credentials: never from a link
            // (`links::openable`).
            if (!opener.onThisComputer(url)) {
                opener.sioul.status = opener.sioul.textWith("link-not-openable", "address", url)
                return
            }
            // A paper's or a scan's old place in the notes folder (never rewritten in a task's or an
            // event's link) opens the moved file (`storage::moved_to`).
            const moved = opener.sioul.movedFile(url)
            if (opener.window.openFile(moved !== "" ? moved : url) === false)
                opener.sioul.status = opener.sioul.textWith("link-not-opened", "address", moved !== "" ? moved : url)
        } else if (/^mailto:/i.test(url)) {
            // Written to here, without what the link would fill in.
            opener.window.writeTo(opener.decoded(url.slice("mailto:".length).split("?")[0]))
        } else if (/^(https?:\/\/|tel:|sms:|geo:)/i.test(url)) {
            if (opener.outside(url) === false)
                opener.sioul.status = opener.sioul.textWith("link-not-opened", "address", url)
        } else if (/^www\./i.test(url) && opener.webAddress(url) !== "") {
            opener.openOutside(opener.webAddress(url))
        } else
            opener.sioul.status = url !== "" ? opener.sioul.textWith("link-not-openable", "address", url) : opener.sioul.text("link-gone")
    }

    // How each kind opens, given the item whole.
    readonly property var routes: ({
        // Cards, where you are (from a card, `fromCard`, the card it came from kept).
        "task": (it, fromCard) => opener.window.openCard({ kind: "task", owner: opener.idIn(it.uri) || it.key, title: it.title || "" }, fromCard),
        "event": (it, fromCard) => {
            // Its time as the row gave it, or as a reminder named it with its file.
            const at = opener.window.cardHost.eventTime(it.key)
            opener.window.openCard({ kind: "event", srcKey: at.key, srcStart: it.start || at.start, title: it.title || "" }, fromCard)
        },
        "call": (it, fromCard) => opener.window.openCard({ kind: "call", srcKey: it.uri || it.key, title: it.title || "" }, fromCard),
        "supply": (it, fromCard) => opener.window.openCard({ kind: "supply", itemId: opener.idIn(it.uri) || it.key, title: it.title || "" }, fromCard),
        // A text of a phone: its conversation, at it; its card where this device reads no conversation.
        "text": (it, fromCard) => opener.window.openText(it.uri || it.key, it.title || "", fromCard),
        // A message: its address (a tie's, a link's, a notification's) and the file this device last saw as a hint.
        "mail": it => opener.window.openMailThing(it),
        "draft": it => opener.window.openDraft(it.key),
        "note": it => {
            // Its path and its heading, each decoded apart: a "#" in a name is written "%23".
            const [path, anchor] = it.uri.slice("sioul:note/".length).split("#")
            opener.window.openNote(opener.decoded(path), opener.decoded(anchor || ""))
        },
        "contact": it => opener.window.openContact(it.key),
        // A person of the household: their page, in Contacts (docs/persons.md).
        "person": it => opener.window.openPerson(it.key || opener.idIn(it.uri)),
        // A money movement: the Budgets page's Movements tab, opened on it.
        "movement": it => opener.window.openMovement(it.uri || it.key),
        // A paper, a contract, a letter, an invoice, a payment's line: its dated card where you
        // are, when it reads (the unified agenda, part 4); else where it lives.
        "paper": (it, fromCard) => {
            if (!opener.window.openDated(it, fromCard))
                opener.window.openCard({ kind: "paper", itemId: it.key || opener.idIn(it.uri), title: it.title || "" }, fromCard)
        },
        "contract": (it, fromCard) => {
            if (!opener.window.openDated(it, fromCard))
                opener.window.openPage("contract", it.key || opener.idIn(it.uri))
        },
        "letter": (it, fromCard) => {
            if (opener.window.openDated(it, fromCard))
                return
            opener.window.openLetter(it.key || opener.idIn(it.uri))
            // Not among the letters: taken out, or a scan not read yet, which shows once it is.
            if (it.datedGone === true)
                opener.sioul.status = opener.sioul.text("link-letter-not-here")
        },
        // An invoice brought by an extension, or a PDF filed as one: by its whole address.
        "invoice": (it, fromCard) => {
            if (/^sioul:(external|filed)-invoice\//.test(it.uri))
                opener.window.openInvoice(it.uri)
            // Paid, a credit note: no card here, its pane in Money ▸ Invoices.
            else if (!opener.window.openDated(it, fromCard))
                opener.window.openInvoice(it.key || opener.idIn(it.uri))
        },
        // A budget's line: its payment's card, else its budget; a budget whole: its details; none
        // named (a notice of the money): the overview.
        "budget": (it, fromCard) => {
            if (opener.window.openDated(it, fromCard))
                return
            const id = opener.idIn(it.uri !== "" ? it.uri : it.key)
            opener.window.openPage("budget", id !== "" ? id.replace(/\/\d+$/, "") : it.key)
        },
        "project": it => opener.window.openProject(it.key || opener.idIn(it.uri)),
        // A client, or a record or a note of their file (main.qml, `openClientPart`).
        "client": it => opener.window.openClientPart(it.uri !== "" ? it.uri : it.key),
        "site": it => opener.window.openSite(it.key || opener.idIn(it.uri)),
        // A bookmark: its page in Sioul's view; a file's, its card.
        "bookmark": it => opener.window.openBookmark(opener.idIn(it.uri !== "" ? it.uri : it.key) || it.key, false),
        // Outside Sioul: what Rust says may be opened (`links::describe`'s key), else the address as it is.
        "web": it => opener.openOutside(it.key || it.uri),
        "file": it => opener.openOutside(it.key || it.uri),
        "other": it => opener.openOutside(it.key || it.uri),

        // Places and questions of Sioul's own, no tie names.
        "health": () => opener.window.page = 10,
        // The usual meals, naps and the night, in Settings ▸ Hours at their heading (the
        // Porch's "Set my night", a meal's card, What reaches you ▸ Exceptions, Health's ⚙).
        "needs": () => opener.window.showParameters("needs"),
        // Who may reach you on one channel: Settings ▸ What reaches you ▸ By person, at that channel.
        "reach-mail": () => opener.window.showParameters("attention.mail"),
        "reach-calls": () => opener.window.showParameters("attention.calls"),
        "reach-messages": () => opener.window.showParameters("attention.messages"),
        // Where Sioul keeps its lists (Settings ▸ Sharing): the window of the move.
        "storage-move": () => opener.window.showStorageMove(),
        "agenda": () => opener.window.page = 4,
        "sites": () => opener.window.page = 3,
        // What reaches you's line of what is set elsewhere: a person's own times are on their sheet, in Contacts.
        "contacts": () => opener.window.page = 5,
        "porch": () => opener.window.page = 0,
        // New mail's notification of several messages: the mailbox at its top (decision 3).
        "mailbox": () => {
            opener.window.page = 2
            opener.window.mailPage.openBoxTop()
        },
        // A message of the phone's home screen card (homecard.rs): on the
        // Porch, in its Reader, while the Porch shows it; else the one opener.
        // Its address (a card of this version), else its file (an older card's).
        "card-mail": it => {
            opener.window.page = 0
            if (opener.window.porchPage)
                opener.window.porchPage.openCardMessage(it.uri, it.key)
        },
        // The phone's home screen card (homecard.rs): Now; its step's details
        // when Now shows another step (the card was older than the plan).
        "now": it => {
            opener.window.page = 1
            const tasks = opener.window.tasksPage
            tasks.mode = "now"
            const step = it.uri.startsWith("sioul:task/") ? opener.idIn(it.uri) : ""
            const shown = tasks.shown
            if (step !== "" && !(shown && shown.now.now && shown.now.now.uid === step))
                tasks.open(step)
        },
        "dose": it => opener.window.askDose(it.key),
        "need": it => opener.window.askNeed(it.key),
        "stopped": () => opener.window.askNeed(""),
        "review": it => opener.window.reviewDay(it.key || "work")
    })
}
