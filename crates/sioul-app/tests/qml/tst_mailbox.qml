// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The mailbox on a computer (the unified mailbox's part 4, MailPage.qml), on
// a stand-in for Sioul and its window: "All addresses" chosen when Mail
// opens; its rows one line each under their days, their addresses' marks;
// the chips, one at a time, asked of Rust and kept on this device; the
// filter (part 1 of 4 November 2026): the areas ticked, each address switched
// on or off, no resting line; Spam and Not spam on the rows to settle, in
// their menus and the reader; "Earlier messages"; a tap opening through the window's one opener,
// Back leaving the list where it was; a selection across two addresses
// acted on and dragged onto a folder; neither list handed the other's rows
// on the way to a folder and back; a row held by two addresses acted on as
// one message, each copy at once; the rows by pages of sixty; on a phone
// (part 5), two lines a row within their objects, a long press, Select,
// Back, the other folders asked for, the filter in the folders' sheet within
// 412 points; a row's menu offering each act once, every act it offered
// before 13 December 2026 still there; by conversation, a conversation drawn
// as a tree, who and the subject each at one place on every row. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1100
    height: 800

    Theme {
        id: testTheme
    }

    Component {
        id: faceComponent

        Face {
            theme: testTheme
        }
    }

    // Made up: no real address, no real message.
    readonly property string accountsJson: JSON.stringify([
        { id: "work", title: "noa@work.example.org", tint: 0, unread: false, resting: false, folders: [{ name: "INBOX", title: "Inbox", role: "inbox", icon: "mail-folder-inbox", unread: false, kept: true }, { name: "Archive", title: "Archive", role: "archive", icon: "folder", unread: false, kept: true }], more: [] },
        { id: "home", title: "noa@home.example.org", tint: 1, unread: false, resting: true, folders: [{ name: "INBOX", title: "Inbox", role: "inbox", icon: "mail-folder-inbox", unread: false, kept: true }], more: [] }
    ])
    readonly property var marks: ({ work: { account: "work", letter: "N", tint: 0, title: "noa@work.example.org" }, home: { account: "home", letter: "H", tint: 1, title: "noa@home.example.org" } })
    readonly property var places: ["work", "home"]
    readonly property string prefix: "/stand-in/mail/"

    // A row as `mailbox::page` holds it (its addresses in `accounts`, for the
    // stand-in's filters), and as it crosses (`outOf`: `mail::RowOut`).
    function keyOf(n, account) {
        return root.prefix + account + "/cur/17770000" + n + ".U7-" + n + ".sioul:2,S"
    }
    function rowOf(n, day, account, subject, extra) {
        const accounts = Array.isArray(account) ? account : [account]
        return Object.assign({ n: n, accounts: accounts, uri: "mid:m" + n + "@example.org", folder: "INBOX", role: "inbox", who: "Ana", address: "ana@example.org", subject: subject, day: day, time: "09:4" + (n % 10), read: true, trust_level: "verified", trust: "Signed by example.org", kinds: ["received"] }, extra || {})
    }
    function keysOf(row) {
        return row.accounts.map(a => root.keyOf(row.n, a))
    }
    function outOf(row) {
        const out = { key: root.keyOf(row.n, row.accounts[0]).slice(root.prefix.length), uri: row.uri, account: row.accounts[0], folder: row.folder, role: row.role, who: row.who, address: row.address, subject: row.subject, day: row.day, time: row.time, trust_level: row.trust_level, trust: row.trust, marks: row.accounts.map(a => String(root.places.indexOf(a))).join(",") }
        if (row.accounts.length > 1)
            out.keys = root.keysOf(row).map(k => k.slice(root.prefix.length)).join("\n")
        if (row.undelivered)
            out.undelivered = row.undelivered
        for (const flag of ["unread", "read", "flagged", "answered", "attachments", "hostile"])
            if (row[flag] === true)
                out[flag] = true
        if (row.spam)
            out.spam = row.spam
        for (const word of ["standing", "flag", "origin", "unconfirmed", "asks"])
            if (row[word])
                out[word] = row[word]
        if (row.waits)
            out.waits = true
        return out
    }
    // A crowded fortnight, for the pages and the objects: `n` more rows of one address.
    function bulkRows(n) {
        const rows = []
        for (let i = 0; i < n; i++)
            rows.push(root.rowOf(100 + i, i < 20 ? "Today" : i < 60 ? "Yesterday" : "Friday 30 October", "work", "Note " + i, { who: "Sender " + i, unread: i % 3 === 0, read: i % 3 !== 0 }))
        return rows
    }

    // What the stand-in Rust answers: every row, then those the ask keeps.
    // Rows a test adds for itself (the mail rows' signs, the fade), taken away after it.
    property var extra: []
    readonly property var allRows: [
        rowOf(1, "Today", ["work", "home"], "On both lists", { unread: true, read: false }),
        rowOf(2, "Today", "work", "Quote for the cooperative", { unread: true, read: false }),
        // Sent to Iris, who wrote back on the same conversation copy: received and sent, so in All.
        rowOf(3, "Yesterday", "work", "Sent to Iris", { kinds: ["received", "sent"], who: "You, to Iris" }),
        rowOf(4, "Yesterday", "home", "Dinner on Friday"),
        rowOf(5, "Monday 26 October", "work", "You have won", { kinds: ["spam"], spam: "your provider: spam", standing: "spam" }),
        // Sent alone: under Sent, never in All (8 November 2026); a delivery report says it never arrived.
        rowOf(6, "Monday 26 October", "work", "Sent to Paul", { kinds: ["sent"], who: "To Paul", undelivered: "mid:dsn-6@mx.example.net" })
    ]
    // What each stand-in address is for, as its card says.
    readonly property var areasOf: ({ work: ["work"], home: ["admin", "leisure"] })

    // The filter as the stand-in Rust keeps it: the hours tick work; your
    // ticks ("" ticks none) while they hold; the addresses switched off.
    function shownFilter() {
        const ticked = mock.ticked === null ? "work" : mock.ticked
        const areas = ticked === "" ? [] : ticked.split("+")
        const words = { work: "Work", admin: "Admin", leisure: "Leisure" }
        return { work: areas.indexOf("work") >= 0, admin: areas.indexOf("admin") >= 0, household: areas.indexOf("household") >= 0, leisure: areas.indexOf("leisure") >= 0, label: areas.length ? areas.map(a => words[a]).join(" · ") : "Nothing ticked", own: mock.ticked !== null }
    }
    function addressShown(account) {
        const filter = root.shownFilter()
        return mock.off.indexOf(account) < 0 && root.areasOf[account].some(a => filter[a])
    }

    // What the stand-in Rust answers to an ask: the rows it keeps, cut into
    // the pages it publishes (sixty rows each, as many as asked for).
    function pagesFor(ask) {
        const every = root.allRows.concat(root.extra).concat(root.bulkRows(mock.bulk))
        const rows = every.filter(r => !root.keysOf(r).every(k => mock.gone.indexOf(k) >= 0)
            && (ask.chip === "spam" ? !!r.spam : !r.spam)
            && (ask.chip !== "sent" || r.kinds.indexOf("sent") >= 0)
            && (ask.chip === "sent" || ask.chip === "spam" || r.kinds.indexOf("received") >= 0)
            && (ask.chip !== "unread" || !r.read)
            && r.accounts.some(a => root.addressShown(a))
            && (ask.query === "" || r.subject.toLowerCase().indexOf(ask.query.toLowerCase()) >= 0))
        const shown = rows.slice(0, ask.rows || 60)
        const marks = [root.marks.work, root.marks.home].map(m => Object.assign({ on: mock.off.indexOf(m.account) < 0 }, m))
        // What is not shown, as `mail::hidden_parts` says it: an address switched off.
        const hidden = mock.off.map(id => ({ text: "off:" + id, act: "on:" + id, button: "mailbox-hidden-switch-on" }))
        const head = { resting: [], hidden: hidden, addresses: marks, filter: root.shownFilter(), sentence: rows.length === 0 ? "mail-empty" : "", chip: ask.chip, account: "", prefix: root.prefix, topics_dropped: (ask.topics || []).filter(t => t === mock.topicGone) }
        const pages = []
        for (let start = 0; start === 0 || start < shown.length; start += 60) {
            const part = shown.slice(start, start + 60)
            pages.push(Object.assign({ start: start, rows: part.map(root.outOf), more: start + 60 < shown.length || rows.length > shown.length }, head))
        }
        return pages
    }

    QtObject {
        id: mock

        property string status: ""
        // A topic removed meanwhile (here, on another device, by an agent): Rust drops it from the asks.
        property string topicGone: ""
        // What was put on the clipboard.
        property var copied: []
        property string mailAccounts: ""
        property string mailFolder: ""
        property string drafts: "[]"
        property string mailSearch: ""
        property bool realtime: false
        property string reading: JSON.stringify({ subject: "Quote for the cooperative", from_name: "Ana", from_address: "ana@example.org", to: [], cc: [], others: false, text: "Hello", html: null, attachments: [], uri: "mid:m2@example.org", flagged: false })
        property var mailboxAsked: []
        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
        // Add…'s entries for a message (`work::add_offers`), as sioul_core::adding gives
        // them for a sender not in your contacts with an attachment; the words made up.
        readonly property var mailOffers: ["task", "event", "letter", "note", "contact", "person", "client", "project", "paper", "contract", "movement", "budget", "invoice", "supply", "bookmark", "site"]
        function addOffers(source) {
            return JSON.parse(source).kind === "mail" ? JSON.stringify(mock.mailOffers.map(k => ({ kind: k, uses: "title", words: "add-" + k }))) : "[]"
        }
        // Whether a rule can start from a message (`wiring::offered`): asked as a row's menu opens.
        // Whether a project says who helps with it (`handover::known`).
        function helperKnown() { return true }
        function ruleOffered(key) {
            return true
        }
        // Rows added to the stand-in's, for the pages and the objects.
        property int bulk: 0
        property int broughtFolders: 0
        property string kept: "{}"
        property var acted: []
        // Keys deleted: their rows leave the next page, as Rust leaves what waits for its Undo.
        property var gone: []
        property var moved: []
        property var openedFolders: []
        property var folderRowsAsked: []
        // The filter as kept: your ticks (null: as the hours say), the addresses switched off.
        property var ticked: null
        property var off: []
        // Each list's "By conversation", as switched here.
        property var threadsSwitched: []

        signal messageRead(string key, string reading, string invitation)
        signal mailboxPage(string text)
        signal messageFound(int ticket, string answer)
        signal mailMoved(string moves)
        signal answered(string key, string answer)

        // What `ask` was asked, as Rust's: the answer later, by `answered`.
        property var asks: []

        function ask(kind, json) {
            mock.asks = mock.asks.concat([kind + " " + json])
            // Mail's topics, answered at once here (`topics-view`).
            return kind === "topics-view" ? mock.topicsText : ""
        }
        property var fr: null
        // Mail's categories (`topics::view`): none unless a test gives some.
        property string topicsText: "[]"
        function topics() { return mock.topicsText }
        function text(key) {
            return mock.fr && mock.fr[key] ? mock.fr[key] : key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textCounted(key, n) {
            return key + ":" + n
        }
        function textArgs(key, args) {
            return key + ":" + args
        }
        // What this device keeps of a view's head (`viewdisplay`).
        property var display: ({})
        function viewDisplay(view) {
            return JSON.stringify(mock.display[view] || {})
        }
        function setViewDisplay(view, json) {
            const next = Object.assign({}, mock.display)
            next[view] = JSON.parse(json)
            mock.display = next
        }
        // As Rust: the pages made for the ask, at once; "" asks nothing.
        // Pages held back, as Rust's job still running: published by `publish` by hand.
        property bool later: false
        function openMailbox(ask) {
            mock.mailboxAsked = mock.mailboxAsked.concat([ask])
            if (ask !== "" && !mock.later)
                mock.publish(JSON.parse(ask))
        }
        function publish(ask) {
            for (const one of root.pagesFor(ask))
                mock.mailboxPage(JSON.stringify(one))
        }
        function bringFolders() {
            mock.broughtFolders += 1
        }
        // The filter: kept, nothing asked; the page asks the mailbox again itself.
        function tickMailAreas(areas) {
            mock.ticked = areas
        }
        function mailAreasAsHours() {
            mock.ticked = null
        }
        function switchMailThreads(list, on) {
            mock.threadsSwitched = mock.threadsSwitched.concat([list + ":" + on])
        }
        // The search by conditions: what was asked, its fields' words (none here).
        property var searched: []
        function searchMail(json, now) {
            mock.searched = mock.searched.concat([JSON.parse(json)])
        }
        function mailSearchFields() {
            return JSON.stringify({ fields: [] })
        }
        function switchMailAddress(id, on) {
            mock.off = on ? mock.off.filter(a => a !== id) : mock.off.concat([id])
        }
        function mailboxView() {
            return mock.kept
        }
        function openFolder(account, folder, all, query) {
            mock.openedFolders = mock.openedFolders.concat([account + "/" + folder])
            mock.folderRowsAsked = mock.folderRowsAsked.concat([all])
        }
        function actMany(keys, action) {
            mock.acted = mock.acted.concat([{ keys: JSON.parse(keys), action: action }])
            if (action === "trash")
                mock.drop(JSON.parse(keys).reduce((all, k) => all.concat(k), []))
        }
        function act(key, action, target) {
            mock.acted = mock.acted.concat([{ keys: [key], action: action, one: true }])
            if (action === "trash")
                mock.drop([key])
        }
        function drop(keys) {
            mock.gone = mock.gone.concat(keys)
            const asked = mock.mailboxAsked.filter(a => a !== "")
            if (asked.length > 0)
                mock.publish(JSON.parse(asked[asked.length - 1]))
        }
        // The tree's acts on the servers' folders, as asked.
        property var folderActs: []
        function createFolder(account, name, into) {
            mock.folderActs = mock.folderActs.concat(["make " + account + " " + name + " " + into])
        }
        function renameMailFolder(account, folder, value, moving) {
            mock.folderActs = mock.folderActs.concat(["rename " + account + " " + folder + " " + value + " " + moving])
        }
        function deleteFolder(account, folder) {
            mock.folderActs = mock.folderActs.concat(["delete " + account + " " + folder])
        }
        function keepFolder(account, folder, kept) {
            mock.folderActs = mock.folderActs.concat(["keep " + account + " " + folder + " " + kept])
            return ""
        }
        function moveMessages(keys, account, folder) {
            mock.moved = mock.moved.concat([{ keys: JSON.parse(keys), account: account, folder: folder }])
        }
        function readMessage(key) {
            Qt.callLater(() => mock.messageRead(key, mock.reading, ""))
        }
        function findMessage(ticket, asked) {
            const ref = JSON.parse(asked)
            Qt.callLater(() => mock.messageFound(ticket, JSON.stringify({ state: "here", file: ref.file, address: ref.address, place: "", reused: false, said: "" })))
        }
        function clearMailSearch() {
        }
        function viewFlag(name) {
            return false
        }
        function siteForSender(address) {
            return "null"
        }
        function contactFor(address) {
            return ""
        }
        function opened(key) {
        }
        function attachmentsUnscanned() {
            return false
        }
        // The words above the attachments, as Rust says them (attachments::label).
        function attachmentsScanWords() {
            return "Each attachment is checked by ClamAV before it opens or is saved."
        }
        function uriOf(kind, id) {
            return ""
        }
        function related(uri) {
            return "[]"
        }
    }

    QtObject {
        id: host

        property bool open: false
        property var ref: null
        property var leftRef: null

        function leave() {
        }
        function show(ref) {
        }
    }

    Item {
        id: fakeWindow

        anchors.fill: parent

        property int page: 2
        property bool compact: false
        property var cardRef: null
        property var cardHost: host
        property var mailPage: null
        property var moment: ({ sleep: false, quiet: false })
        property var font: ({ family: "" })
        property alias mailFrom: opener.from
        property var movedTo: null
        property var asked: []

        function openMail(ref) {
            fakeWindow.asked = fakeWindow.asked.concat([ref])
            opener.open(ref)
        }
        function openMailRow(ref) {
            fakeWindow.openMail(ref)
        }
        function openedByHand() {
        }
        function mailBack() {
            opener.back()
        }
        property var things: []
        function openThing(item) {
            fakeWindow.things = fakeWindow.things.concat([item])
        }
        function compose(kind, key) {
        }
        function linkFrom(source) {
        }
        function openDraft(id) {
        }
        // What "For future mail like this one…" asked: the message's file.
        property var rules: []
        property var helped: []
        function forwardToHelper(key) {
            fakeWindow.helped = fakeWindow.helped.concat([key])
        }
        function ruleFromMail(key) {
            fakeWindow.rules = fakeWindow.rules.concat([key])
        }
    }

    MailOpener {
        id: opener

        window: fakeWindow
        sioul: mock
    }

    Component {
        id: mailComponent

        MailPage {
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    TestCase {
        name: "Mailbox"
        when: windowShown

        // Each test on a computer's size, the stand-in's own rows and the hours' filter, whatever the one before left.
        // The rows' settings and the rows a test added, as they were, whatever a test that failed left.
        function cleanup() {
            testTheme.rows = { pictures: "grey", opacity: 0.8, colour_coding: false, marks: true, category_icon: false }
            root.extra = []
        }

        function init() {
            fakeWindow.compact = false
            mock.bulk = 0
            mock.ticked = null
            mock.off = []
        }

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && item.contentItem !== item)
                return find(item.contentItem, name)
            return null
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

        function lastAsk() {
            return JSON.parse(mock.mailboxAsked[mock.mailboxAsked.length - 1])
        }

        // A Mail page made as the window makes it, its addresses arrived, the mailbox shown.
        function made() {
            mock.mailboxAsked = []
            mock.acted = []
            mock.gone = []
            mock.moved = []
            mock.broughtFolders = 0
            mock.mailAccounts = ""
            fakeWindow.asked = []
            const page = createTemporaryObject(mailComponent, fakeWindow, { width: 1100, height: 800 })
            fakeWindow.mailPage = page
            mock.mailAccounts = root.accountsJson
            tryCompare(page, "boxShown", true)
            tryVerify(() => page.box !== null && page.boxRows.length > 0)
            return page
        }

        function boxList(page) {
            return find(page, "mailboxList")
        }

        function boxModel(page) {
            return boxList(page).model
        }

        function rowItem(page, subject) {
            return all(page, i => i.objectName === "mailboxRow:" + subject && i.visible)[0] || null
        }

        // The view chosen in the head's first drop-down (Tout, Non lus, Envoyés, Indésirables, Usurpations).
        function pickView(page, id) {
            find(page, "mailView").picked([id])
        }

        // "All addresses", chosen when Mail opens on a computer: received and sent
        // in time order, under their days, one line each; the marks of both
        // addresses; the filter as the hours say (work's), saying so, and no
        // resting line: home's own mail out until its area is ticked.
        function test_all_addresses_is_chosen_when_mail_opens() {
            const page = made()
            compare(page.account, "")
            tryVerify(() => find(page, "folderNode:") !== null)
            verify(find(page, "folderNode:").highlighted, "highlighted in the column")
            compare(lastAsk().chip, "all")
            compare(page.listItems.map(r => r.subject), ["On both lists", "Quote for the cooperative", "Sent to Iris"])
            const list = boxList(page)
            verify(list.visible && list.section.property === "day")
            compare(find(page, "folderList").count, 0, "no folder rows made beside it")
            tryVerify(() => rowItem(page, "On both lists") !== null)
            const both = rowItem(page, "On both lists")
            // One line: as tall as one line of text and its paddings.
            verify(both.height < 40, "one line: " + both.height)
            // No letters beside the face: the left edge says the address; a screen reader names both.
            compare(all(both, i => i.textFormat === Text.RichText && (i.text || "").indexOf("<span") >= 0).length, 0, "no address letters in the row")
            const words = page.boxRowWords(page.listItems[0])
            verify(words.indexOf(root.marks.work.title) >= 0 && words.indexOf(root.marks.home.title) >= 0, "both addresses named: " + words)
            // Its dot in words: a screen reader hears "not read" (accessibility pass 1).
            verify(words.indexOf("mail-row-unread") >= 0, "not read, said: " + words)
            verify(page.boxRowWords(Object.assign({}, page.listItems[0], { unread: false, answered: true, attachments: true, flagged: true })).indexOf("mail-row-answered, mail-row-attachment, ui-flagged") >= 0, "its marks, said")
            const areas = find(page, "mailboxAreas")
            verify(areas.visible && areas.said.indexOf("area-filter-work") === 0, "the filter says what shows: " + areas.said)
            compare(all(page, i => i.objectName === "mailboxResting" || i.objectName === "mailboxShowResting").length, 0, "no resting line")
            verify(lastAsk().account === undefined && lastAsk().shown_resting === undefined, "the filter is Rust's: never asked")
            // Admin and leisure ticked too: home's mail in, the list asked anew.
            page.tickAreas("work+admin+household+leisure")
            compare(mock.ticked, "work+admin+household+leisure")
            verify(lastAsk().fresh)
            compare(page.listItems.map(r => r.subject), ["On both lists", "Quote for the cooperative", "Sent to Iris", "Dinner on Friday"])
            verify(!areas.isSet, "every area: Domaine at rest, its name")
            // As the hours say again.
            page.areasAsHours()
            compare(mock.ticked, null)
            compare(page.listItems.map(r => r.subject), ["On both lists", "Quote for the cooperative", "Sent to Iris"])
        }

        // The filter's boxes and the addresses' switches (part 1 of 4 November
        // 2026): a box ticked asks Rust and the list anew; an address switched
        // off leaves only what another address shows holds, its mark hollow,
        // then on again; what shows is both: areas ticked and addresses on.
        // 0c (13 December 2026): a topic the filter keeps that is no longer one of yours
        // (removed here, on another device, by an agent) is dropped by Rust, which shows
        // every topic and says so; the page's filter drops it too, so that the control
        // shows what the list applies. Another topic's drop leaves the chosen ones; several
        // ticked are asked together (a message in any one of them, R5-3).
        function test_a_kept_topic_gone_clears_itself() {
            const page = made()
            page.chooseTopic(["choir", "tax"])
            compare(page.boxTopics, ["choir", "tax"])
            compare(lastAsk().topics, ["choir", "tax"], "several topics asked together")
            mock.topicGone = "other"
            mock.publish(lastAsk())
            compare(page.boxTopics, ["choir", "tax"], "another topic gone: the chosen ones stay")
            mock.topicGone = "choir"
            mock.publish(lastAsk())
            compare(page.boxTopics, ["tax"], "gone: dropped, the other ticked one kept")
            page.askBoxAgain()
            compare(lastAsk().topics, ["tax"], "asked without it from now on")
            page.chooseTopic("")
            compare(page.boxTopics, [], "one id or none, as the window's other doors say it")
            mock.topicGone = ""
        }

        // A 1-point border between the addresses' folders and the list, which drags (CardEdge.qml),
        // and a thin neutral scroll bar that never reads as an address's coloured mark.
        function test_a_border_between_the_folders_and_the_list() {
            const page = made()
            const edge = find(page, "treeEdge")
            verify(edge !== null && edge.lined)
            compare(edge.keyBase, "pane-width.mail.tree")
            compare(find(edge, "columnBorder").width, 1)
        }

        function test_the_filter_s_boxes_and_switches() {
            const page = made()
            const areas = find(page, "mailboxAreas")
            areas.unfold()
            tryCompare(areas, "unfolded", true)
            const leisure = all(page.Overlay.overlay, i => i.objectName === "filter:areas:leisure" && i.visible)[0]
            verify(leisure && !leisure.checked)
            mouseClick(leisure)
            compare(mock.ticked, "work+leisure")
            tryVerify(() => page.listItems.some(r => r.subject === "Dinner on Friday"))
            verify(all(page.Overlay.overlay, i => i.objectName === "filter:areas:hours" && i.visible).length === 1, "« Selon vos heures », a line of Domaine")
            areas.fold()
            // Work switched off in « Adresses »: what home holds stays (the list to both), its own mail too.
            const addresses = find(page, "mailAddresses")
            verify(addresses.visible && !addresses.isSet, "two addresses: the filter, at rest")
            addresses.picked(["home"])
            compare(mock.off, ["work"])
            compare(page.listItems.map(r => r.subject), ["On both lists", "Dinner on Friday"])
            tryVerify(() => addresses.isSet && addresses.said === root.marks.home.title, 2000, "its value: " + addresses.said)
            // Leisure unticked again: home shows nothing ticked for it, work is off: nothing at all.
            page.tickAreas("work")
            compare(page.listItems.length, 0)
            // « Tout montrer »: every address on, every area ticked.
            find(page, "mailHead").showAll()
            compare(mock.off, [])
            compare(mock.ticked, "work+admin+household+leisure")
            compare(page.listItems.map(r => r.subject), ["On both lists", "Quote for the cooperative", "Sent to Iris", "Dinner on Friday"])
        }

        // Spam and Not spam (part 1 of 4 November 2026): on every row your
        // filter flagged or that lies in a junk folder, beside its quiet word on
        // a computer, in its menu instead of Junk, and in the reader; the act
        // is the Porch's own (`act`, each address's copy); rows not flagged
        // offer Junk as before. A folder's flagged row, the same.
        // The mail rows' design (16 December 2026): no Spam or Not spam on a row; its menu starts
        // with what the message is (Légitime, Usurpé, Indésirable), the current state ticked, each
        // its act; a spam row carries its sign in the picture's place.
        function test_the_state_is_said_in_the_row_s_menu() {
            const page = made()
            pickView(page, "spam")
            tryVerify(() => rowItem(page, "You have won") !== null)
            const row = rowItem(page, "You have won")
            verify(all(row, i => (i.objectName === "rowSpam" || i.objectName === "rowNotSpam") && i.visible).length === 0, "no button on the row")
            const sign = all(row, i => i.objectName === "rowSign" && i.visible)[0]
            verify(sign !== undefined && sign.kind === "spam", "its sign in the picture's place")
            verify(all(row, i => i.objectName === "rowFace" && i.visible).length === 0, "no picture beside it")
            openMenu(page, "You have won")
            tryVerify(() => menuItem(page, "standing-legitimate") !== null)
            verify(menuItem(page, "standing-spam").checked && !menuItem(page, "standing-legitimate").checked, "the current state ticked")
            menuItem(page, "standing-legitimate").triggered()
            compare(mock.acted[mock.acted.length - 1], { keys: [root.keyOf(5, "work")], action: "not-spam", one: true })
            // The reader: its one control of legitimate, usurped or spam (the words of 15 December 2026), no Spam button beside it.
            const before = mock.reading
            mock.reading = JSON.stringify(Object.assign(JSON.parse(before), { standing: { now: "spam", by: "sioul", acts: { legitimate: "not-spam", usurped: "forged", spam: "spam" }, note: "", account: "work", folder: "", choices: [], suggested: "Usurpations" } }))
            page.clickRow(0, page.listItems[0].key, 0)
            tryVerify(() => find(page, "mailReader") !== null && find(page, "mailReader").item !== null)
            const reader = find(page, "mailReader")
            verify(find(reader, "act:spam") === null && find(reader, "act:not-spam") === null, "one control, not two buttons")
            mock.reading = before
            page.back()
            // A row that is legitimate: « Indésirable » and « Usurpé » in its menu, each its act.
            pickView(page, "all")
            openMenu(page, "Quote for the cooperative")
            tryVerify(() => menuItem(page, "standing-spam") !== null)
            verify(menuItem(page, "standing-legitimate").checked)
            menuItem(page, "standing-spam").triggered()
            compare(mock.acted[mock.acted.length - 1].action, "spam")
            openMenu(page, "Quote for the cooperative")
            tryVerify(() => menuItem(page, "standing-usurped") !== null)
            menuItem(page, "standing-usurped").triggered()
            compare(mock.acted[mock.acted.length - 1], { keys: [root.keyOf(2, "work")], action: "forged", one: true })
        }

        // The chips, one at a time, nothing counted; what was chosen kept, read back next time.
        function test_the_chips_and_the_marks() {
            const page = made()
            pickView(page, "spam")
            compare(lastAsk().chip, "spam")
            compare(page.listItems.map(r => r.subject), ["You have won"])
            compare(find(page, "mailView").chosen, ["spam"])
            verify(find(page, "mailView").isSet, "the selected look")
            pickView(page, "sent")
            compare(page.listItems.map(r => r.subject), ["Sent to Iris", "Sent to Paul"])
            pickView(page, "all")
            // Five views, one at a time, none saying a number; « Usurpations » the fifth.
            const views = find(page, "mailView")
            compare(views.options.map(o => o.id), ["all", "unread", "sent", "spam", "forged"])
            verify(!views.multi)
            for (const one of views.options)
                verify(!/[0-9]/.test(one.text), one.id)
            pickView(page, "forged")
            compare(lastAsk().chip, "forged")
            pickView(page, "all")
            // Kept on this device: the next page starts from it; an older Sioul's one address is no filter.
            mock.kept = JSON.stringify({ chip: "unread", account: "work" })
            const next = made()
            compare(next.boxChip, "unread")
            compare(lastAsk().chip, "unread")
            mock.kept = "{}"
        }

        // The head's order and the selection's « État ▾ » (the views redesign): « Par catégorie »
        // asks Rust for the rows by category and is kept on this device; « Par conversation »
        // is the list's own switch. A selection takes the tools' line's place at the same
        // height; « Usurpé » sends each row as its own menu does, « Indésirable » all at once.
        function test_the_order_and_the_selection_s_state() {
            const page = made()
            const head = find(page, "mailHead")
            const sort = find(head, "mailSort")
            // Orders in the sort; « Par conversation » ticked in its list, under a filet, never a
            // button of its own on the line (22 December 2026).
            compare(sort.options.map(o => o.id), ["date", "topic"])
            compare(sort.extras.map(o => o.id), ["threads"])
            verify(find(head, "mailThreads") === null)
            sort.picked("topic")
            verify(lastAsk().by_topic === true && !lastAsk().threads, JSON.stringify(lastAsk()))
            compare(mock.display.mail.sort, "topic")
            compare(sort.chosen, "topic")
            verify(!sort.extras[0].checked)
            sort.extraToggled("threads", true)
            compare(mock.threadsSwitched[mock.threadsSwitched.length - 1], "mailbox:true")
            verify(lastAsk().threads === true && lastAsk().by_topic === false)
            verify(sort.extras[0].checked)
            compare(sort.chosen, "date", "a conversation is never under a category")
            sort.picked("topic")
            compare(mock.threadsSwitched[mock.threadsSwitched.length - 1], "mailbox:false", "by category lets conversations go")
            verify(!sort.extras[0].checked)
            sort.picked("date")
            verify(!lastAsk().threads && !lastAsk().by_topic)
            // A selection: the bar in the tools' place, the list not moved.
            const tools = find(head, "viewHeadToolsLine")
            const y = tools.mapToItem(page, 0, 0).y
            const quote = page.listItems.find(r => r.subject === "Quote for the cooperative")
            page.clickRow(0, page.listItems[0].key, Qt.ControlModifier)
            page.clickRow(1, quote.key, Qt.ControlModifier)
            verify(head.selecting && find(head, "viewSelectionBar").visible)
            compare(tools.mapToItem(page, 0, 0).y, y)
            verify(find(head, "selectionStanding").visible, "« État ▾ » among the acts")
            const before = mock.acted.length
            page.standSelection("usurped")
            const forged = mock.acted.slice(before)
            compare(forged.map(a => a.action), ["forged", "forged"], "each row as its menu's « Usurpé »")
            verify(!head.selecting, "let go after")
            page.clickRow(1, quote.key, Qt.ControlModifier)
            page.standSelection("spam")
            compare(mock.acted[mock.acted.length - 1], { keys: [quote.key], action: "spam" })
            // « Légitime »: a row already legitimate is left as it is; a spam row is Not spam,
            // a usurped one "It is genuine" (the rows' `standing`, mail-rows' data).
            const quiet = mock.acted.length
            page.clickRow(1, quote.key, Qt.ControlModifier)
            page.standSelection("legitimate")
            compare(mock.acted.length, quiet, "nothing to change")
            const shown = page.boxRows.slice()
            page.boxRows = shown.map((r, i) => i === 0 ? Object.assign({}, r, { standing: "spam" }) : i === 1 ? Object.assign({}, r, { standing: "usurped" }) : r)
            page.clickRow(0, page.listItems[0].key, Qt.ControlModifier)
            page.clickRow(1, page.listItems[1].key, Qt.ControlModifier)
            page.standSelection("legitimate")
            compare(mock.acted.slice(quiet).map(a => a.action).sort(), ["genuine", "not-spam"])
            page.boxRows = shown
        }

        // A change of order (17 December 2026: the list emptied, the head's line folded or
        // unfolded): the rows stay until the new order's first page comes, the same set after;
        // the head's line keeps its height and the sort its width; the sort sits after the filters.
        function test_a_change_of_order_keeps_the_rows_and_the_line() {
            const page = made()
            const head = find(page, "mailHead")
            const sort = find(head, "mailSort")
            const keys = () => page.boxRows.map(r => r.key).sort().join(" ")
            const before = keys()
            const height = head.height, width = sort.width
            verify(sort.mapToItem(head, 0, 0).x > find(head, "mailMore").mapToItem(head, 0, 0).x, "the sort after the filters")
            mock.later = true
            sort.picked("topic")
            compare(keys(), before, "the rows shown until the new ones come")
            verify(boxModel(page).count > 0)
            mock.publish(lastAsk())
            mock.later = false
            compare(keys(), before, "the same set in another order")
            compare(head.height, height, "the line's height kept")
            compare(sort.width, width, "the sort's width kept")
            sort.extraToggled("threads", true)
            compare(head.height, height)
            compare(sort.width, width, "« Par conversation » shown, the sort's width kept")
            sort.picked("date")
            compare(keys(), before)
        }

        // « Plus de critères… » opens its list of criteria in the head, never the search by
        // conditions (17 December 2026); a criterion ticked asks the mailbox again with it, and
        // the button counts it.
        function test_more_criteria_opens_its_list_and_narrows_the_mailbox() {
            const page = made()
            // Wide enough that the head's filters stay on its line (narrower, they go to the sheet).
            page.width = 2200
            tryVerify(() => !find(page, "viewHeadFilters").parent.objectName.startsWith("sheet") && find(find(page, "mailMore"), "filter:more").enabled)
            const more = find(page, "mailMore")
            // Past the test's window at this width: pressed by its signal.
            find(more, "filter:more").clicked()
            tryCompare(more, "unfolded", true)
            verify(!page.searchOpen, "the search by conditions stays closed")
            const flagged = all(page.Overlay.overlay, i => i.objectName === "mailMark:flagged" && i.visible)[0]
            verify(flagged && !flagged.checked)
            const asked = mock.mailboxAsked.length
            mouseClick(flagged)
            verify(mock.mailboxAsked.length > asked, "the mailbox asked again")
            compare(lastAsk().marks, ["flagged"])
            compare(more.setCount, 1)
            mouseClick(flagged)
            compare(lastAsk().marks, [])
            more.fold()
        }

        // A tick in Domaine flips its box at once, before the list's new page comes; the
        // list asked once. A folder chosen asks for that folder alone.
        function test_a_tick_flips_at_once_and_a_folder_asks_for_itself() {
            const page = made()
            const areas = find(page, "mailboxAreas")
            areas.unfold()
            tryCompare(areas, "unfolded", true)
            const leisure = all(page.Overlay.overlay, i => i.objectName === "filter:areas:leisure" && i.visible)[0]
            verify(leisure && !leisure.checked)
            mock.later = true
            const asked = mock.mailboxAsked.length
            mouseClick(leisure)
            verify(leisure.checked, "flipped at once, no page come yet")
            compare(mock.mailboxAsked.length, asked + 1, "the list asked once")
            mock.later = false
            areas.fold()
            const opened = mock.openedFolders.length
            page.openFolder("work", "INBOX", false)
            compare(mock.openedFolders.slice(opened), ["work/INBOX"], "one folder read")
        }

        // What is not shown now is said by « Adresses » itself (its value, the selected look),
        // no line at the list's head; no horizon: no older mail said, no line at the list's end.
        function test_what_is_hidden_is_said_by_the_filter_itself() {
            const page = made()
            verify(find(page, "mailboxHidden") === null, "no head line")
            verify(find(page, "mailboxEnd") === null && find(page, "mailboxEarlier") === null, "no line at the list's end")
            verify(lastAsk().windows === undefined, "the window asks no weeks")
            page.switchAddress("home", false)
            tryVerify(() => find(page, "mailAddresses").isSet)
            verify(find(page, "mailHead").filtersSet >= 1 && find(page, "mailHead").offersShowAll)
            find(page, "mailHead").showAll()
            compare(mock.off.length, 0, "switched on again")
        }

        // A tap opens through the window's one opener, by its address, its file a
        // hint; Back closes it, the list where it was, Mail's own.
        function test_a_tap_opens_through_the_opener_and_back_keeps_the_place() {
            const page = made()
            const list = boxList(page)
            tryVerify(() => rowItem(page, "Quote for the cooperative") !== null)
            const row = rowItem(page, "Quote for the cooperative")
            list.contentY = 0
            mouseClick(row, 120, row.height / 2)
            compare(fakeWindow.asked.length, 1)
            compare([fakeWindow.asked[0].address, fakeWindow.asked[0].account], ["mid:m2@example.org", "work"])
            tryCompare(page, "openKey", page.listItems[1].key)
            verify(page.reading)
            page.back()
            compare(page.openKey, "")
            compare(fakeWindow.page, 2, "Mail's own Back: the list again")
            verify(page.boxShown && boxList(page).visible)
        }

        // The keyboard opens a message as a tap does (the AT-SPI recheck of 11
        // December 2026: Space did nothing on a message's row, only Enter opened
        // it): Space, then Enter, on the row with the focus, which a screen reader
        // hears by its words. On a computer's row and on a phone's.
        function test_space_and_enter_open_a_message_data() {
            return [{ tag: "computer", compact: false, width: 1100 }, { tag: "phone", compact: true, width: 412 }]
        }

        function test_space_and_enter_open_a_message(data) {
            fakeWindow.compact = data.compact
            const page = made()
            page.width = data.width
            tryVerify(() => rowItem(page, "Quote for the cooperative") !== null)
            const row = rowItem(page, "Quote for the cooperative")
            root.Window.window.requestActivate()
            tryVerify(() => root.Window.window.active, 2000, "the test's window active")
            row.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => row.activeFocus, 2000, "the row has the focus")
            compare(root.Window.activeFocusItem.Accessible.name, page.boxRowWords(row.item), "said by its words")
            keyClick(Qt.Key_Space)
            compare(fakeWindow.asked.length, 1, "Space opens it")
            compare([fakeWindow.asked[0].address, fakeWindow.asked[0].account], ["mid:m2@example.org", "work"])
            tryCompare(page, "openKey", row.item.key)
            page.back()
            compare(page.openKey, "")
            tryVerify(() => rowItem(page, "Quote for the cooperative") !== null)
            const again = rowItem(page, "Quote for the cooperative")
            again.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => again.activeFocus, 2000, "the row has the focus again")
            keyClick(Qt.Key_Return)
            compare(fakeWindow.asked.length, 2, "Enter opens it")
            tryCompare(page, "openKey", again.item.key)
            page.back()
            fakeWindow.compact = false
        }

        function focusedRow(page, subject) {
            tryVerify(() => rowItem(page, subject) !== null)
            const row = rowItem(page, subject)
            root.Window.window.requestActivate()
            tryVerify(() => root.Window.window.active, 2000, "the test's window active")
            row.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => row.activeFocus, 2000, "the row has the focus")
            return row
        }

        // Delete on a row puts that row in the trash, never the message open beside it; the keyboard
        // goes to the row that took its place. Of a row in the selection, all the selection.
        function test_delete_is_the_focused_row_s() {
            const page = made()
            const first = focusedRow(page, "Quote for the cooperative")
            keyClick(Qt.Key_Return)
            const open = first.item.key
            tryCompare(page, "openKey", open)
            const items = page.listItems
            const other = items.findIndex(r => r.key !== open && !r.member)
            const row = focusedRow(page, items[other].subject)
            const key = row.item.key
            mock.acted = []
            keyClick(Qt.Key_Delete)
            compare(mock.acted.length, 1)
            compare(mock.acted[0].action, "trash")
            verify([].concat(...mock.acted[0].keys.map(k => [].concat(k))).indexOf(key) >= 0, "the row's own: " + JSON.stringify(mock.acted))
            verify(page.openKey === open, "the message open stays open")
        }

        // Alt+Right on a row asks where to move it, the keyboard on the first folder, then on the
        // one last moved to; Enter moves that row, never the message open beside it.
        function test_alt_and_an_arrow_ask_where_to_move() {
            const page = made()
            fakeWindow.movedTo = null
            const items = page.listItems
            const row = focusedRow(page, items[0].subject)
            const folder = () => page.Window.activeFocusItem.modelData
            keyClick(Qt.Key_Right, Qt.AltModifier)
            tryVerify(() => folder() !== undefined && folder().name !== undefined, 2000, "the keyboard on a folder")
            const first = page.Window.activeFocusItem
            const others = all(page.Overlay.overlay, i => i !== first && i.visible && i.clicked !== undefined && i.modelData !== undefined && i.modelData.name !== undefined)
            verify(others.length > 0)
            others[others.length - 1].forceActiveFocus(Qt.TabFocusReason)
            const second = folder().name
            verify(second !== undefined && page.Window.activeFocusItem !== first)
            mock.moved = []
            keyClick(Qt.Key_Return)
            compare(mock.moved.length, 1)
            compare(mock.moved[0].folder, second)
            verify([].concat(...mock.moved[0].keys.map(k => [].concat(k))).indexOf(row.item.key) >= 0, JSON.stringify(mock.moved))
            compare(fakeWindow.movedTo, { account: mock.moved[0].account, folder: second })
            focusedRow(page, items[0].subject)
            keyClick(Qt.Key_Left, Qt.AltModifier)
            tryVerify(() => folder() !== undefined && folder().name === second && page.Window.activeFocusItem !== first, 2000, "on the folder last moved to")
            keyClick(Qt.Key_Escape)
            compare(mock.moved.length, 1, "Escape moves nothing")
        }

        // Ctrl+Space selects the row, Shift+Down goes on to the next, Escape lets go.
        function test_rows_are_selected_by_keys() {
            const page = made()
            const items = page.listItems
            const row = focusedRow(page, items[0].subject)
            keyClick(Qt.Key_Space, Qt.ControlModifier)
            compare(page.selectedKeys, [items[0].key])
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(page.selectedKeys.length, 2)
            verify(!row.activeFocus, "the keyboard on the next row")
            keyClick(Qt.Key_Up, Qt.ShiftModifier)
            compare(page.selectedKeys, [items[0].key], "back to one")
            keyClick(Qt.Key_Escape)
            compare(page.selectedKeys.length, 0)
        }

        // A selection across two addresses, with Ctrl, acted on in one go; then
        // dragged onto a folder, as from a search.
        function test_a_selection_across_addresses_acted_on_and_dragged() {
            const page = made()
            page.tickAreas("work+admin+household+leisure")
            const items = page.listItems
            const workRow = items.findIndex(r => r.subject === "Quote for the cooperative")
            const homeRow = items.findIndex(r => r.subject === "Dinner on Friday")
            page.clickRow(workRow, items[workRow].key, Qt.ControlModifier)
            page.clickRow(homeRow, items[homeRow].key, Qt.ControlModifier)
            compare(page.selectedKeys.length, 2)
            verify(items[workRow].account !== items[homeRow].account, "two addresses")
            page.actOnSelection("archive")
            compare(mock.acted.length, 1)
            compare(mock.acted[0].action, "archive")
            compare(mock.acted[0].keys.slice().sort(), [items[workRow].key, items[homeRow].key].sort())
            // Dragged onto a folder: the row with the selection it is in.
            page.clickRow(workRow, items[workRow].key, Qt.ControlModifier)
            page.clickRow(homeRow, items[homeRow].key, Qt.ControlModifier)
            page.startDrag(items[workRow].key)
            verify(page.dragging)
            page.dropOn("work", "Archive")
            compare(mock.moved.length, 1)
            compare([mock.moved[0].account, mock.moved[0].folder, mock.moved[0].keys.length], ["work", "Archive", 2])
            page.letGo()
        }

        function menuItem(page, text) {
            return all(page.Overlay.overlay, i => i.text === text && i.visible && i.triggered !== undefined)[0] || null
        }

        function openMenu(page, subject) {
            tryVerify(() => rowItem(page, subject) !== null)
            const row = rowItem(page, subject)
            mouseClick(row, 120, row.height / 2, Qt.RightButton)
        }

        // A row held by two addresses is one message: its menu's Mark read and
        // Delete, the selection, a drag and the reader act on each address's
        // copy at once; deleted, the row leaves. A row of one copy (Gmail's
        // inbox and All Mail give one key) acts once (review of 863e4c4, M1).
        function test_a_row_s_actions_act_on_each_address() {
            const page = made()
            const both = root.keysOf(root.allRows[0])
            compare(page.rowKeys(page.listItems[0]), both)
            openMenu(page, "On both lists")
            tryVerify(() => menuItem(page, "ui-mark-read") !== null)
            menuItem(page, "ui-mark-read").triggered()
            compare(mock.acted[mock.acted.length - 1], { keys: [both], action: "read" })
            // The selection: the row's copies together, beside a row of one.
            const quote = page.listItems.find(r => r.subject === "Quote for the cooperative")
            page.clickRow(0, page.listItems[0].key, Qt.ControlModifier)
            page.clickRow(1, quote.key, Qt.ControlModifier)
            page.actOnSelection("archive")
            compare(mock.acted[mock.acted.length - 1], { keys: [both, quote.key], action: "archive" })
            // Dragged onto a folder: the row as one, Rust moving one copy of it.
            page.clickRow(0, page.listItems[0].key, Qt.ControlModifier)
            page.startDrag(page.listItems[0].key)
            page.dropOn("work", "Archive")
            compare(mock.moved[mock.moved.length - 1].keys, [both])
            page.letGo()
            // The reader, opened on it: each copy too.
            page.clickRow(0, page.listItems[0].key, 0)
            tryVerify(() => find(page, "mailReader") !== null && find(page, "mailReader").item !== null)
            find(page, "mailReader").act("flag")
            compare(mock.acted[mock.acted.length - 1], { keys: [both], action: "flag" })
            page.back()
            // The list laid out again at its whole width before a row is pressed.
            tryVerify(() => rowItem(page, "On both lists") !== null && rowItem(page, "On both lists").width > 500, 2000)
            // Deleted from its menu: both copies, and the row leaves.
            openMenu(page, "On both lists")
            tryVerify(() => menuItem(page, "ui-trash") !== null)
            menuItem(page, "ui-trash").triggered()
            compare(mock.acted[mock.acted.length - 1], { keys: [both], action: "trash" })
            tryVerify(() => page.listItems.every(r => r.subject !== "On both lists"))
            // One copy: acted on once, by its key.
            page.tickAreas("work+admin+household+leisure")
            openMenu(page, "Dinner on Friday")
            tryVerify(() => menuItem(page, "ui-trash") !== null)
            const before = mock.acted.length
            menuItem(page, "ui-trash").triggered()
            compare(mock.acted.length, before + 1)
            compare(mock.acted[before], { keys: [root.keyOf(4, "home")], action: "trash", one: true })
        }

        // A row's menu copies who wrote it, without opening it (12 December 2026).
        function test_a_row_s_menu_copies_its_sender() {
            mock.copied = []
            const page = made()
            openMenu(page, "Quote for the cooperative")
            tryVerify(() => menuItem(page, "copy-sender") !== null)
            menuItem(page, "copy-sender").triggered()
            compare(mock.copied, ["ana@example.org"])
            compare(mock.status, "ui-copied")
            // Opened, its subject selects and copies as its people do.
            const quote = page.listItems.find(r => r.subject === "Quote for the cooperative")
            page.clickRow(1, quote.key, 0)
            tryVerify(() => find(page, "readerSubject") !== null && find(page, "readerSubject").text === "Quote for the cooperative")
            const subject = find(page, "readerSubject")
            verify(subject.readOnly && subject.selectByMouse)
            subject.copy(subject.copied)
            compare(mock.copied[1], "Quote for the cooperative")
            page.back()
        }

        // A row's menu offers each act once (13 December 2026): what acts on the message, then
        // "For future mail like this one…" (the rule's editor, filled from it), then Add ▸,
        // which makes something new (a payment among them, no longer beside it), and Link
        // to…; every act it offered before is still there; by a right click on a computer, a
        // long press on a phone.
        function test_a_row_s_menu_offers_each_act_once_data() {
            return [{ tag: "computer", compact: false }, { tag: "phone", compact: true }]
        }
        function test_a_row_s_menu_offers_each_act_once(data) {
            fakeWindow.compact = data.compact
            fakeWindow.rules = []
            const page = made()
            if (data.compact) {
                page.width = 412
                page.height = 891
            }
            tryVerify(() => rowItem(page, "Quote for the cooperative") !== null)
            const row = rowItem(page, "Quote for the cooperative")
            if (data.compact)
                row.pressAndHold()
            else
                mouseClick(row, 120, row.height / 2, Qt.RightButton)
            let first = null
            tryVerify(() => (first = all(page.Overlay.overlay, i => i.objectName === "act:read" && i.visible && i.triggered !== undefined)[0] || null) !== null)
            const menu = first.menu
            // What the message is comes first: its three states (the mail rows' design, 16 December 2026).
            compare([0, 1, 2].map(i => menu.itemAt(i).objectName), ["state:legitimate", "state:usurped", "state:spam"])
            // Its entries by their acts, Add ▸'s apart.
            const acts = []
            const added = []
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (!item || !item.visible || item.triggered === undefined)
                    continue
                if (item.subMenu) {
                    for (let j = 0; j < item.subMenu.count; ++j)
                        added.push(item.subMenu.itemAt(j).objectName)
                } else {
                    acts.push(item.objectName)
                }
            }
            const may = ["state:legitimate", "state:usurped", "state:spam", "act:select", "act:reply", "act:forward", "act:forward-helper", "act:copy-sender", "act:read", "act:flag", "act:topic", "act:archive", "act:trash",
                         "act:move", "act:rule", "act:link"]
            for (const name of acts)
                verify(may.indexOf(name) >= 0, "the menu holds " + name + ": " + JSON.stringify(acts))
            for (const name of added)
                verify(/^add:/.test(name), "Add ▸ holds " + name)
            const every = acts.concat(added)
            const seen = {}
            for (const name of every) {
                verify(seen[name] === undefined, name + " twice: " + JSON.stringify(every))
                seen[name] = true
            }
            // Every act of the row's menu at 3ffa0737, by its words then, and the act that does it now.
            const before = [["Select", "act:select"], ["Reply", "act:reply"], ["Forward", "act:forward"], ["Copy the sender's address", "act:copy-sender"],
                            ["Mark read", "act:read"], ["Flag", "act:flag"], ["Topic…", "act:topic"], ["Archive", "act:archive"], ["Trash", "act:trash"],
                            ["Junk, now « Indésirable » first in the menu (16 December 2026)", "state:spam"], ["Move to…", "act:move"], ["A payment…", "add:movement"], ["Add ▸ A task", "add:task"],
                            ["Add ▸ A rule for mail like this one", "act:rule"], ["Link to…", "act:link"]]
            for (const was of before)
                verify(every.indexOf(was[1]) >= 0, was[0] + " is still there, as " + was[1])
            // "For future mail like this one…": the rule's editor, filled from this message.
            const rule = all(page.Overlay.overlay, i => i.objectName === "act:rule" && i.visible)[0]
            compare(rule.text, "mail-rule-like-this")
            // Once a project says who helps with it: the message goes to them, as a draft.
            const helper = all(page.Overlay.overlay, i => i.objectName === "act:forward-helper")[0]
            verify(helper !== undefined && helper.text === "hand-forward")
            rule.triggered()
            const quote = page.listItems.find(r => r.subject === "Quote for the cooperative")
            compare(fakeWindow.rules, [quote.key])
            fakeWindow.helped = []
            helper.triggered()
            compare(fakeWindow.helped, [quote.key])
            if (menu.visible)
                menu.close()
            tryVerify(() => !menu.visible)
            fakeWindow.compact = false
        }

        // The quick search, typed, asks Rust across every address after a pause.
        function test_the_quick_search_asks_across_addresses() {
            const page = made()
            page.tickAreas("work+admin+household+leisure")
            const field = all(find(page, "mailHead"), i => i.objectName === "viewSearch" && i.visible)[0]
            verify(field, "the search field in sight")
            field.text = "dinner"
            field.textEdited()
            tryCompare(page, "query", "dinner")
            tryVerify(() => lastAsk().query === "dinner")
            compare(page.listItems.map(r => r.subject), ["Dinner on Friday"])
            verify(page.boxShown, "still the mailbox")
        }

        // A phone held sideways (891 by 412, a computer's layout, the page 835 wide beside its rail):
        // the head folds to Chercher and « Filtres » where its line lacks room; wide, every
        // filter in sight (LB, item 4: nothing of the head cut).
        function test_sideways_the_head_folds() {
            const page = made()
            page.width = 835
            page.height = 412
            const head = find(page, "mailHead")
            tryVerify(() => head.folded, 2000, "folded: natural " + head.naturalWidth + " in " + head.toolsLine.width)
            verify(find(head, "viewSearch").visible && find(head, "viewFilters").visible)
            page.width = 2000
            tryVerify(() => !head.folded, 2000, "natural " + head.naturalWidth + " in " + head.toolsLine.width)
        }

        // A sender's picture come changes its own row, not every row in sight (18 December 2026).
        function test_a_picture_come_changes_its_row_alone() {
            const page = made()
            const model = boxModel(page)
            tryVerify(() => model.count === 3)
            const rows = page.boxRows.map(r => Object.assign({}, r))
            rows[1].face = "file:///stand-in/face.png"
            const touched = []
            const note = (from, to) => {
                for (let i = from.row; i <= to.row; i++)
                    touched.push(i)
            }
            model.dataChanged.connect(note)
            page.applyBoxPage(JSON.stringify({ sentence: "", addresses: page.box.addresses, filter: page.box.filter, chip: page.box.chip, start: 0, more: false, prefix: "", rows: rows }))
            model.dataChanged.disconnect(note)
            compare(model.get(1).face, "file:///stand-in/face.png")
            compare(Array.from(new Set(touched)), [1])
        }

        // From the mailbox to a folder and back: neither list is ever handed
        // the other's rows, not even for a moment (a warning would say so).
        function test_neither_list_is_handed_the_other_s_rows() {
            const page = made()
            mock.mailFolder = JSON.stringify({ items: [{ key: "/stand-in/mail/work/cur/17770000.U7-9.sioul:2,S", uri: "mid:f9@example.org", who: "Ben", address: "ben@example.org", subject: "In the inbox", date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false }], title: "Inbox", sentence: "", role: "inbox", more: false })
            failOnWarning(/undefined|TypeError|ReferenceError/)
            page.openFolder("work", "INBOX")
            compare(page.listItems.map(r => r.subject), ["In the inbox"])
            tryVerify(() => find(page, "folderList").count === 1)
            page.openBox()
            compare(page.listItems.map(r => r.subject), ["On both lists", "Quote for the cooperative", "Sent to Iris"])
            tryVerify(() => boxList(page).count === 3)
            // Its rows given once the change has settled (ListPlace.qml): none.
            tryCompare(find(page, "folderList"), "count", 0)
            mock.mailFolder = ""
        }

        // "Flag only" in a folder (decided 3 November 2026): a message your filter
        // flagged where it lies says its quiet word beside its subject; one not flagged, nothing.
        function test_a_flagged_message_says_so_in_its_folder() {
            const page = made()
            const row = (n, subject, spam) => ({ key: "/stand-in/mail/work/cur/1777000" + n + ".U7-" + n + ".sioul:2,S", uri: "mid:f" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: subject, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false, spam: spam })
            mock.mailFolder = JSON.stringify({ items: [row(1, "A doubt", "maybe spam"), row(2, "A friend", "")], title: "Inbox", sentence: "", role: "inbox", more: false })
            page.openFolder("work", "INBOX")
            tryVerify(() => find(page, "folderList").count === 2)
            wait(50)
            const quiet = all(page, c => (c.objectName === "rowWord" || c.objectName === "rowWordNarrow") && c.visible)
            compare(quiet.map(c => c.text), ["maybe spam"])
            mock.mailFolder = ""
        }

        // A folder's row acts on the message it draws (review S6): new mail comes on top
        // while the list holds its rows (a flick), the page's rows shift before the drawn
        // ones do, and Not spam on a row still takes that row's message, as its menu does.
        function test_a_folder_row_acts_on_its_own_message() {
            const page = made()
            const row = (n, subject) => ({ key: "/stand-in/mail/work/cur/1780000" + n + ".U7-" + n + ".sioul:2,S", uri: "mid:s6-" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: subject, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false, spam: "maybe spam" })
            mock.mailFolder = JSON.stringify({ items: [row(1, "First flagged"), row(2, "Second flagged")], title: "Inbox", sentence: "", role: "inbox", more: false })
            page.openFolder("work", "INBOX")
            tryCompare(find(page, "folderList"), "count", 2)
            tryVerify(() => rowItem(page, "Second flagged") !== null)
            const second = rowItem(page, "Second flagged")
            mock.mailFolder = JSON.stringify({ items: [row(0, "New flagged"), row(1, "First flagged"), row(2, "Second flagged")], title: "Inbox", sentence: "", role: "inbox", more: false })
            compare(page.listItems[1].subject, "First flagged", "the page's rows shifted")
            mock.acted = []
            // Its menu's « Indésirable » (the row's buttons gone, 16 December 2026) acts on the row drawn.
            mouseClick(second, 120, second.height / 2, Qt.RightButton)
            tryVerify(() => menuItem(page, "standing-spam") !== null)
            menuItem(page, "standing-spam").triggered()
            compare(mock.acted[mock.acted.length - 1].keys, [row(2, "").key])
            compare(page.rowOf(second.item).subject, "Second flagged")
            mock.mailFolder = ""
        }

        // A row's subject hovered on a computer (11 December 2026): the start of its text,
        // asked once by its file, then its tooltip and its description for a screen
        // reader; a search's row found on its server says so and asks nothing; a hostile
        // message's, nothing; a phone asks nothing.
        function test_a_row_s_subject_tells_the_start_of_its_text() {
            const page = made()
            const row = page.listItems[0]
            mock.asks = []
            page.askStart(row)
            compare(mock.asks, ["message-start " + row.key])
            compare(page.startOf(row), "", "nothing until it is known")
            mock.answered("message-start " + row.key, "Hello Noa,\n\nThe meeting moves to Thursday.")
            compare(page.startOf(row), "Hello Noa,\n\nThe meeting moves to Thursday.")
            page.askStart(row)
            compare(mock.asks.length, 1, "known: not asked again")
            tryVerify(() => rowItem(page, row.subject) !== null)
            compare(rowItem(page, row.subject).Accessible.description, "Hello Noa,\n\nThe meeting moves to Thursday.")
            // The list's one tooltip (WholeTip.qml): the whole subject when cut, then the start of its text.
            compare(page.subjectTip(row, false), "Hello Noa,\n\nThe meeting moves to Thursday.")
            compare(page.subjectTip(row, true), row.subject + "\nHello Noa,\n\nThe meeting moves to Thursday.")
            compare(page.startOf({ key: "x", server: true }), "mail-start-not-here")
            page.askStart({ key: "y", server: true })
            page.askStart({ key: "z", hostile: true })
            compare(page.startOf({ key: "z", hostile: true }), "")
            // A folder's hostile row (review S5): its flag kept through the row's shape, nothing asked.
            const hostileRow = page.folderRowOf({ key: "h", who: "Someone at example.org", hostile: true })
            verify(hostileRow.hostile)
            page.askStart(hostileRow)
            compare(page.startOf(hostileRow), "")
            fakeWindow.compact = true
            page.askStart({ key: "w" })
            fakeWindow.compact = false
            compare(mock.asks.length, 1, "neither a server's row, a hostile one nor a phone asks")
        }

        // One row for both lists (11 December 2026), no shield on it (the mail rows' design,
        // 16 December 2026): how far the origin is proven ends who's tooltip, « Non confirmé »
        // there for a failed check; the address's colour on the left edge only with « Codage couleur ».
        function test_a_folder_draws_the_mailbox_s_row_without_a_shield() {
            const page = made()
            const row = (n, level, origin, unconfirmed) => ({ key: "/stand-in/mail/work/cur/1779000" + n + ".U7-" + n + ".sioul:2,S", uri: "mid:s" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: "Shield " + n, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: level, trust: "", checks: "", server: false, origin: origin, unconfirmed: unconfirmed })
            mock.mailFolder = JSON.stringify({ items: [row(1, "verified", "domain", ""), row(2, "own", "", ""), row(3, "forged", "unknown", "letters.example")], title: "Inbox", sentence: "", role: "inbox", more: false })
            failOnWarning(/undefined|TypeError|ReferenceError/)
            page.openFolder("work", "INBOX")
            tryCompare(find(page, "folderList"), "count", 3)
            tryVerify(() => rowItem(page, "Shield 1") !== null)
            verify(all(page, i => i.objectName === "rowShield").length === 0, "no shield on any row")
            compare(page.whoTip(page.listItems[0]), "Ben\nben@example.org\ntrust-origin-domain")
            compare(page.whoTip(page.listItems[1]), "Ben\nben@example.org", "what you sent: no check said")
            verify(page.whoTip(page.listItems[2]).indexOf("trust-unconfirmed") > 0, page.whoTip(page.listItems[2]))
            verify(all(rowItem(page, "Shield 3"), i => i.objectName === "rowSign" && i.visible).length === 0, "a failed check: no sign")
            const edge = find(rowItem(page, "Shield 1").background, "rowEdge")
            verify(page.edged && !edge.visible, "no colour coding by default")
            testTheme.rows = Object.assign({}, testTheme.rows, { colour_coding: true })
            tryVerify(() => edge.visible)
            verify(Qt.colorEqual(edge.color, page.accentOf("work")), String(edge.color))
            testTheme.rows = Object.assign({}, testTheme.rows, { colour_coding: false })
            mock.mailFolder = ""
        }

        // "Topic…" on several messages ticks the topic they all have, in a folder as in
        // the mailbox; a doubt of Sioul's ("maybe") is no topic there; mixed: none ticked.
        function test_the_topic_several_share_is_ticked() {
            const page = made()
            const row = (n, topic, why) => ({ key: "/stand-in/mail/work/cur/1778" + (1000 + n) + ".U7-" + n + ".sioul:2,S", uri: "mid:t" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: "Note " + n, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false, topic: topic ? "Impôts" : "", topic_id: topic, topic_why: why })
            mock.mailFolder = JSON.stringify({ items: [row(1, "tax", "yours"), row(2, "tax", "sender"), row(3, "tax", "maybe"), row(4, "", "")], title: "Inbox", sentence: "", role: "inbox", more: false })
            page.openFolder("work", "INBOX")
            tryCompare(find(page, "folderList"), "count", 4)
            const keys = n => page.listItems.slice(0, n).map(r => r.key)
            compare(page.sharedTopic(keys(2), null), "tax")
            compare(page.sharedTopic(keys(3), null), "", "a doubt is no topic")
            compare(page.sharedTopic([page.listItems[3].key, page.listItems[0].key], null), "", "mixed: none")
            compare(page.sharedTopic([page.listItems[2].key], page.listItems[2]), "", "one row's doubt")
            compare(page.sharedTopic([page.listItems[1].key], page.listItems[1]), "tax")
            // A category's name leaves the rows (the mail rows' design, 16 December 2026): no word for it.
            wait(50)
            const quiet = all(page, c => (c.objectName === "rowWord" || c.objectName === "rowWordNarrow") && c.visible).map(c => c.text)
            verify(quiet.filter(t => t === "Impôts").length === 0, JSON.stringify(quiet))
            mock.mailFolder = ""
        }

        // With the topics' icons on, a wide row keeps the icon's room before its subject
        // when its message has none, so that every subject starts at the same place; the
        // setting off, no room at all.
        function test_every_subject_starts_at_the_same_place() {
            const page = made()
            const row = (n, topic) => ({ key: "/stand-in/mail/work/cur/1776" + (1000 + n) + ".U7-" + n + ".sioul:2,S", uri: "mid:s" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: "Note " + n, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false, topic: topic ? "Impôts" : "", topic_id: topic, topic_why: topic ? "yours" : "" })
            testTheme.tagLooks = { topic: { tax: { icon: "love", colour: "", coloured: false } } }
            testTheme.rows = Object.assign({}, testTheme.rows, { category_icon: true })
            mock.mailFolder = JSON.stringify({ items: [row(1, "tax"), row(2, "")], title: "Inbox", sentence: "", role: "inbox", more: false })
            page.openFolder("work", "INBOX")
            const list = find(page, "folderList")
            tryCompare(list, "count", 2)
            wait(50)
            const shown = name => all(list.contentItem, c => c.objectName === name && c.visible)
            compare(shown("rowTopicIcon").length, 1, "one icon, on the row whose message has one")
            compare(shown("rowTopicSlot").length, 2, "its room on both rows")
            const subjects = shown("rowSubject")
            compare(subjects.length, 2)
            compare(subjects[0].mapToItem(list, 0, 0).x, subjects[1].mapToItem(list, 0, 0).x, "both subjects start at the same place")
            // Where the subjects start with the room, read now: the same labels move once it goes.
            const withRoom = subjects[0].mapToItem(list, 0, 0).x
            // Off: no room, and the subjects still in line.
            testTheme.rows = Object.assign({}, testTheme.rows, { category_icon: false })
            wait(50)
            compare(shown("rowTopicSlot").length, 0, "no room when the icons are off")
            const plain = shown("rowSubject")
            compare(plain[0].mapToItem(list, 0, 0).x, plain[1].mapToItem(list, 0, 0).x)
            verify(plain[0].mapToItem(list, 0, 0).x < withRoom, "the room taken back")
            testTheme.tagLooks = ({})
            mock.mailFolder = ""
        }

        // Let go after a while unseen (PageKeeper.qml), Mail made again on the mailbox gives back
        // « Plus de critères », its search words and as many rows as it had loaded; once they are
        // all there, the message that was open beyond the first sixty, the selection and the place
        // in the list. Asked something then (a folder), it does that, nothing kept in the way.
        function test_mail_made_again_gives_back_its_rows_its_message_and_its_place() {
            mock.bulk = 130
            const page = made()
            page.toggleMark("flagged", true)
            page.query = "Note"
            page.askBoxAgain()
            const list = boxList(page)
            tryCompare(page.boxRows, "length", 60)
            list.positionViewAtEnd()
            tryCompare(page.boxRows, "length", 120)
            const far = page.boxRows[100].key
            const chosen = page.boxRows[101].key
            page.openKey = far
            page.clickRow(101, chosen, Qt.ControlModifier)
            list.positionViewAtIndex(90, ListView.Beginning)
            const place = Math.round(list.contentY - list.originY)
            verify(place > 0)
            const state = page.keptState()
            compare([state.rows, state.query, JSON.stringify(state.marks), state.open, JSON.stringify(state.selected)], [120, "Note", "[\"flagged\"]", far, JSON.stringify([chosen])])
            mock.mailboxAsked = []
            const again = createTemporaryObject(mailComponent, fakeWindow, { width: 1100, height: 800 })
            again.restoreState(state)
            tryCompare(again, "boxShown", true)
            compare([lastAsk().rows, lastAsk().query, JSON.stringify(lastAsk().marks)], [120, "Note", "[\"flagged\"]"], "asked as it was")
            tryCompare(again, "openKey", far)
            compare(again.selectedKeys, [chosen], "the selection")
            tryVerify(() => Math.abs(Math.round(boxList(again).contentY - boxList(again).originY) - place) < 2, 3000, "the place in the list")
            compare([again.keptOpen, again.keptList, again.keptAsk], ["", null, null], "given back once")
            // Asked something now: done, as for a page never let go.
            again.openFolder("work", "INBOX")
            compare([again.boxShown, again.account, again.query, again.openKey], [false, "work", "", ""])
            mock.bulk = 0
        }

        // A search by conditions open when Mail was let go: open again with its conditions, over
        // the mailbox it was made over.
        function test_mail_made_again_gives_back_its_search() {
            const page = made()
            page.searchWith([{ field: "anywhere", test: "contains", value: "Quote", until: "" }], true)
            const state = page.keptState()
            compare(state.search.match, "any")
            compare(state.search.conditions[0].value, "Quote")
            mock.searched = []
            const again = createTemporaryObject(mailComponent, fakeWindow, { width: 1100, height: 800 })
            again.restoreState(state)
            tryCompare(again, "boxShown", true)
            verify(again.searchOpen, "the search open again")
            const asked = mock.searched[mock.searched.length - 1]
            compare([asked.match, asked.conditions[0].value], ["any", "Quote"], "asked with its conditions")
        }

        // A folder made again: its rows asked as many as before, the message open beyond its
        // first sixty opened once they come; asked first for another message, that one wins.
        function test_a_folder_made_again_reopens_a_message_beyond_its_first_rows() {
            const page = made()
            const row = n => ({ key: "/stand-in/mail/work/cur/1777" + (1000 + n) + ".U7-" + n + ".sioul:2,S", uri: "mid:p" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: "Note " + n, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false })
            const rows = n => Array.from({ length: n }, (_, i) => row(i))
            const state = { account: "work", folder: "INBOX", drafts: false, open: row(95).key, link: "", query: "", marks: [], threads: {}, search: null, rows: 120, scroll: 0, selected: [], choosing: false }
            mock.mailFolder = ""
            mock.folderRowsAsked = []
            const again = createTemporaryObject(mailComponent, fakeWindow, { width: 1100, height: 800 })
            again.restoreState(state)
            compare(mock.folderRowsAsked, [120], "as many rows as before")
            mock.mailFolder = JSON.stringify({ items: rows(120), title: "Inbox", sentence: "", role: "inbox", more: true })
            tryCompare(again, "openKey", row(95).key)
            mock.mailFolder = ""
            const other = createTemporaryObject(mailComponent, fakeWindow, { width: 1100, height: 800 })
            other.restoreState(state)
            other.openFolder("work", "Archive")
            compare(other.folder, "Archive")
            mock.mailFolder = JSON.stringify({ items: rows(120), title: "Archive", sentence: "", role: "archive", more: false })
            wait(0)
            compare(other.openKey, "", "the folder asked: nothing of the old one opens")
            mock.mailFolder = ""
        }

        // A folder has no horizon either (8 November 2026): its first sixty rows,
        // the next sixty asked as its end comes into view, no "Earlier" button.
        function test_a_folder_comes_by_pages() {
            const page = made()
            const row = n => ({ key: "/stand-in/mail/work/cur/1777" + (1000 + n) + ".U7-" + n + ".sioul:2,S", uri: "mid:p" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: "Note " + n, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false })
            const rows = n => Array.from({ length: n }, (_, i) => row(i))
            mock.folderRowsAsked = []
            mock.mailFolder = JSON.stringify({ items: rows(60), title: "Inbox", sentence: "", role: "inbox", more: true })
            page.openFolder("work", "INBOX")
            compare(mock.folderRowsAsked[0], 60)
            const list = find(page, "folderList")
            tryCompare(list, "count", 60)
            list.positionViewAtEnd()
            tryVerify(() => mock.folderRowsAsked.length === 2)
            compare(mock.folderRowsAsked[1], 120)
            mock.mailFolder = JSON.stringify({ items: rows(90), title: "Inbox", sentence: "", role: "inbox", more: false })
            tryCompare(list, "count", 90)
            tryVerify(() => list.contentY > 0, 2000, "the list where it was, not at its top: " + list.contentY)
            list.positionViewAtEnd()
            wait(50)
            compare(mock.folderRowsAsked.length, 2, "nothing more asked once the folder says so")
            mock.mailFolder = ""
        }

        // The list comes by pages of sixty (§6): the first at once, the next as
        // the list's end comes into view, never the list again, nothing said at
        // its end; a page published again changes its rows in place, the list
        // where it was.
        function test_the_list_comes_by_pages() {
            mock.bulk = 130
            const page = made()
            compare(lastAsk().rows, 60)
            verify(lastAsk().fresh, "the first page: new to the list")
            compare([page.boxRows.length, page.boxMore], [60, true])
            const list = boxList(page)
            list.positionViewAtEnd()
            tryCompare(page.boxRows, "length", 120)
            compare([lastAsk().rows, lastAsk().fresh], [120, false])
            list.positionViewAtEnd()
            // Three of the stand-in's rows (home's own left out by the filter) and the 130.
            tryVerify(() => page.boxRows.length === 133 && !page.boxMore)
            compare(boxModel(page).count, 133)
            // Page two again, one subject changed: in place, nothing else moves.
            list.positionViewAtIndex(70, ListView.Beginning)
            const y = list.contentY
            const again = root.pagesFor(lastAsk())[1]
            again.rows[0].subject = "Changed in place"
            mock.mailboxPage(JSON.stringify(again))
            compare(page.boxRows[60].subject, "Changed in place")
            compare([boxModel(page).count, list.contentY], [133, y])
            // A page fewer (mail deleted elsewhere): the last page left says no more follow; the list ends there.
            const first = root.pagesFor(Object.assign({}, lastAsk(), { rows: 60 }))[0]
            first.more = false
            mock.mailboxPage(JSON.stringify(first))
            compare([boxModel(page).count, page.boxRows.length, page.boxMore], [60, 60, false])
            mock.bulk = 0
        }

        // On a phone (§4.4, §4.5, §4.8, §6): Mail opens on "All addresses" and asks
        // for the other folders' round once (decision 19); the rows take two
        // lines; at most 12 objects a row and 400 for the whole page; a long press
        // opens the row's menu, Select a selection the bar acts on across
        // addresses; a tap opens the message over the page, Back the list where it was.
        function test_a_phone_s_mailbox() {
            fakeWindow.compact = true
            mock.bulk = 130
            const page = made()
            page.width = 412
            page.height = 891
            compare(mock.broughtFolders, 1, "the other folders asked for, once")
            tryVerify(() => rowItem(page, "On both lists") !== null)
            const row = rowItem(page, "On both lists")
            verify(row.height > 40, "two lines: " + row.height)
            const count = item => {
                let n = 1
                for (let i = 0; i < item.children.length; ++i)
                    n += count(item.children[i])
                return n
            }
            const rows = all(page, i => i.objectName.indexOf("mailboxRow:") === 0)
            verify(rows.length > 5)
            // Twelve objects a row, and one for the sender's picture (9 December 2026): its
            // address's edge is the background's gradient, its dot the picture's ring. One more for
            // the topic's bare icon before its word (11 December 2026). One more for the sender's
            // shield before who wrote, the shared row's (11 December 2026, one row for both lists).
            // The mail rows' design (16 December 2026): the shield gone; the dot back before who
            // (no ring), the sign's place (an empty Loader on most rows) and the mark of what it asks: 17.
            // A conversation drawn as a tree (29 December 2026): its arrow and size in the first
            // column, moved there from the hour, and the tree's line and branch: 20.
            for (const one of rows)
                verify(count(one) <= 20, one.objectName + ": " + count(one))
            // The page less its rows (twenty objects each at most since the conversation's tree,
            // 29 December 2026): 230 at most since the views' one head (16 December 2026), whose
            // drop-downs stay made when folded; how many rows are made follows the list's height,
            // which the shorter head gave back.
            const beside = () => count(page) - 20 * all(page, i => i.objectName.indexOf("mailboxRow:") === 0).length
            verify(beside() <= 230, "the page beside its rows: " + beside())
            console.info("sioul-objects: a phone's mailbox page " + count(page) + ", its rows " + rows.length + ", a row at most " + Math.max(...rows.map(count)))
            // A long press: the row's menu, then Select, then a tap chooses another.
            row.pressAndHold()
            tryVerify(() => menuItem(page, "ui-select") !== null)
            menuItem(page, "ui-select").triggered()
            verify(page.choosing)
            const quote = rowItem(page, "Quote for the cooperative")
            quote.clicked()
            compare(page.selectedKeys.length, 2)
            page.actOnSelection("read")
            compare(mock.acted[mock.acted.length - 1], { keys: [root.keysOf(root.allRows[0]), root.keyOf(2, "work")], action: "read" })
            // A tap opens it over the page; Back, the list where it was.
            const list = boxList(page)
            list.positionViewAtIndex(40, ListView.Beginning)
            const y = list.contentY
            page.clickRow(40, page.boxRows[40].key, 0)
            tryVerify(() => page.reading && !list.visible)
            page.back()
            tryVerify(() => list.visible)
            compare(list.contentY, y)
            // The reader goes with Back: the page within its objects again.
            tryVerify(() => beside() <= 230, 5000, "after Back: " + beside())
            // Shown again: asked again within the minute, once more (Rust keeps the minute).
            page.visible = false
            page.visible = true
            compare(mock.broughtFolders, 2)
            fakeWindow.compact = false
            mock.bulk = 0
        }

        // On a computer, the other folders are not asked for: its watcher brings them.
        function test_a_computer_asks_no_round() {
            const page = made()
            compare(mock.broughtFolders, 0)
        }

        // The folders in the one tree (FolderTree.qml): the views, a filet, each address a source with
        // its colour, the first open; its folders as its server ranks them, one inside another by their
        // server names; unread without a number, said by a folded address too; a folder kept on its
        // server only quiet, with its cloud; the rest under « Autres dossiers », which only folds.
        function test_the_folders_are_the_one_tree() {
            const entry = (name, title, role, more) => Object.assign({ name: name, title: title, role: role, icon: "inode-directory", unread: false, kept: true }, more || {})
            mock.drafts = JSON.stringify([{ id: "d1", to: "", subject: "Draft" }])
            const page = made()
            mock.mailAccounts = JSON.stringify([
                { id: "work", title: "noa@work.example.org", tint: 2, unread: true, resting: false, folders: [entry("INBOX", "Inbox", "inbox", { unread: true }), entry("INBOX.Sent", "Sent", "sent"), entry("INBOX.Bills", "Bills", "other"), entry("INBOX.Bills.2026", "Bills.2026", "other"), entry("INBOX.Letters", "Letters", "other", { kept: false })], more: [entry("INBOX.Old", "Old", "other")] },
                { id: "home", title: "noa@home.example.org", tint: 1, unread: true, resting: false, labels: true, folders: [entry("INBOX", "Inbox", "inbox", { unread: true })], more: [] }
            ])
            const tree = find(page, "mailTree")
            const said = () => tree.rows.map(r => r.depth + r.title)
            tryVerify(() => said().length > 8)
            compare(said(), ["0mailbox-title", "0ui-drafts-here", "0noa@work.example.org", "1Inbox", "1Sent", "1Bills", "1Letters", "1ui-more-folders", "0noa@home.example.org"])
            const line = name => find(page, "folderNode:" + name)
            tryVerify(() => line("home") !== null)
            waitForRendering(page)
            verify(!find(line("work"), "folderColour").visible, "colour coding off: no dot (16x)")
            verify(find(line("work/INBOX"), "folderDot").visible && !find(line("work"), "folderDot").visible && find(line("home"), "folderDot").visible)
            verify(find(line("work/INBOX.Letters"), "folderCloud").visible)
            const last = find(tree, "folderNewLine")
            verify(last.visible && last.mapToItem(page, 0, 0).y > line("home").mapToItem(page, 0, 0).y, "« New folder… » ends the tree")
            // What each line offers.
            compare([tree.actsOf("/drafts"), tree.actsOf("work"), tree.actsOf("work/INBOX.Sent"), tree.actsOf("work/INBOX.Bills")], [[], ["make"], ["make"], ["make", "rename", "move", "delete"]])
            compare([tree.extras("work/INBOX"), tree.extras("work/INBOX.Bills").map(e => e.id), tree.extras("work/INBOX.Letters").map(e => e.id)], [[], ["forget"], ["keep"]])
            // Chosen: the folder, the drafts; an address and the fold only fold.
            mock.openedFolders = []
            mouseClick(line("work/INBOX.Bills"))
            compare(mock.openedFolders, ["work/INBOX.Bills"])
            verify(line("work/INBOX.Bills").highlighted && !line("").highlighted)
            tree.toggle("work/INBOX.Bills")
            tryVerify(() => line("work/INBOX.Bills/INBOX.Bills.2026") !== null)
            compare(line("work/INBOX.Bills/INBOX.Bills.2026").text, "2026", "inside, its own name alone")
            tree.choose("home")
            compare(mock.openedFolders.length, 1)
            verify(said().length > 10, "unfolded")
            tree.choose("/drafts")
            verify(page.draftsShown && tree.selected === "/drafts")
            page.openFolder("home", "INBOX")
            compare(tree.selected, "home/INBOX", "opened from elsewhere, its line is said")
            // The acts reach the server by its own names.
            const ask = page.folderAsk
            page.folderAct("make", "work/INBOX.Bills")
            ask.acted("make", "", "2027", ask.into)
            ask.acted("make", "", "Top", "home")
            page.folderAct("rename", "work/INBOX.Bills/INBOX.Bills.2026")
            compare(find(ask.contentItem, "folderDialogName").text, "2026")
            ask.acted("rename", "work/INBOX.Bills/INBOX.Bills.2026", "Last", "")
            page.folderAct("move", "work/INBOX.Letters")
            verify(ask.offered.length > 0 && ask.offered.every(p => p.path.startsWith("work")), "inside its address")
            ask.acted("move", "work/INBOX.Letters", "", "work/INBOX.Bills")
            tree.moved("work/INBOX.Bills/INBOX.Bills.2026", "work")
            page.folderAct("keep", "work/INBOX.Letters")
            compare(mock.folderActs, ["make work 2027 INBOX.Bills", "make home Top ", "rename work INBOX.Bills.2026 Last false", "rename work INBOX.Letters INBOX.Bills true", "rename work INBOX.Bills.2026  true", "keep work INBOX.Letters true"])
            verify(!tree.canMove("work/INBOX.Letters", "home") && !tree.canMove("work/INBOX.Sent", "work/INBOX.Bills"))
            // A folder that holds messages is deleted after one question, its messages to the
            // address's trash (question 22, 22 December 2026): nothing before « Supprimer ».
            mock.folderActs = []
            page.folderAct("delete", "work/INBOX.Bills")
            const deleting = page.folderDeleteAsk.now()
            tryVerify(() => deleting.opened)
            // Its foot's buttons inside the dialog, on both edges (review 96 R96-4).
            waitForRendering(deleting.footer)
            for (const b of [find(deleting.footer, "dialogCancel"), find(deleting.footer, "dialogMain")])
                verify(b.mapToItem(deleting.footer, 0, 0).x >= 0 && b.mapToItem(deleting.footer, b.width, 0).x <= deleting.footer.width + 0.5, b.objectName + " inside the dialog")
            compare(deleting.contentItem.contentChildren[0].text, "folder-delete-ask")
            compare(mock.folderActs, [])
            deleting.accept()
            compare(mock.folderActs, ["delete work INBOX.Bills"])
            // On Gmail a folder is a label: the question says its messages stay in All Mail (review-1 M4).
            tryVerify(() => !deleting.opened)
            deleting.ask("home", { name: "Travaux", title: "Travaux" })
            tryVerify(() => deleting.opened)
            compare(deleting.contentItem.contentChildren[0].text, "folder-delete-ask-labels")
            deleting.reject()
            compare(mock.folderActs, ["delete work INBOX.Bills"], "Cancel: nothing")
            // Messages dropped on a folder go there.
            page.dragKeys = [page.boxRows[0].key]
            tree.took("home/INBOX", null)
            compare([mock.moved[0].account, mock.moved[0].folder], ["home", "INBOX"])
            mock.drafts = "[]"
            // 16x: the address's colour dot only while « Codage couleur » is on, as the rows' edge.
            compare(page.barWhere.colour, "", "nor in the window's bar")
            testTheme.rows = Object.assign({}, testTheme.rows, { colour_coding: true })
            tryVerify(() => find(line("work"), "folderColour") !== null && find(line("work"), "folderColour").visible)
            compare(String(find(line("work"), "folderColour").color), String(Qt.color(testTheme.accents[2])))
            testTheme.rows = Object.assign({}, testTheme.rows, { colour_coding: false })
        }

        function test_the_folders_beside_a_message() {
            // The folders' drop-down, opened under its button, never loops on its height (22 December 2026).
            failOnWarning(/Binding loop/)
            const page = made()
            page.width = 1384
            page.clickRow(1, page.boxRows[1].key, 0)
            tryVerify(() => page.reading)
            const tree = find(page, "mailTree"), drop = find(page, "mailTreeDrop")
            tryVerify(() => tree.visible && tree.width >= 160 && !drop.visible)
            tryVerify(() => find(page, "mailReader").width >= 470, 2000, "the message keeps its room: " + find(page, "mailReader").width)
            verify(!find(page, "mailTitleButton").visible, "no title line: the tree says it")
            page.width = 884
            tryVerify(() => drop.visible)
            compare(find(drop, "treeDrop").text, "mailbox-title")
            drop.unfold()
            tryVerify(() => drop.opened && tree.visible && find(page.Overlay.overlay, "folderNode:work/INBOX") !== null)
            tree.choose("work/INBOX")
            tryVerify(() => !drop.opened && !page.reading)
            compare(page.account, "work")
            tryVerify(() => tree.visible && tree.mapToItem(page, 0, 0).x < 40, 2000, "back in its column")
        }

        // Courriels' head stays open in a 1600-point window with the rail's names (mockup 16; 22
        // December 2026: it folded to « Filtres », needing 1120 points and more with « Catégorie »):
        // in French, a category kept, every filter on the line; each drop-down as wide as its
        // words (the mockup's 97 to 135 points), « Catégorie » saying its name at rest, « Par
        // conversation » in the sort's list.
        function test_the_head_stays_open_in_a_1600_point_window() {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const said = /^([a-z][a-z0-9-]*) = (.+)$/.exec(line)
                if (said)
                    words[said[1]] = said[2]
            }
            mock.fr = words
            mock.topicsText = JSON.stringify([{ id: "bills", name: "Factures" }, { id: "school", name: "École" }])
            // At rest: every domain ticked, every address on, « Tout montrer » not offered.
            mock.ticked = "work+admin+household+leisure"
            try {
                const page = made()
                // 1600 less the rail's 216 points.
                page.width = 1384
                wait(100)
                const head = find(page, "mailHead")
                tryVerify(() => head.naturalWidth > 0)
                const widths = {}
                for (const name of ["mailView", "mailboxAreas", "topicFilter", "mailAddresses", "mailMore", "mailSort"]) {
                    const one = find(head, name)
                    verify(one !== null && one.visible, name + " on the line")
                    widths[name] = Math.round(one.implicitWidth)
                }
                compare(head.filtersSet, 0, "at rest")
                verify(!head.folded, "open: needs " + head.naturalWidth + " (the search giving 80) in " + find(head, "viewHeadToolsLine").width + ": " + JSON.stringify(widths))
                compare(find(find(head, "topicFilter"), "dropDownText").text, "Catégorie", "its name at rest")
                for (const name of ["mailView", "mailboxAreas", "topicFilter", "mailAddresses"])
                    verify(widths[name] <= 135, name + " as wide as its words: " + widths[name])
                verify(widths.mailSort <= 140, "the sort: " + widths.mailSort)
                verify(find(head, "mailThreads") === null, "« Par conversation » in the sort's list")
            } finally {
                mock.fr = null
                mock.topicsText = "[]"
            }
        }

        // On a phone the folders are a sheet the window's bar opens (gui-redesign mockup 18):
        // the page gives the bar its drop-down and where you are, draws no button of its own,
        // and makes the addresses only while the sheet is open (§6); a line chosen closes it.
        function test_the_folders_come_with_their_sheet() {
            fakeWindow.compact = true
            testTheme.compact = true
            const page = made()
            page.width = 412
            page.height = 891
            const nodes = () => all(page.Overlay.overlay, i => i.objectName && /^folderNode:[a-z]+[/]INBOX$/.test(i.objectName) && i.visible)
            verify(page.barTree !== null, "the bar's drop-down")
            compare(page.barWhere.title, "mailbox-title", "where you are, said in the bar")
            verify(!find(page, "treeDrop"), "no button of its own in the page")
            compare(all(page, i => i.objectName && /^folderNode:/.test(i.objectName)).length, 0)
            compare(nodes().length, 0, "nothing made before the sheet opens")
            verify(!page.canGoBack, "the list: Back leaves Mail")
            page.barTree.toggle()
            tryVerify(() => page.barTree.opened && nodes().length >= 1, 2000, "the sheet, its addresses")
            const close = find(page.Overlay.overlay, "treeSheetClose")
            verify(close !== null && close.visible, "« Dossiers » and ✕ at its top")
            const tree = find(page.Overlay.overlay, "mailTree")
            verify(tree.width >= 380 && tree.mapToItem(null, 0, 0).y > 0, "a sheet the phone's width: " + tree.width)
            tree.choose("work/INBOX")
            tryVerify(() => !page.barTree.opened)
            compare(page.account, "work")
            fakeWindow.compact = false
            testTheme.compact = false
        }

        // On a phone (part 1 of 4 November 2026): the filter in the folders'
        // sheet, not beside the chips: its button, each address a box with its
        // whole address; nothing past 412 points; a box switched off asks Rust
        // and the list anew; the row's long press offers Spam and Not spam.
        function test_a_phone_s_filter_is_in_the_folders_sheet() {
            fakeWindow.compact = true
            const page = made()
            page.width = 412
            // Within the test's window, so that its last lines can be tapped.
            page.height = root.height
            verify(!find(page, "mailboxAreas").visible && !find(page, "mailAddresses").visible, "nothing of it in the head: the folders' sheet holds them")
            verify(find(page.Overlay.overlay, "mailboxFilterSheet") === null, "the sheet's own made only while it shows")
            page.openTreeSheet()
            tryVerify(() => find(page.Overlay.overlay, "mailboxFilterSheet") !== null && find(page.Overlay.overlay, "mailboxFilterSheet").visible)
            // Laid out at the phone's width before anything is measured or tapped.
            wait(100)
            const sheet = find(page.Overlay.overlay, "mailboxFilterSheet")
            const home = all(sheet, i => i.objectName === "addressBox:home" && i.visible)[0]
            verify(home && home.checked && home.text === "noa@home.example.org")
            for (const item of all(sheet, i => i.visible && i.width > 0)) {
                const right = item.mapToItem(null, item.width, 0).x
                verify(right <= 412.5, item.objectName + " passes the edge: " + right)
            }
            mouseClick(home)
            compare(mock.off, ["home"])
            verify(lastAsk().fresh)
            // The sheet's filter unfolds within the phone's width.
            const areas = find(sheet, "sheetAreas")
            areas.unfold()
            tryCompare(areas, "unfolded", true)
            for (const box of all(page.Overlay.overlay, i => i.objectName.indexOf("area:") === 0 && i.visible)) {
                const at = box.mapToItem(null, 0, 0)
                verify(at.x >= 0 && at.x + box.width <= 412.5, box.objectName + ": " + at.x + "+" + box.width)
            }
            areas.fold()
            page.barTree.fold()
            tryVerify(() => !page.barTree.opened)
            // A long press on a row: its three states first in its menu.
            pickView(page, "spam")
            tryVerify(() => rowItem(page, "You have won") !== null)
            rowItem(page, "You have won").pressAndHold()
            tryVerify(() => menuItem(page, "standing-legitimate") !== null)
            verify(menuItem(page, "standing-spam") !== null && menuItem(page, "standing-usurped") !== null)
            fakeWindow.compact = false
        }

        // A conversation's rows as Rust gives them by conversation (`mailbox::by_conversation`):
        // its newest first with its size, the rest under it, folded.
        function conversationPage(page) {
            const head = root.outOf(root.rowOf(41, "Today", "work", "Re: Plans", { unread: true }))
            const first = root.outOf(root.rowOf(42, "Today", "work", "Plans"))
            const mine = root.outOf(root.rowOf(43, "Today", "work", "Re: Plans (yours)", { kinds: ["sent"], who: "To Ana", trust_level: "own", trust: "" }))
            Object.assign(head, { thread: "mid:m41@example.org", size: 3 })
            Object.assign(first, { thread: "mid:m41@example.org", member: true })
            Object.assign(mine, { thread: "mid:m41@example.org", member: true, time: "Monday 26 October 08:00" })
            const other = root.outOf(root.rowOf(44, "Today", "home", "Alone", { face: "file:///stand-in/faces/ben.png" }))
            other.face = "file:///stand-in/faces/ben.png"
            const pages = root.pagesFor({ chip: "all", rows: 60, query: "" })
            page.applyBoxPage(JSON.stringify(Object.assign({}, pages[0], { start: 0, more: false, rows: [head, first, mine, other] })))
        }

        // Ctrl+Down and Ctrl+Up go from conversation to conversation, over its messages unfolded.
        function test_ctrl_arrows_go_by_conversation() {
            const page = made()
            page.chooseView({ kind: "threads" })
            conversationPage(page)
            tryVerify(() => rowItem(page, "Re: Plans") !== null)
            mouseClick(find(rowItem(page, "Re: Plans"), "conversation"))
            tryVerify(() => rowItem(page, "Plans") !== null)
            const on = subject => tryVerify(() => rowItem(page, subject) !== null && rowItem(page, subject).activeFocus, 2000, subject)
            focusedRow(page, "Re: Plans")
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            on("Alone")
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            on("Alone")
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Up)
            on("Plans")
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            on("Re: Plans")
            page.chooseView({ kind: "threads" })
        }

        // Your answers among the messages, by conversation (9 December
        // 2026): the switch in the title's menu, kept for this list
        // and asked of Rust; the conversation's first row says its size, the
        // rest folded until its arrow opens them, their faces a step to the right.
        function test_conversations_fold_under_their_first() {
            const page = made()
            mock.threadsSwitched = []
            page.chooseView({ kind: "threads" })
            compare(mock.threadsSwitched, ["mailbox:true"])
            verify(lastAsk().threads === true && page.threadsOn)
            conversationPage(page)
            tryVerify(() => rowItem(page, "Re: Plans") !== null)
            verify(rowItem(page, "Plans") === null, "folded")
            const head = rowItem(page, "Re: Plans")
            const button = find(head, "conversation")
            verify(button && button.visible && button.text.indexOf("3") > 0)
            mouseClick(button)
            tryVerify(() => rowItem(page, "Plans") !== null && rowItem(page, "Re: Plans (yours)") !== null)
            const faceX = row => find(row, "rowFace").mapToItem(boxList(page), 0, 0).x
            verify(faceX(rowItem(page, "Plans")) > faceX(head), "a step to the right")
            mouseClick(button)
            tryVerify(() => rowItem(page, "Plans") === null)
            // Off again, flat.
            page.chooseView({ kind: "threads" })
            compare(mock.threadsSwitched, ["mailbox:true", "mailbox:false"])
            verify(lastAsk().threads === false)
            // On a phone, its arrow and size before the hour unfold it; the hour says the hour alone.
            fakeWindow.compact = true
            const phone = made()
            phone.width = 412
            phone.chooseView({ kind: "threads" })
            conversationPage(phone)
            tryVerify(() => rowItem(phone, "Re: Plans") !== null)
            const size = find(rowItem(phone, "Re: Plans"), "conversation")
            verify(size.visible && size.text.indexOf("3") > 0, size.text)
            compare(find(rowItem(phone, "Re: Plans"), "phoneTime").text, "09:41")
            mouseClick(size)
            tryVerify(() => rowItem(phone, "Plans") !== null)
            verify(!phone.reading, "a tap on its size unfolds it, and opens no message")
            // On its subject, under them, the tap opens the message.
            const under = rowItem(phone, "Re: Plans")
            verify(phone.onConversation(under.item, under, under.width - 12, 8), "the hour too, a wide place for a finger")
            verify(!phone.onConversation(under.item, under, under.width - 12, under.height - 6), "the subject's line")
            verify(!phone.onConversation(under.item, under, 20, 8), "the picture")
            phone.chooseView({ kind: "threads" })
            fakeWindow.compact = false
        }

        // A conversation of three, a plain message and one with its category's icon, as Rust gives
        // them by conversation: the first row, then its two others, oldest first.
        function treePage(page) {
            const head = root.outOf(root.rowOf(51, "Today", "work", "Re: Budget", { unread: true, read: false }))
            const older = root.outOf(root.rowOf(52, "Today", "work", "Budget"))
            const mine = root.outOf(root.rowOf(53, "Today", "work", "Re: Budget (yours)", { kinds: ["sent"], who: "To Ana", trust_level: "own", trust: "" }))
            Object.assign(head, { thread: "mid:m51@example.org", size: 3 })
            Object.assign(older, { thread: "mid:m51@example.org", member: true })
            Object.assign(mine, { thread: "mid:m51@example.org", member: true })
            const plain = root.outOf(root.rowOf(54, "Today", "home", "Alone", { who: "Ben" }))
            const tagged = root.outOf(root.rowOf(55, "Today", "work", "Your statement", { who: "A bank" }))
            Object.assign(tagged, { topic: "Taxes", topic_id: "tax", topic_why: "yours" })
            const pages = root.pagesFor({ chip: "all", rows: 60, query: "" })
            page.applyBoxPage(JSON.stringify(Object.assign({}, pages[0], { start: 0, more: false, rows: [head, older, mine, plain, tagged] })))
        }

        // A conversation drawn as a tree, the list by conversation, the category's icons on: its size on
        // its first row, after who; unfolded, a line down from the first row's picture to each other
        // row's, the last one's ending there, each other row a step right. No other row gives any room
        // for it (30 December 2026): picture, who and subject where they are with conversations off; the
        // subjects in line on a computer. A screen reader told which conversation an other row is in.
        // On a computer, and at a phone's 412 points.
        function test_a_conversation_is_drawn_as_a_tree_data() {
            return [{ tag: "computer", compact: false, width: 1100 }, { tag: "phone", compact: true, width: 412 }]
        }

        function test_a_conversation_is_drawn_as_a_tree(data) {
            fakeWindow.compact = data.compact
            testTheme.tagLooks = { topic: { tax: { icon: "love", colour: "", coloured: false } } }
            testTheme.rows = Object.assign({}, testTheme.rows, { category_icon: true })
            const page = made()
            page.width = data.width
            page.height = 800
            page.chooseView({ kind: "threads" })
            verify(page.threadsOn && page.leadWidth > 0 && page.treeStep > 0)
            treePage(page)
            tryVerify(() => rowItem(page, "Re: Budget") !== null)
            verify(rowItem(page, "Budget") === null, "folded")
            page.threadsOpen = page.toggle(page.threadsOpen, "mid:m51@example.org", true)
            const subjects = ["Re: Budget", "Budget", "Re: Budget (yours)", "Alone", "Your statement"]
            tryVerify(() => subjects.every(s => rowItem(page, s) !== null))
            wait(50)
            const list = boxList(page)
            const rows = subjects.map(s => rowItem(page, s))
            const head = rows[0], older = rows[1], mine = rows[2], plain = rows[3], tagged = rows[4]
            const shown = (row, name) => all(row, i => i.objectName === name && i.visible)
            const one = (row, name) => {
                const found = shown(row, name)
                verify(found.length === 1, row.objectName + ": " + name + " " + found.length)
                return found[0]
            }
            const xOf = (row, name) => one(row, name).mapToItem(list, 0, 0).x
            const yOf = item => item.mapToItem(list, 0, 0).y
            // Who, one place on every row but a conversation's others, a step right; the subject, one
            // place on a computer, under who on a phone.
            for (const row of rows) {
                const step = row === older || row === mine ? page.treeStep : 0
                compare(xOf(row, "rowFace") - xOf(head, "rowFace"), step, row.objectName + ": its picture")
                compare(xOf(row, "rowWho") - xOf(head, "rowWho"), step, row.objectName + ": who")
                compare(xOf(row, "rowSubject") - xOf(head, "rowSubject"), data.compact ? step : 0, row.objectName + ": its subject")
            }
            verify(shown(tagged, "rowTopicIcon").length === 1 || data.compact, "the category's icon shown")
            // The arrow and the size: on the first row, after who, before the subject or the hour.
            const arrow = one(head, "conversation")
            verify(arrow.text.indexOf("3") > 0, arrow.text)
            const headWho = one(head, "rowWho")
            verify(arrow.mapToItem(list, 0, 0).x >= xOf(head, "rowWho") + headWho.width, "after who")
            verify(arrow.mapToItem(list, 0, 0).x + arrow.width <= (data.compact ? xOf(head, "phoneTime") : xOf(head, "rowSubject")), "before what follows")
            for (const row of [older, mine, plain, tagged])
                verify(shown(row, "conversation").length === 0, row.objectName + ": no size")
            for (const row of [plain, tagged])
                verify(shown(row, "treeLine").length === 0, row.objectName + ": no line")
            // The tree: a line down from under the picture to the first row's foot; on the next, from
            // its top to its foot; on the last, from its top to its face's middle; a branch to each face.
            const headLine = one(head, "treeLine")
            const headFace = one(head, "rowFace")
            verify(yOf(headLine) >= yOf(headFace) + headFace.height - 0.5, "the line starts under the picture")
            compare(headLine.mapToItem(list, 0, 0).x, xOf(head, "rowFace") + headFace.width / 2, "at its middle")
            compare(Math.round(yOf(headLine) + headLine.height), Math.round(yOf(head) + head.height))
            const middleLine = one(older, "treeLine")
            compare(Math.round(yOf(middleLine)), Math.round(yOf(older)), "from the row's top")
            compare(Math.round(yOf(middleLine) + middleLine.height), Math.round(yOf(older) + older.height), "to its foot")
            const lastLine = one(mine, "treeLine")
            compare(Math.round(yOf(lastLine)), Math.round(yOf(mine)))
            verify(yOf(lastLine) + lastLine.height < yOf(mine) + mine.height - 2, "the last line ends at its face")
            for (const row of [older, mine]) {
                const line = one(row, "treeLine")
                const branch = one(row, "treeBranch")
                const face = one(row, "rowFace")
                compare(line.mapToItem(list, 0, 0).x, headLine.mapToItem(list, 0, 0).x, "one line down")
                verify(Math.abs((yOf(branch) + 0.5) - (yOf(face) + face.height / 2)) <= 1, row.objectName + ": the branch at the face's middle")
                const end = branch.mapToItem(list, 0, 0).x + branch.width
                verify(end <= face.mapToItem(list, 0, 0).x && end >= face.mapToItem(list, 0, 0).x - 3, row.objectName + ": the branch reaches the face: " + end)
                compare(Math.round(yOf(lastLine) + lastLine.height - 1), Math.round(yOf(one(mine, "treeBranch"))), "the last line ends at its branch")
            }
            // Screen readers: an other row says which conversation it is in; the others say nothing of it.
            for (const row of [older, mine])
                compare(row.Accessible.description, "mail-row-in-conversation:Re: Budget")
            for (const row of [head, plain, tagged])
                verify(row.Accessible.description.indexOf("mail-row-in-conversation") < 0, row.objectName)
            compare(names.unnamed(page), [])
            // Folded: its others hidden, no line under the picture.
            page.threadsOpen = page.toggle(page.threadsOpen, "mid:m51@example.org", false)
            tryVerify(() => rowItem(page, "Budget") === null)
            verify(shown(head, "treeLine").length === 0)
            // Off: nothing moves, picture, who or subject.
            const before = ["rowFace", "rowWho", "rowSubject"].map(name => xOf(plain, name))
            page.chooseView({ kind: "threads" })
            verify(!page.threadsOn && page.leadWidth === 0 && page.treeStep === 0)
            tryVerify(() => rowItem(page, "Quote for the cooperative") !== null && rowItem(page, "On both lists") !== null)
            wait(50)
            const flat = all(list.contentItem, i => i.objectName.indexOf("mailboxRow:") === 0 && i.visible)
            verify(flat.length > 1)
            for (const row of flat) {
                verify(shown(row, "conversation").length === 0 && shown(row, "treeLine").length === 0, row.objectName + ": no size, no line")
                compare(xOf(row, "rowWho"), xOf(flat[0], "rowWho"), row.objectName + ": who")
                compare(xOf(row, "rowSubject"), xOf(flat[0], "rowSubject"), row.objectName + ": its subject")
            }
            compare(["rowFace", "rowWho", "rowSubject"].map(name => xOf(flat[0], name)), before, "a plain row gives conversations no room")
            testTheme.tagLooks = ({})
            fakeWindow.compact = false
        }

        // A folder's list by conversation draws the same tree from its array of rows: the last of
        // a conversation's others is known by the row after it.
        function test_a_folder_s_conversation_is_drawn_as_a_tree() {
            const page = made()
            compare(page.closesConversation(null, 0), true)
            const rows = [{ member: false }, { member: true }, { member: true }, { member: false }]
            compare([1, 2].map(i => page.closesConversation(rows, i)), [false, true])
            compare(page.closesConversation(rows.slice(0, 3), 2), true, "the list's last row")
            const row = (n, extra) => Object.assign({ key: "/stand-in/mail/work/cur/1775" + (1000 + n) + ".U7-" + n + ".sioul:2,S", uri: "mid:f" + n + "@example.org", who: "Ben", address: "ben@example.org", subject: "Folder " + n, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false }, extra || {})
            const thread = "/stand-in/mail/work/cur/17751001.U7-1.sioul:2,S"
            mock.mailFolder = JSON.stringify({ items: [row(1, { thread: thread, size: 3 }), row(2, { thread: thread, member: true }), row(3, { thread: thread, member: true }), row(4)], title: "Inbox", sentence: "", role: "inbox", more: false })
            page.openFolder("work", "INBOX")
            page.listThreads = Object.assign({}, page.listThreads, { folder: true })
            verify(page.threadsOn)
            const list = find(page, "folderList")
            tryCompare(list, "count", 4)
            page.threadsOpen = page.toggle(page.threadsOpen, thread, true)
            tryVerify(() => rowItem(page, "Folder 3") !== null)
            wait(50)
            const lineOf = n => all(rowItem(page, "Folder " + n), i => i.objectName === "treeLine" && i.visible)[0]
            verify(lineOf(2).height > lineOf(3).height, "the last line ends at its face")
            compare(lineOf(4), undefined, "a message alone: no line")
            compare(rowItem(page, "Folder 3").Accessible.description, "mail-row-in-conversation:Folder 1")
            const subjects = [1, 2, 3, 4].map(n => find(rowItem(page, "Folder " + n), "rowSubject").mapToItem(list, 0, 0).x)
            verify(subjects.every(x => x === subjects[0]), String(subjects))
            mock.mailFolder = ""
        }

        // Each address's accent on its rows' left edge where several mix, its
        // name said to screen readers; one address alone, none.
        function test_each_address_marks_its_rows() {
            const page = made()
            tryVerify(() => rowItem(page, "Quote for the cooperative") !== null)
            const edge = find(rowItem(page, "Quote for the cooperative").background, "rowEdge")
            // « Codage couleur » off by default (« Sobre »): no edge; on, the address's colour.
            verify(page.mixed && !edge.visible)
            testTheme.rows = Object.assign({}, testTheme.rows, { colour_coding: true })
            tryVerify(() => edge.visible)
            verify(Qt.colorEqual(edge.color, testTheme.accents[0]), String(edge.color))
            testTheme.rows = Object.assign({}, testTheme.rows, { colour_coding: false })
            compare(page.accentOf("home"), testTheme.accents[1])
            verify(page.boxRowWords(page.listItems[0]).indexOf("noa@work.example.org") === 0, "its address said first")
            // A folder of one address: its edge in that address's colour (11 December 2026).
            page.openFolder("work", "INBOX")
            verify(!page.mixed && page.edged)
        }

        // The five settings of the lists' rows (the mail rows' design, 16 December 2026), each
        // changing only what it names: the pictures in black and white by default, at 80 %; in
        // colour; hidden, who starting at the row's edge, a usurped row's name and a spam row's
        // subject struck through instead of their sign; the marks and the category's icon.
        function test_the_rows_settings_change_what_they_name() {
            const sober = Object.assign({}, testTheme.rows)
            root.extra = [root.rowOf(7, "Today", "work", "Your account", { who: "PayPal", standing: "usurped", flag: "says it is PayPal; comes from web.example", answered: true, attachments: true, flagged: true, asks: "check" })]
            const page = made()
            tryVerify(() => rowItem(page, "Your account") !== null && rowItem(page, "Quote for the cooperative") !== null)
            const usurped = rowItem(page, "Your account")
            const plain = rowItem(page, "Quote for the cooperative")
            const face = find(plain, "rowFace")
            verify(face.visible && face.grey && Math.abs(face.opacity - 0.8) < 0.001, "black and white at 80 %")
            const sign = all(usurped, i => i.objectName === "rowSign" && i.visible)[0]
            verify(sign !== undefined && sign.kind === "usurped", "the sign in the picture's place")
            compare(page.signTip(usurped.item), "row-sign-usurped\nsays it is PayPal; comes from web.example")
            const who = find(usurped, "rowWho")
            verify(!who.font.strikeout, "pictures shown: the sign says it")
            const order = ["rowAnswered", "rowAttachment", "rowFlag", "rowAsks", "rowTime"].map(n => find(usurped, n))
            verify(order.every(i => i !== null && i.visible), "the marks, then what it asks, then the hour")
            for (let i = 1; i < order.length; ++i)
                verify(order[i - 1].mapToItem(usurped, 0, 0).x < order[i].mapToItem(usurped, 0, 0).x, order[i - 1].objectName + " before " + order[i].objectName)
            verify(find(usurped, "rowSubject").mapToItem(usurped, 0, 0).x < order[0].mapToItem(usurped, 0, 0).x, "the subject before the marks")
            compare(find(usurped, "rowAsks").iconName, testTheme.kindIcons.movement)
            // Who's column: 140 to 220 points.
            verify(who.width >= 139.5 && who.width <= 220.5, "who: " + who.width)
            // In colour, at 100 %.
            testTheme.rows = Object.assign({}, sober, { pictures: "colour", opacity: 1 })
            tryVerify(() => !face.grey && face.opacity === 1)
            // Hidden: no picture, no sign; the usurped row's name struck through.
            testTheme.rows = Object.assign({}, sober, { pictures: "hidden" })
            tryVerify(() => !face.visible)
            verify(all(usurped, i => i.objectName === "rowSign" && i.visible).length === 0, "no sign with the pictures hidden (the owner's word of 16 December 2026)")
            verify(find(usurped, "rowWho").font.strikeout && !find(usurped, "rowSubject").font.strikeout)
            verify(page.boxRowWords(usurped.item).indexOf("standing-usurped") >= 0, "said in words whatever is drawn")
            // The marks off: none, the signs' words still said.
            testTheme.rows = Object.assign({}, sober, { marks: false })
            tryVerify(() => !find(usurped, "rowAnswered").visible && !find(usurped, "rowAsks").visible)
            verify(find(usurped, "rowTime").visible)
            testTheme.rows = sober
            root.extra = []
        }

        // A spam row with the pictures hidden: its subject struck through, never its sender's name.
        function test_a_spam_row_s_subject_is_struck_with_the_pictures_hidden() {
            const sober = Object.assign({}, testTheme.rows)
            testTheme.rows = Object.assign({}, sober, { pictures: "hidden" })
            const page = made()
            pickView(page, "spam")
            tryVerify(() => rowItem(page, "You have won") !== null)
            const row = rowItem(page, "You have won")
            verify(find(row, "rowSubject").font.strikeout && !find(row, "rowWho").font.strikeout)
            verify(all(row, i => i.objectName === "rowSign" && i.visible).length === 0)
            testTheme.rows = sober
            pickView(page, "all")
        }

        // What can wait is muted and has no dot; a failed check changes nothing on the row.
        function test_what_can_wait_is_muted() {
            root.extra = [root.rowOf(8, "Today", "work", "Our December news", { who: "Shop", waits: true }),
                          root.rowOf(9, "Today", "work", "Tr: photos", { who: "Lefèvre", unconfirmed: "lefevre.example", origin: "unknown", unread: true, read: false })]
            const page = made()
            tryVerify(() => rowItem(page, "Our December news") !== null && rowItem(page, "Tr: photos") !== null)
            const news = rowItem(page, "Our December news")
            verify(Qt.colorEqual(find(news, "rowWho").color, testTheme.muted) && Qt.colorEqual(find(news, "rowSubject").color, testTheme.muted))
            const failed = rowItem(page, "Tr: photos")
            verify(Qt.colorEqual(find(failed, "rowSubject").color, testTheme.text) && find(failed, "rowFace").visible, "nothing on the row")
            verify(all(failed, i => i.objectName === "rowSign" && i.visible).length === 0)
            verify(page.whoTip(failed.item).indexOf("trust-unconfirmed") > 0)
            root.extra = []
        }

        // Who wrote, by their picture where one is kept, else their initials on
        // a disc; a phone's row says it waits to be read by a dot before who (16 December 2026).
        function test_pictures_beside_the_rows() {
            const page = made()
            conversationPage(page)
            tryVerify(() => rowItem(page, "Alone") !== null)
            const kept = find(rowItem(page, "Alone"), "rowFace")
            compare(kept.source, "file:///stand-in/faces/ben.png")
            const none = find(rowItem(page, "Re: Plans"), "rowFace")
            compare(none.source, "")
            compare(none.initials, "A", "Ana's initial")
            verify(none.radius >= none.width / 2 - 0.5, "a disc")
            fakeWindow.compact = true
            const phone = made()
            phone.width = 412
            conversationPage(phone)
            tryVerify(() => rowItem(phone, "Re: Plans") !== null)
            const dot = find(rowItem(phone, "Re: Plans"), "rowDot")
            verify(dot.width > 0 && !find(rowItem(phone, "Re: Plans"), "rowFace").ring, "unread: its dot, no ring")
            fakeWindow.compact = false
        }

        // A sealed profile's picture comes as its bytes (review of 10 December,
        // F5): drawn; an address on the web never is.
        function test_a_sealed_profile_s_picture_is_drawn() {
            const png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="
            const sealed = createTemporaryObject(faceComponent, root, { source: png, name: "Ben" })
            tryVerify(() => sealed.children.some(c => c.status === Image.Ready), 2000, "its bytes drawn")
            verify(sealed.radius < sealed.width / 2, "a picture, not the initials' disc")
            const web = createTemporaryObject(faceComponent, root, { source: "https://tracker.example.net/ben.png", name: "Ben" })
            wait(50)
            verify(!web.children.some(c => c.status === Image.Ready || c.status === Image.Loading), "never asked of the web")
            verify(web.radius >= web.width / 2 - 0.5, "the initials")
        }

        // On a phone, a row is two lines whatever it holds (the mail rows' design, 16 December
        // 2026): its one word sits on the subject's line, after it, never on a third.
        function test_a_phone_s_row_is_two_lines() {
            fakeWindow.compact = true
            root.extra = [root.rowOf(10, "Today", "work", "A doubt", { flag: "maybe spam" })]
            const page = made()
            page.width = 412
            page.height = 891
            tryVerify(() => rowItem(page, "A doubt") !== null && rowItem(page, "Quote for the cooperative") !== null)
            const row = rowItem(page, "A doubt")
            const word = find(row, "phoneRowWord")
            verify(word && word.visible && word.text === "maybe spam", "its word shown")
            const subject = all(row, i => i.text === "A doubt" && i.visible)[0]
            verify(Math.abs((word.y + word.height / 2) - (subject.y + subject.height / 2)) < 3, "on the subject's line: " + word.y + " / " + subject.y)
            compare(row.height, rowItem(page, "Quote for the cooperative").height, "every row the same height")
            root.extra = []
            fakeWindow.compact = false
        }

        // Sent and not delivered (9 December 2026): its row says so, on a computer
        // and on a phone, and a click on those words opens the delivery report.
        function test_a_message_not_delivered_says_so() {
            const page = made()
            pickView(page, "sent")
            tryVerify(() => rowItem(page, "Sent to Paul") !== null)
            const row = rowItem(page, "Sent to Paul")
            const word = find(row, "rowWord")
            verify(word && word.visible, "its word shown")
            compare(word.text, "mail-undelivered")
            verify(rowItem(page, "Sent to Iris") === null || find(rowItem(page, "Sent to Iris"), "rowWord").text !== "mail-undelivered", "a message delivered: no mark")
            fakeWindow.things = []
            mouseClick(word, 2, word.height / 2)
            compare(fakeWindow.things.length, 1, "the report opened")
            compare(fakeWindow.things[0].kind, "mail")
            compare(fakeWindow.things[0].uri, "mid:dsn-6@mx.example.net")
            // Anywhere else on the row: the message, whose reading pane says it too, the report one tap away.
            const before = mock.reading
            mock.reading = JSON.stringify({ subject: "Sent to Paul", from_name: "Noa", from_address: "noa@work.example.org", to: ["Paul"], cc: [], others: false, text: "Hello", html: null, attachments: [], uri: "mid:m6@example.org", flagged: false, undelivered: "mid:dsn-6@mx.example.net" })
            mouseClick(row, 120, row.height / 2)
            tryVerify(() => { const mark = find(page, "readerUndelivered"); return mark !== null && mark.visible })
            mouseClick(find(page, "readerUndeliveredOpen"))
            compare(fakeWindow.things.length, 2, "the report opened from the message")
            compare(fakeWindow.things[1].uri, "mid:dsn-6@mx.example.net")
            page.back()
            mock.reading = before
            fakeWindow.compact = true
            const phone = made()
            phone.width = 412
            phone.height = 891
            pickView(phone, "sent")
            tryVerify(() => rowItem(phone, "Sent to Paul") !== null)
            const phoneWord = find(rowItem(phone, "Sent to Paul"), "phoneRowWord")
            verify(phoneWord.visible)
            compare(phoneWord.text, "mail-undelivered")
            mouseClick(phoneWord, 2, phoneWord.height / 2)
            compare(fakeWindow.things.length, 3, "on a phone too")
            compare(fakeWindow.things[2].uri, "mid:dsn-6@mx.example.net")
            pickView(phone, "all")
            fakeWindow.compact = false
        }

        // The view chooser (9 December 2026): the title a menu of
        // the same choices as the computer's column, in its order; an address
        // opens its inbox; on a phone, a back arrow to the list of views and
        // "All folders…" last; on a computer, no back arrow.
        function test_the_title_chooses_what_the_list_shows() {
            const computer = made()
            verify(!find(computer, "mailViewsBack").visible)
            verify(!find(computer, "mailTitleButton").visible, "a computer: the tree beside chooses, no title")
            compare(computer.viewLines.map(l => l.kind), ["all", "address", "address", "threads"])
            // The ticks follow the view chosen (review of 10 December, F10): one address ticked
            // at a time, "All addresses" ticked again once chosen.
            const ticked = () => computer.viewLines.filter(l => l.kind !== "threads" && computer.viewChosen(l)).map(l => l.kind + ":" + (l.id || ""))
            compare(ticked(), ["all:"])
            mock.openedFolders = []
            computer.chooseView(computer.viewLines.find(l => l.kind === "address" && l.id === "work"))
            compare(mock.openedFolders, ["work/INBOX"])
            verify(!computer.boxShown && computer.account === "work")
            compare(ticked(), ["address:work"], "the address chosen alone")
            computer.chooseView(computer.viewLines[0])
            tryVerify(() => computer.boxShown)
            compare(ticked(), ["all:"], "All addresses ticked again")
            computer.chooseView(computer.viewLines[0])
            compare(ticked(), ["all:"], "chosen twice: still ticked")
            // On a phone the window's bar says where you are and opens the folders' sheet: no
            // title line, no arrow up to a page of views; « Tous les dossiers… » opens the sheet;
            // Back from the list leaves Mail (gui-redesign mockup 18).
            fakeWindow.compact = true
            const phone = made()
            phone.width = 412
            phone.height = 891
            verify(!find(phone, "mailTitleButton").visible && !find(phone, "mailViewsBack").visible)
            compare(phone.viewLines[phone.viewLines.length - 2].kind, "folders")
            verify(!phone.canGoBack, "the list: Back leaves Mail for the Porch")
            phone.chooseView(phone.viewLines[phone.viewLines.length - 2])
            tryVerify(() => phone.barTree.opened, 2000, "the folders' sheet")
            phone.barTree.fold()
            fakeWindow.compact = false
        }

        // The addresses' colours, measured (review of 10 December, F12): each
        // accent 3:1 at least against the page, the hover and the chosen row;
        // the text 10:1 on a light tint, 4.5:1 on a dark one; the first six
        // accents ΔE2000 7 apart at least for normal vision and under each
        // colour blindness (Machado, Oliveira and Fernandes 2009, severity 1).
        function test_the_addresses_colours_stay_apart() {
            const lin = c => c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)
            const rgb = c => [lin(c.r), lin(c.g), lin(c.b)]
            const lum = c => { const [r, g, b] = rgb(c); return 0.2126 * r + 0.7152 * g + 0.0722 * b }
            const ratio = (a, b) => { const [x, y] = [lum(Qt.color(a)), lum(Qt.color(b))].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05) }
            const visions = {
                normal: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
                deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
                protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
                tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]
            }
            const lab = (c, m) => {
                const l = rgb(Qt.color(c))
                const [r, g, b] = m.map(row => Math.min(Math.max(row[0] * l[0] + row[1] * l[1] + row[2] * l[2], 0), 1))
                const f = t => t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116
                const [x, y, z] = [(0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883].map(f)
                return [116 * y - 16, 500 * (x - y), 200 * (y - z)]
            }
            const rad = d => d * Math.PI / 180
            const deg = r => (r * 180 / Math.PI + 360) % 360
            const de2000 = (one, two) => {
                const l1 = one[0], a1 = one[1], b1 = one[2], l2 = two[0], a2 = two[1], b2 = two[2]
                const cb = (Math.hypot(a1, b1) + Math.hypot(a2, b2)) / 2
                const g = 0.5 * (1 - Math.sqrt(Math.pow(cb, 7) / (Math.pow(cb, 7) + Math.pow(25, 7))))
                const [p1, p2] = [(1 + g) * a1, (1 + g) * a2]
                const [c1, c2] = [Math.hypot(p1, b1), Math.hypot(p2, b2)]
                const [h1, h2] = [deg(Math.atan2(b1, p1)), deg(Math.atan2(b2, p2))]
                const dh = c1 * c2 === 0 ? 0 : Math.abs(h2 - h1) <= 180 ? h2 - h1 : h2 - h1 > 180 ? h2 - h1 - 360 : h2 - h1 + 360
                const dL = l2 - l1, dC = c2 - c1, dH = 2 * Math.sqrt(c1 * c2) * Math.sin(rad(dh / 2))
                const lb = (l1 + l2) / 2, cbp = (c1 + c2) / 2
                const hb = c1 * c2 === 0 ? h1 + h2 : Math.abs(h1 - h2) <= 180 ? (h1 + h2) / 2 : h1 + h2 < 360 ? (h1 + h2 + 360) / 2 : (h1 + h2 - 360) / 2
                const t = 1 - 0.17 * Math.cos(rad(hb - 30)) + 0.24 * Math.cos(rad(2 * hb)) + 0.32 * Math.cos(rad(3 * hb + 6)) - 0.2 * Math.cos(rad(4 * hb - 63))
                const rc = 2 * Math.sqrt(Math.pow(cbp, 7) / (Math.pow(cbp, 7) + Math.pow(25, 7)))
                const rt = -Math.sin(rad(2 * 30 * Math.exp(-Math.pow((hb - 275) / 25, 2)))) * rc
                const sl = 1 + 0.015 * Math.pow(lb - 50, 2) / Math.sqrt(20 + Math.pow(lb - 50, 2)), sc = 1 + 0.045 * cbp, sh = 1 + 0.015 * cbp * t
                return Math.sqrt(Math.pow(dL / sl, 2) + Math.pow(dC / sc, 2) + Math.pow(dH / sh, 2) + rt * (dC / sc) * (dH / sh))
            }
            // The formula itself, against Sharma, Wu and Dalal's published pair 1.
            fuzzyCompare(de2000([50, 2.6772, -79.7751], [50, 0, -82.7485]), 2.0425, 0.0001)
            const was = testTheme.dark
            for (const dark of [false, true]) {
                testTheme.dark = dark
                const theme = dark ? "dark" : "light"
                testTheme.accents.forEach((a, i) => {
                    for (const under of [testTheme.background, testTheme.surface, testTheme.hover, testTheme.chosenTint])
                        verify(ratio(a, under) >= 3, theme + " accent " + i + " on " + under + ": " + ratio(a, under).toFixed(2))
                })
                testTheme.tints.forEach((t, i) => verify(ratio(testTheme.text, t) >= (dark ? 4.5 : 10), theme + " text on tint " + i + ": " + ratio(testTheme.text, t).toFixed(2)))
                for (const name in visions) {
                    const labs = testTheme.accents.slice(0, 6).map(a => lab(a, visions[name]))
                    for (let i = 0; i < 6; ++i)
                        for (let j = i + 1; j < 6; ++j)
                            verify(de2000(labs[i], labs[j]) >= 7, theme + ", " + name + ": accents " + i + " and " + j + " " + de2000(labs[i], labs[j]).toFixed(1))
                }
            }
            testTheme.dark = was
        }

        // Mail out of sight asks nothing; back in sight, it asks again.
        function test_a_hidden_page_asks_nothing() {
            const page = made()
            const before = mock.mailboxAsked.length
            page.visible = false
            compare(mock.mailboxAsked[mock.mailboxAsked.length - 1], "")
            page.visible = true
            compare(mock.mailboxAsked.length, before + 2)
            compare(lastAsk().chip, "all")
        }

        // Every control Mail, its list made shows says what it is to a screen reader (NameCheck.qml;
        // accessibility pass 1, December 2026).
        function test_every_control_named() {
            const page = made()
            tryVerify(() => rowItem(page, "On both lists") !== null)
            compare(names.unnamed(page), [])
        }
    }

    NameCheck {
        id: names
    }
}
