// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Links that open a message (the unified mailbox's part 0), on a stand-in
// for Sioul: Mail made by the very link that opens it keeps the message open
// when its addresses arrive, at a computer's size and a phone's (MailPage.qml);
// a message that does not read here says so in the reader's place (Reader.qml);
// a note's `mid:` link however spelled asks Rust what it leads to
// (NotesPage.qml, `linkTarget`); a money row opening its message is tested in tst_moneymail.qml;
// the reader's acts each in one place, on a computer and a phone, and every
// act it offered before 13 December 2026 still there (Reader.qml, docs/client.md,
// "A message's menus").
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck
import "cardunity.js" as CardUnity

Item {
    id: root

    width: 1100
    height: 800

    // Where the pictures of the Notes page without its folder go; none when empty
    // (a change of your own, not to commit).
    readonly property string pictures: ""

    Theme {
        id: testTheme
    }

    // Made up: no real address, no real message.
    readonly property string messageKey: "/stand-in/mail/alice/cur/1777000000.U1-1.sioul:2,S"
    readonly property string accountsJson: JSON.stringify([{ id: "alice", label: "alice@example.org", resting: false, folders: [{ name: "INBOX", display: "Inbox", role: "inbox" }] }])
    // Two more messages of the inbox, made up: the one open when Mail was let go, and the one asked after.
    readonly property string keptKey: "/stand-in/mail/alice/cur/1777000002.U1-2.sioul:2,S"
    readonly property string askedKey: "/stand-in/mail/alice/cur/1777000003.U1-3.sioul:2,S"

    // A folder's rows as `view::folder` gives them, by their files.
    function folderOf(keys) {
        return JSON.stringify({ items: keys.map((k, i) => ({ key: k, uri: "mid:f" + i + "@example.org", who: "Ben", address: "ben@example.org", subject: "Message " + i, date: "09:00", unread: false, read: true, flagged: false, answered: false, attachments: false, trust_level: "verified", trust: "", checks: "", server: false })), title: "Inbox", sentence: "", role: "inbox", more: false })
    }
    // The mailbox's first page as `mailbox_page` gives it, by the rows' files.
    function boxOf(keys) {
        mock.mailboxPage(JSON.stringify({ start: 0, more: false, rows: keys.map((k, i) => ({ key: k, account: "alice", folder: "INBOX", uri: "mid:b" + i + "@example.org", who: "Ben", address: "ben@example.org", subject: "Message " + i, day: "today", time: "09:00" })), addresses: [], hidden: [], sentence: "", chip: "all", prefix: "" }))
    }

    QtObject {
        id: mock

        // The notes folder as the backend says it (FolderNeeded.qml); "" not known yet.
        property string notesFolder: ""

        property string status: ""
        property string mailAccounts: ""
        property string mailFolder: ""
        property string drafts: "[]"
        property string mailSearch: ""
        property bool realtime: false
        // What a message reads as: "" for one that is not here.
        property string reading: JSON.stringify({ subject: "The plan", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hello", attachments: [], uri: "mid:plan@example.org", flagged: false })
        property var openedFolders: []

        signal messageRead(string key, string reading, string invitation)

        function text(key) {
            return key
        }
        // A count's words, as the backend's (the message's first ties say « and 2 others »).
        function textCounted(key, n) { return key + ":" + n }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        // The mailbox (part 4): what it was asked.
        signal mailboxPage(string text)
        function bringFolders() {
        }
        property var mailboxAsked: []
        function openMailbox(ask) {
            mock.mailboxAsked = mock.mailboxAsked.concat([ask])
        }
        function mailboxView() {
            return "{}"
        }
        function openFolder(account, folder, all, query) {
            mock.openedFolders = mock.openedFolders.concat([account + "/" + folder])
        }
        function readMessage(key) {
            Qt.callLater(() => mock.messageRead(key, mock.reading, ""))
        }
        // What the reader asked of Rust, in order: [key, action] for an act, [account, name, create, key] for a folder.
        property var acted: []
        property var folders: []
        function act(key, action, target) {
            mock.acted = mock.acted.concat([[key, action]])
        }
        function actMany(keys, action) {
            mock.acted = mock.acted.concat([[keys, action]])
        }
        function forgedFolder(account, name, create, key) {
            mock.folders = mock.folders.concat([[account, name, create, key]])
        }
        function clearMailSearch() {
        }
        function siteForSender(address) {
            return "null"
        }
        // Sioul's acts off the window's thread: none, unless a test sets what hears them.
        property var actOff: undefined
        signal actedOff(string token, string answer)
        signal contactsChanged()
        // A message opened, marked read by the mail acts' worker (`opened`), answered by `messageOpened`.
        signal messageOpened(string key, bool hereOnly)
        property var openedKeys: []
        function opened(key) {
            mock.openedKeys = mock.openedKeys.concat([key])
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
            return JSON.stringify([{ uri: "mid:abc@example.org", kind: "mail", key: root.messageKey, title: "The plan" }])
        }
        // As Rust answers it (`links::World::link_target`): the address made canonical, then the tie or the thing.
        function linkTarget(source, href) {
            const bare = decodeURIComponent(href.trim().replace(/^mid:/, "")).replace(/^</, "").replace(/>$/, "")
            return bare === "abc@example.org" ? JSON.stringify({ uri: "mid:abc@example.org", kind: "mail", key: root.messageKey, title: "The plan" }) : "null"
        }
        // Add…'s entries for a message (`work::add_offers`), as sioul_core::adding gives
        // them for a sender not in your contacts with an attachment; the words made up.
        readonly property var mailOffers: ["task", "event", "letter", "note", "contact", "person", "client", "project", "paper", "contract", "movement", "budget", "invoice", "supply", "bookmark", "site"]
        function addOffers(source) {
            return JSON.parse(source).kind === "mail" ? JSON.stringify(mock.mailOffers.map(k => ({ kind: k, uses: "title", words: "add-" + k }))) : "[]"
        }
        // Whether a rule can start from the message (`wiring::offered`).
        property bool ruleWanted: true
        // Whether a project says who helps with it (`handover::known`).
        function helperKnown() { return mock.ruleWanted }
        function ruleOffered(key) {
            return mock.ruleWanted
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property var cardRef: null
        property var opened: []
        // Where a message the opener brought returns (main.qml's `mailFrom`, `mailBack`).
        property var mailFrom: null
        function openedByHand() {
        }
        function mailBack() {
        }

        function openThing(item) {
            fakeWindow.opened = fakeWindow.opened.concat([item])
        }
        function compose(kind, key) {
        }
        // What "Link to…" asked: the thing, and the kind it was narrowed to (none: every kind).
        property var linked: []
        function linkFrom(source, kind) {
            fakeWindow.linked = fakeWindow.linked.concat([{ source: source, kind: kind }])
        }
        function openDraft(id) {
        }
        function openTask(key) {
        }
        // What "For future mail like this one…" asked: the message's file.
        property var rules: []
        function ruleFromMail(key) {
            fakeWindow.rules = fakeWindow.rules.concat([key])
        }
        function addLinked(kind, source) {
        }
        function openContact(key) {
        }
        function openPersonSheet(key, addresses) {
        }
    }

    Component {
        id: mailComponent

        MailPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    Component {
        id: readerComponent

        Reader {
            width: 600
            height: 600
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    Component {
        id: notesComponent

        NotesPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    // A screen of a given width, for a page made in it.
    Component {
        id: folderHolder

        Item {}
    }

    TestCase {
        name: "MailOpen"
        when: windowShown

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
            if (item.contentItem && item.contentItem !== item) {
                const inside = find(item.contentItem, name)
                if (inside)
                    return inside
            }
            return null
        }

        function all(item, test, found) {
            found = found || []
            if (!item)
                return found
            if (test(item) && found.indexOf(item) < 0)
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, found)
            if (item.contentItem && item.contentItem !== item && kids.indexOf(item.contentItem) < 0)
                all(item.contentItem, test, found)
            return found
        }

        // Every entry of the open menu holding `name`, by its act, in its order; the menu closed after.
        function menuActs(name) {
            let first = null
            tryVerify(() => {
                first = all(root.Overlay.overlay, i => i.objectName === name && i.visible && i.triggered !== undefined)[0] || null
                return first !== null
            }, 3000, name + ", in a menu open")
            const menu = first.menu
            const acts = []
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (item && item.visible && item.triggered !== undefined)
                    acts.push(item.objectName)
            }
            menu.close()
            tryVerify(() => !menu.visible)
            return acts
        }

        // A reader's acts, by their names, in each of its places: the row's buttons shown,
        // its ⋮ opened, its Add… opened (from the row, or from ⋮ where it folded), its foot.
        function readerActs(shown) {
            const row = find(shown, "readerActions")
            const out = { row: all(row, i => i.visible && /^act:/.test(i.objectName)).map(i => i.objectName) }
            find(shown, "readerMore").clicked()
            out.more = menuActs("act:source")
            find(row, "act:add").clicked()
            out.add = menuActs("add:task")
            out.foot = all(find(shown, "readerFoot"), i => i.visible && /^act:/.test(i.objectName)).map(i => i.objectName)
            // The links toolbar at the card's bottom (the light cards): Add…, Link to…, and Delete as Trash.
            out.toolbar = [["thingAdd", "act:add"], ["thingLink", "act:link"], ["thingDelete", "act:trash"]].filter(p => {
                const button = find(shown, p[0])
                return button !== null && button.visible
            }).map(p => p[1])
            out.standing = standingMenu(shown).items.map(i => i.objectName)
            return out
        }

        // The card's control of legitimate, usurped or spam opened: its three entries and its sentence.
        function standingMenu(shown) {
            // The card's control is the full head's « État » (the cards' design, 16 December 2026).
            shown.fullHead = true
            const control = find(shown, "readerStanding")
            if (control === null || !control.visible)
                return { items: [], note: "" }
            control.clicked()
            let items = []
            tryVerify(() => (items = all(root.Overlay.overlay, i => /^standing:/.test(i.objectName) && i.visible)).length === 3)
            const note = all(root.Overlay.overlay, i => i.objectName === "standingNote" && i.visible)[0]
            const out = { items: items, note: note && note.visible ? note.text : "", menu: items[0].menu }
            return out
        }

        function closeMenu(menu) {
            if (menu.visible)
                menu.close()
            tryVerify(() => !menu.visible)
        }

        // A message's state as Rust says it (`view::StandingView`).
        function standing(now, by, acts, folder) {
            return { now: now, by: by, acts: acts, note: "", account: "alice", folder: folder, choices: [["INBOX.Club", "Club"]], suggested: "Usurpations" }
        }

        // What ⋮ may hold: what acts on the message itself, the row's own acts folded into it
        // on a phone, mail like it to come; never something new made of it, Add…'s alone.
        readonly property var moreMay: ["act:state-legitimate", "act:state-usurped", "act:state-spam", "act:reply", "act:reply-all", "act:forward", "act:forward-helper", "act:add", "act:link", "act:archive", "act:trash", "act:junk", "act:unsubscribe",
            "act:read", "act:flag", "act:move", "act:rule", "act:contact", "act:sheet", "act:source"]

        // Each act in one place: ⋮ acts on the message, Add… makes something new, nothing
        // named twice across the row, ⋮, Add… and the foot; every entry named by its act.
        function checkOnce(acts, said) {
            const every = acts.row.concat(acts.more, acts.add, acts.foot, acts.toolbar || [])
            for (const name of every)
                verify(/^(act|add):/.test(name), said + ": an entry not named by its act: '" + name + "'")
            for (const name of acts.more)
                verify(moreMay.indexOf(name) >= 0, said + ": ⋮ holds " + name)
            for (const name of acts.add)
                verify(/^add:/.test(name), said + ": Add… holds " + name)
            const seen = {}
            for (const name of every) {
                verify(seen[name] === undefined, said + ": " + name + " in two places: " + JSON.stringify(acts))
                seen[name] = true
            }
            return every
        }

        // The Reader shown in a page: the item with the reader's own `showing`.
        function reader(item) {
            if (!item)
                return null
            if (item.showing !== undefined && item.key !== undefined && item.reading !== undefined)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = reader(kids[i])
                if (found)
                    return found
            }
            return null
        }

        function init() {
            mock.mailAccounts = ""
            mock.mailFolder = ""
            mock.openedFolders = []
            mock.mailboxAsked = []
            mock.reading = JSON.stringify({ subject: "The plan", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hello", attachments: [], uri: "mid:plan@example.org", flagged: false })
            fakeWindow.opened = []
            fakeWindow.compact = false
            fakeWindow.rules = []
            mock.ruleWanted = true
        }

        // Mail made by the link that opens a message: its addresses arrive a
        // moment later, and the message stays open, the mailbox beside it, on
        // a computer (part 4) and a phone (part 5).
        function linked(compact) {
            fakeWindow.compact = compact
            const page = createTemporaryObject(mailComponent, root)
            page.openMessage(root.messageKey)
            mock.mailAccounts = root.accountsJson
            tryCompare(page, "boxShown", true)
            compare(mock.openedFolders, [], "no folder")
            compare(JSON.parse(mock.mailboxAsked[0]).chip, "all", "the mailbox, asked")
            compare(page.openKey, root.messageKey, "the message asked stays open")
            tryVerify(() => reader(page) !== null && reader(page).reading !== null)
            verify(reader(page).visible, "its reader shows")
        }

        // The message's card on the cards' one geometry (card-unity, cardunity.js), in its page, at a
        // phone's 412 points and a computer's 1280: the card reaches the page's top, right and bottom
        // (a phone's, its left too), no page margin around it; its bar from its top, its text
        // `cardPadding` from each side, its links' bar edge to edge at its very bottom.
        function test_the_message_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412, height: 891 }, { tag: "computer", width: 1280, height: 900 }]
        }
        function test_the_message_holds_the_one_geometry(data) {
            const phone = data.width < 600
            fakeWindow.compact = phone
            testTheme.compact = phone
            try {
                const holder = createTemporaryObject(folderHolder, root, { width: data.width, height: data.height })
                const page = createTemporaryObject(mailComponent, holder)
                page.openMessage(root.messageKey)
                mock.mailAccounts = root.accountsJson
                tryVerify(() => reader(page) !== null && reader(page).reading !== null && reader(page).visible)
                const card = reader(page)
                waitForRendering(page)
                // All of design §4.1 (review 39 R39-6): on the frame since card-unity step 9, its parts the frame's.
                const found = CardUnity.problems(card, { bar: find(card, "readerTop"), line: find(card, "readerBarLine"), title: card.titleItem, body: card.bodyItem, toolbar: find(card, "thingActions"), close: card.barItem.closeItem, scroll: card.scrollItem, within: true }, testTheme)
                if (!(card instanceof CardFrame))
                    found.push("not on CardFrame")
                // One way back: its ✕ at the top right on a computer, none beside the window's « ‹ » on a phone.
                found.push(...CardCheck.problems(card, { windowBack: phone }))
                // Its subject in the cards' one title (card-unity: 20 points before).
                if (!(find(card, "readerSubject") instanceof CardTitle) || find(card, "readerSubject").font.pixelSize !== 19)
                    found.push("subject not the cards' title")
                // Its bar the cards' one (card-unity step 9, first part): the type's mark, ✕ last.
                if (!(find(card, "readerTop") instanceof CardBar))
                    found.push("bar not the cards' bar")
                // Its place in the page: no margin around it.
                const at = card.mapToItem(holder, 0, 0)
                if (Math.abs(at.y) > 0.5)
                    found.push("card y = " + at.y + ", not 0")
                if (Math.abs(at.x + card.width - data.width) > 0.5)
                    found.push("card right = " + (at.x + card.width) + ", not " + data.width)
                if (Math.abs(at.y + card.height - data.height) > 0.5)
                    found.push("card bottom = " + (at.y + card.height) + ", not " + data.height)
                if (phone && Math.abs(at.x) > 0.5)
                    found.push("card x = " + at.x + ", not 0")
                compare(CardUnity.verdict("message, " + data.width, found, false), "")
            } finally {
                fakeWindow.compact = false
                testTheme.compact = false
            }
        }

        function test_mail_made_by_a_link_keeps_the_message_on_a_computer() {
            linked(false)
        }

        function test_mail_made_by_a_link_keeps_the_message_on_a_phone() {
            linked(true)
        }

        // Without a link, Mail opens on the mailbox, on a computer and on a
        // phone (decisions 8 and 9; the phone's, part 5); nothing open.
        function test_mail_alone_opens_the_mailbox() {
            const page = createTemporaryObject(mailComponent, root)
            mock.mailAccounts = root.accountsJson
            tryCompare(page, "boxShown", true)
            compare(page.openKey, "")
            fakeWindow.compact = true
            const phone = createTemporaryObject(mailComponent, root)
            mock.mailAccounts = ""
            mock.mailAccounts = root.accountsJson
            tryCompare(phone, "boxShown", true)
            compare([phone.account, phone.openKey], ["", ""])
        }

        // Let go after a while unseen (PageKeeper.qml), Mail made again opens the folder it showed,
        // never the mailbox over it, and the mailbox or the drafts as they were.
        function test_mail_made_again_shows_what_it_showed() {
            const first = createTemporaryObject(mailComponent, root)
            mock.mailAccounts = root.accountsJson
            tryCompare(first, "boxShown", true)
            const shownBy = state => [state.account, state.folder, state.drafts, state.open, state.link]
            compare(shownBy(first.keptState()), ["", "", false, "", ""], "the mailbox")
            first.openFolder("alice", "INBOX")
            const state = first.keptState()
            compare(shownBy(state), ["alice", "INBOX", false, "", ""], "a folder")
            mock.openedFolders = []
            mock.mailAccounts = ""
            const again = createTemporaryObject(mailComponent, root)
            again.restoreState(state)
            compare([again.account, again.folder, again.boxShown], ["alice", "INBOX", false], "its folder")
            compare(mock.openedFolders, ["alice/INBOX"], "asked of Rust")
            mock.mailAccounts = root.accountsJson
            wait(50)
            verify(!again.boxShown, "the addresses come: the folder stays")
            const drafts = createTemporaryObject(mailComponent, root)
            drafts.restoreState({ account: "", folder: "", drafts: true, open: "" })
            verify(drafts.draftsShown && !drafts.boxShown, "the drafts")
        }

        // The message open in a folder when Mail was let go opens again once the folder's rows come.
        function test_the_message_open_comes_back_once_its_folder_is_read() {
            mock.mailFolder = ""
            mock.mailAccounts = root.accountsJson
            const first = createTemporaryObject(mailComponent, root)
            tryCompare(first, "boxShown", true)
            first.openFolder("alice", "INBOX")
            mock.mailFolder = root.folderOf([root.askedKey, root.keptKey])
            first.clickRow(1, root.keptKey, 0)
            compare(first.openKey, root.keptKey, "opened from the list")
            const state = first.keptState()
            compare(state.open, root.keptKey, "kept as Mail goes")
            first.destroy()
            mock.mailFolder = ""
            const again = createTemporaryObject(mailComponent, root)
            again.restoreState(state)
            compare([again.keptOpen, again.openKey], [root.keptKey, ""], "waits for its folder's rows")
            mock.mailFolder = root.folderOf([root.askedKey, root.keptKey])
            tryCompare(again, "openKey", root.keptKey)
            compare(again.keptOpen, "", "given back once")
            mock.mailFolder = ""
        }

        // Mail made again by the very ask that needs it (a link, the window's opener, a
        // notification): what was asked wins over the message it had open, whichever comes first.
        function test_an_ask_after_mail_is_made_again_wins_over_what_it_showed() {
            mock.mailAccounts = ""
            const found = createTemporaryObject(mailComponent, root)
            found.restoreState({ account: "", folder: "", drafts: false, open: root.keptKey })
            compare(found.keptOpen, root.keptKey, "the mailbox's rows are not there yet")
            verify(!found.keepMade(), "nothing asked: nothing keeps Mail")
            found.openFound(1)
            compare(found.keptOpen, "", "the opener's ask clears it")
            verify(found.keepMade(), "the opener's answer comes to this page: Mail kept meanwhile")
            found.answered(1, { state: "here", file: root.askedKey, place: "", reused: false })
            compare(found.openKey, root.askedKey, "the message asked")
            verify(!found.keepMade(), "answered: nothing keeps Mail")
            mock.mailAccounts = root.accountsJson
            tryCompare(found, "boxShown", true)
            root.boxOf([root.keptKey, root.askedKey])
            compare(found.openKey, root.askedKey, "the rows come: the message asked stays")
            // New mail's notification of several messages: the mailbox at its top, nothing open.
            const top = createTemporaryObject(mailComponent, root)
            top.restoreState({ account: "", folder: "", drafts: false, open: root.keptKey })
            top.openBoxTop()
            compare(top.keptOpen, "", "the notification clears it")
            root.boxOf([root.keptKey, root.askedKey])
            wait(0)
            compare(top.openKey, "", "the mailbox's top, no message over it")
            // A link's message (`openMessage`), and a folder asked: the same.
            const link = createTemporaryObject(mailComponent, root)
            link.restoreState({ account: "", folder: "", drafts: false, open: root.keptKey })
            link.openMessage(root.askedKey)
            root.boxOf([root.keptKey, root.askedKey])
            compare(link.openKey, root.askedKey, "the link's message")
            const folder = createTemporaryObject(mailComponent, root)
            folder.restoreState({ account: "", folder: "", drafts: false, open: root.keptKey })
            folder.openFolder("alice", "INBOX")
            mock.mailFolder = root.folderOf([root.keptKey])
            compare(folder.openKey, "", "the folder asked, nothing open")
            mock.mailFolder = ""
        }

        // A message that does not read here: the reader says so in its place, never blank.
        function test_a_message_not_here_says_so() {
            mock.reading = ""
            const shown = createTemporaryObject(readerComponent, root)
            shown.key = root.messageKey
            tryCompare(shown, "opening", false)
            verify(shown.showing, "something shows")
            const said = find(shown, "readerNotHere")
            verify(said !== null && said.visible, "the sentence")
            compare(said.text, "reader-not-here")
            // Nothing to act on, no empty header card (review of 1017fa4, L6).
            verify(!find(shown, "readerActions").visible, "no action bar")
            verify(!find(shown, "readerHeader").visible, "no header card")
            mock.reading = JSON.stringify({ subject: "Back", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:b@example.org", flagged: false })
            shown.key = "/stand-in/mail/alice/cur/2"
            tryCompare(shown, "opening", false)
            verify(!find(shown, "readerNotHere").visible, "a message that reads: no sentence")
            verify(find(shown, "readerActions").visible && find(shown, "readerHeader").visible, "its actions and its header")
        }

        // The reader closes by its ✕ at its top right (CardClose.qml), beside the
        // message's actions; nothing to settle (Let in, Spam, Not spam), no foot, and
        // no line of words under the message: its text down to the bottom. A message
        // not here keeps its ✕, at the right still.
        // Forged mail: its banner before the text (who it claims to be, Block), and the card's
        // control says Usurped. Legitimate is "It is genuine"; Usurped with no folder chosen asks
        // for one in the card, and once it is set (the message read again with it: the words of 15
        // December 2026, the box did not update) the card closes, the move under way with Undo.
        function test_forged_mail_in_the_reader() {
            const banner = { title: "This message is not from Exemple.", text: "Its name says it is Exemple, but it comes from web.example.", claims: "Exemple", block: "@web.example" }
            const found = standing("usurped", "sioul", { legitimate: "genuine", usurped: "forged", spam: "spam" }, "")
            found.note = "standing-note-usurped-folder"
            mock.reading = JSON.stringify({ subject: "Votre compte", from_name: "Exemple", from_address: "a@web.example", to: [], others: false, text: "Hi", attachments: [], uri: "mid:f@web.example", flagged: false, forged: banner, standing: found })
            const shown = createTemporaryObject(readerComponent, root)
            let closed = 0
            shown.closeRequested.connect(() => closed++)
            shown.key = "/stand-in/mail/alice/cur/3"
            tryCompare(shown, "opening", false)
            verify(find(shown, "forgedBanner").visible, "the banner shows")
            verify(find(shown, "forgedBlock").visible, "Block stays in the banner")
            for (const gone of ["forgedGenuine", "forgedMove", "forgedChoose"])
                compare(find(shown, gone), null, gone + ": the card's control does it")
            const control = find(shown, "readerStanding")
            compare(control.text, "standing-usurped")
            compare(control.icon.name, "view-private", "the hat and glasses (16 December 2026)")
            let opened = standingMenu(shown)
            verify(opened.note.indexOf("standing-by-sioul") >= 0 && opened.note.indexOf("standing-note-usurped-folder") >= 0, opened.note)
            mock.acted = []
            mock.folders = []
            opened.items[1].triggered()
            closeMenu(opened.menu)
            compare(mock.acted, [], "no folder yet: nothing moves")
            verify(shown.askingFolder && find(shown, "usurpedFolder").visible, "the question, in the card")
            compare(closed, 0)
            find(shown, "usurpedUse").clicked()
            compare(mock.folders, [["alice", "INBOX.Club", false, "/stand-in/mail/alice/cur/3"]])
            // Rust reads it again with its folder: the question goes, the card closes on the move.
            found.folder = "INBOX.Club"
            mock.messageRead("/stand-in/mail/alice/cur/3", JSON.stringify({ subject: "Votre compte", from_name: "Exemple", from_address: "a@web.example", to: [], others: false, text: "Hi", attachments: [], uri: "mid:f@web.example", flagged: false, forged: banner, standing: found }), "")
            verify(!shown.askingFolder, "the box knows its folder")
            compare(closed, 1)
            // Legitimate: "It is genuine", of this copy.
            mock.reading = JSON.stringify({ subject: "Votre compte", from_name: "Exemple", from_address: "a@web.example", to: [], others: false, text: "Hi", attachments: [], uri: "mid:g@web.example", flagged: false, forged: banner, standing: found })
            shown.key = "/stand-in/mail/alice/cur/4"
            tryCompare(shown, "opening", false)
            verify(!find(shown, "usurpedFolder").visible, "a new message asks nothing")
            opened = standingMenu(shown)
            opened.items[0].triggered()
            compare(mock.acted, [["/stand-in/mail/alice/cur/4", "genuine"]])
            closeMenu(opened.menu)
            // Cancel: nothing chosen.
            const unfiled = standing("usurped", "sioul", { legitimate: "genuine", usurped: "forged", spam: "spam" }, "")
            mock.reading = JSON.stringify({ subject: "Lunch", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:l@example.org", flagged: false, standing: unfiled })
            shown.key = "/stand-in/mail/alice/cur/5"
            tryCompare(shown, "opening", false)
            verify(!find(shown, "forgedBanner").visible, "no banner on other mail")
            opened = standingMenu(shown)
            opened.items[1].triggered()
            closeMenu(opened.menu)
            verify(find(shown, "usurpedFolder").visible)
            find(shown, "usurpedCancel").clicked()
            verify(!find(shown, "usurpedFolder").visible)
        }

        // A forged message's link (review of dde0aba0, S8): the first press shows where it goes,
        // the second says it is a forged message's link, and only a third would open it;
        // another message's opens at its second press, nothing said.
        // I/O audit #9: a message opened is marked read off the window's thread (`opened`, no answer
        // to wait for); « read here only » comes by `messageOpened`, for this message alone.
        function test_a_message_opened_is_marked_off_the_window_s_thread() {
            mock.reading = JSON.stringify({ subject: "Rehearsal", from_name: "Choir", from_address: "choir@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:r@example.org", flagged: false })
            mock.openedKeys = []
            const shown = createTemporaryObject(readerComponent, root)
            shown.key = "/stand-in/mail/alice/cur/7"
            tryCompare(shown, "opening", false)
            compare(mock.openedKeys, ["/stand-in/mail/alice/cur/7"], "marked once it is read")
            verify(!shown.readHereOnly && !shown.unread, "nothing said before the answer")
            mock.messageOpened("/stand-in/mail/alice/cur/8", true)
            verify(!shown.readHereOnly, "another message's answer")
            mock.messageOpened("/stand-in/mail/alice/cur/7", true)
            verify(shown.readHereOnly && shown.unread, "read here only: said, and still unread elsewhere")
            // Review 97 R97-10: « Mark as unread » pressed before the opening's answer: the late answer changes nothing.
            shown.key = ""
            shown.key = "/stand-in/mail/alice/cur/9"
            tryCompare(shown, "opening", false)
            shown.act("unread")
            verify(shown.unread)
            mock.messageOpened("/stand-in/mail/alice/cur/9", false)
            verify(shown.unread && !shown.readHereOnly, "marked unread here: the late answer leaves it so")
        }

        function test_a_forged_message_s_link_asks_first() {
            const banner = { title: "This message borrows the name Exemple.", text: "", claims: "Exemple", block: "", account: "alice", folder: "", choices: [], suggested: "Forged" }
            mock.reading = JSON.stringify({ subject: "Votre compte", from_name: "Exemple", from_address: "a@web.example", to: [], others: false, text: "Hi", attachments: [], uri: "mid:link@web.example", flagged: false, forged: banner })
            const shown = createTemporaryObject(readerComponent, root)
            shown.key = "/stand-in/mail/alice/cur/6"
            tryCompare(shown, "opening", false)
            const link = "https://login.web.example/renew"
            shown.follow(link)
            compare(shown.hoveredLink, link, "its address shown first")
            compare(shown.linkWarned, "", "nothing opened yet")
            shown.follow(link)
            compare(shown.linkWarned, link, "said where it really goes before it opens")
            verify(find(shown, "readerLinkForged").visible, "the warning under the message")
            compare(find(shown, "readerLinkForged").text, "forged-link:login.web.example")
            // Another message: no warning, the second press is the one that opens.
            mock.reading = JSON.stringify({ subject: "Lunch", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:plain@example.org", flagged: false })
            shown.key = "/stand-in/mail/alice/cur/7"
            tryCompare(shown, "opening", false)
            compare(shown.linkWarned, "", "forgotten with the message")
            verify(!find(shown, "readerLinkForged").visible)
        }

        function test_the_reader_closes_by_its_cross() {
            mock.reading = JSON.stringify({ subject: "Back", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:b@example.org", flagged: false })
            const shown = createTemporaryObject(readerComponent, root)
            let closed = 0
            shown.closeRequested.connect(() => closed++)
            shown.key = "/stand-in/mail/alice/cur/2"
            tryCompare(shown, "opening", false)
            verify(find(shown, "readerActions").visible)
            verify(!find(shown, "readerFoot").visible, "nothing to settle: no foot")
            verify(!find(shown, "readerLinkLine").visible, "no line of words under it")
            const toolbar = find(shown, "thingActions")
            verify(toolbar.visible, "the links toolbar at its bottom")
            compare(CardCheck.problems(shown, { body: find(shown, "readerBody"), slack: 40 + toolbar.height }), [], "the message down to the toolbar")
            // Someone new to let in: the foot, without Close; spam is the card's control.
            shown.item = { spam: "probably", review: true, server: false }
            wait(10)
            verify(!find(shown, "readerFoot").visible, "no Spam or Not spam under the message")
            shown.item = { screener: true, address: "new@example.org", server: false }
            wait(10)
            verify(find(shown, "readerFoot").visible, "Let in under the message")
            compare(CardCheck.problems(shown), [])
            shown.item = null
            CardCheck.all(shown, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            compare(closed, 1, "the ✕ closes the reader")
            mock.reading = ""
            shown.key = root.messageKey
            tryCompare(shown, "opening", false)
            verify(!find(shown, "readerActions").visible)
            compare(CardCheck.problems(shown), [], "a message not here")
        }

        // The mail card's Link to… opens the picker on every kind, as every card's
        // does (`linkFrom` with the message and no kind): no short list of three kinds
        // first (11 December 2026: a message offered three kinds where every other card offered all).
        function test_the_reader_s_link_to_opens_the_picker_on_every_kind() {
            mock.reading = JSON.stringify({ subject: "Back", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:b@example.org", flagged: false })
            const shown = createTemporaryObject(readerComponent, root)
            shown.key = "/stand-in/mail/alice/cur/2"
            tryCompare(shown, "opening", false)
            const link = find(shown, "thingLink")
            verify(link !== null && link.visible, "the reader's Link to…, on the links toolbar")
            compare(find(shown, "thingDelete").text, "ui-delete", "Delete, out of the Trash")
            tryVerify(() => link.enabled, 5000, "enabled once the message has its address")
            fakeWindow.linked = []
            link.clicked()
            compare(fakeWindow.linked.length, 1, "the picker asked at once, no menu of kinds")
            compare(fakeWindow.linked[0].source.uri, "mid:b@example.org")
            compare(fakeWindow.linked[0].source.kind, "mail")
            verify(fakeWindow.linked[0].kind === undefined, "no kind: every kind")
        }

        // A message citing a project's conversation without being its: « Link to… » under it,
        // and every Link to… of the card, the toolbar's too, carries the project to open on
        // (`source.cites`, which main.qml's `linkFrom` opens the picker on).
        function test_a_message_citing_a_project_offers_to_link_it_there() {
            mock.reading = JSON.stringify({ subject: "Re: Quote", from_name: "Anna", from_address: "anna@lumen.example.net", to: [], others: false, text: "Hi", attachments: [], uri: "mid:a1@lumen.example.net", flagged: false })
            const shown = createTemporaryObject(readerComponent, root)
            shown.key = "/stand-in/mail/alice/cur/2"
            tryCompare(shown, "opening", false)
            const button = find(shown, "act:cites-link")
            verify(!button.visible, "none for a message that cites no project")
            compare(shown.source.cites, "")
            shown.item = { reasons: ["reason-cites-project"], cites_project: "lumen", cites_title: "Studio Lumen", server: false }
            tryVerify(() => button.visible, 2000, "Link to… under the message")
            verify(find(shown, "readerFoot").visible)
            compare(button.text, "ui-link-existing")
            fakeWindow.linked = []
            button.clicked()
            compare(fakeWindow.linked.length, 1)
            compare(fakeWindow.linked[0].source.cites, "Studio Lumen", "opened on the project it cites")
            const link = find(shown, "thingLink")
            tryVerify(() => link.enabled, 5000)
            link.clicked()
            compare(fakeWindow.linked[1].source.cites, "Studio Lumen", "the toolbar's Link to… too")
            compare(CardCheck.problems(shown), [])
        }

        // The Reader's Topic… ticks a topic given, never a guess said "maybe": a click on a
        // ticked topic takes it off (B81), so a guess ticked there would be taken off by the
        // click meant to give it (review of rules-crud, S3).
        function test_the_reader_ticks_no_guess() {
            const shown = createTemporaryObject(readerComponent, root)
            shown.item = { topic: "Impôts", topic_id: "tax", topic_why: "maybe" }
            compare(shown.sureTopic, "", "a guess is not ticked")
            shown.item = { topic: "Impôts", topic_id: "tax", topic_why: "yours" }
            compare(shown.sureTopic, "tax", "given by you: ticked")
            shown.item = { topic: "", topic_id: "", topic_why: "" }
            compare(shown.sureTopic, "")
            shown.item = null
            compare(shown.sureTopic, "")
        }

        // Every act the reader offered before 13 December 2026 (Reader.qml at 3ffa0737: its row,
        // its ⋮, its Add…), by its words then, and the act that does it now.
        readonly property var readerBefore: [
            ["Reply", "act:reply"], ["Reply all", "act:reply-all"], ["Forward", "act:forward"], ["Add…", "act:add"], ["Link to…", "act:link"],
            ["Archive", "act:archive"], ["Trash", "act:trash"], ["Junk", "standing:spam"], ["Unsubscribe", "act:unsubscribe"],
            ["Mark read", "act:read"], ["Flag", "act:flag"], ["Move to…", "act:move"],
            ["Keep as a contract…", "add:contract"], ["A payment…", "add:movement"], ["Add to contacts", "add:contact"],
            ["Make a task of mail like this…", "act:rule"], ["Make a rule from this…", "act:rule"], ["Add ▸ A rule for mail like this one", "act:rule"],
            ["How they reach you…", "act:sheet"], ["Show the source", "act:source"],
            ["Add ▸ A task", "add:task"], ["Add ▸ An event", "add:event"], ["Add ▸ A note", "add:note"], ["Add ▸ The attachment, as a paper", "add:paper"]
        ]

        function readerShown(width, reading) {
            mock.reading = JSON.stringify(Object.assign({ subject: "The plan", from_name: "Ana", from_address: "ana@example.org", to: ["noa@example.org", "lou@example.org"], others: true,
                text: "Hello", attachments: [], uri: "mid:plan@example.org", flagged: false, role: "inbox", block_address: "ana@example.org", sender_judgeable: true,
                standing: standing("legitimate", "nobody", { legitimate: "", usurped: "forged", spam: "spam" }, "Usurpations"),
                unsubscribe: { offered: true, label: "Unsubscribe", tip: "Leaves the list." } }, reading || {}))
            const shown = createTemporaryObject(readerComponent, root, { width: width })
            shown.key = root.messageKey
            tryCompare(shown, "opening", false)
            tryVerify(() => shown.reading !== null)
            return shown
        }

        // The message's card (the cards' design, 16 December 2026): its bar says its type; its
        // minimal head has neither « À », the category nor the state's control; one press on the
        // sender's line opens the full head (the address that received it, the category, the
        // state, the checks), closed again at the next message; the states first in ⋮; the site
        // a quiet link, never for a usurped message.
        // 16w: the same inner padding as the task's and the event's cards: the theme's one card
        // padding on the sides and at the foot, the top bar from the top, its buttons 4 points
        // nearer the edge as the task card's; each framed part inside with the same padding.
        function test_the_reader_s_padding_is_the_cards_one() {
            mock.reading = JSON.stringify({ subject: "Back", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [{ name: "a.pdf", size: 10, index: 0 }], uri: "mid:b@example.org", flagged: false })
            const shown = createTemporaryObject(readerComponent, root)
            shown.key = "/stand-in/mail/alice/cur/2"
            tryCompare(shown, "opening", false)
            const pad = testTheme.cardPadding
            // No padding of its own (card-unity step 2): its links' bar edge to edge, its parts `pad` in.
            compare([shown.leftPadding, shown.rightPadding, shown.bottomPadding, shown.topPadding], [0, 0, 0, 0])
            const top = find(shown, "readerTop")
            compare(top.mapToItem(shown, 0, 0).x, pad - testTheme.cardBarInset, "the bar's buttons where the task card's are")
            verify(top.height >= testTheme.cardBar)
            const column = find(shown, "readerHeader").parent
            compare(column.mapToItem(shown, 0, 0).x, pad, "the text where the task card's text is")
            compare(column.width, shown.width - 2 * pad)
            const links = find(shown, "thingActions")
            compare([links.mapToItem(shown, 0, 0).x, links.width], [0, shown.width], "its links' bar edge to edge")
        }

        // Reader.qml:1716 (a log of 24 December 2026): a message's HTML fitted its pictures to its
        // own width, which its pictures make: « Binding loop detected ». Fitted to the reading's
        // width, a picture wider than the card is as wide as the text, with no loop.
        function test_a_wide_picture_is_fitted_without_a_loop() {
            failOnWarning(/Binding loop/)
            const shown = readerShown(500, { html: { main: '<p>Hello</p><img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" width="3000" height="1500">' } })
            const html = find(shown, "readerHtml")
            tryVerify(() => html.visible && html.contentWidth > 0)
            // The frame's scrolling area (card-unity step 9), « readerBody » naming its Flickable.
            const body = shown.scrollItem
            verify(html.contentWidth > 0 && html.contentWidth <= html.width + 1 && html.width <= body.availableWidth + 1, "within the reading: " + [html.contentWidth, html.width, body.availableWidth].join(" "))
        }

        // 15cb: « Noir et blanc » in the Sites page's ⚙ shows a message's HTML in grey too; any
        // other choice leaves it as it is.
        function test_black_and_white_greys_a_message_s_html() {
            const before = mock.reading
            mock.reading = JSON.stringify({ subject: "Grey", from_name: "Ana", from_address: "ana@example.org", to: [], others: false, text: "Hi", attachments: [], uri: "mid:g@example.org", flagged: false, calmer_colours: "grey" })
            const shown = createTemporaryObject(readerComponent, root)
            verify(shown.blackAndWhite)
            const html = find(shown, "readerHtml")
            const seen = find(shown, "readerHtmlSeen")
            // Review 28 R28-12: never one layer as tall as the message, only the part on screen.
            verify(!html.layer.enabled, "no layer of the whole message")
            verify(seen.hideSource && seen.sourceItem === html)
            verify(seen.height <= find(shown, "readerBody").height, "the part on screen alone")
            mock.reading = JSON.stringify({ subject: "Grey", calmer_colours: "little" })
            verify(!shown.blackAndWhite && !seen.hideSource && seen.sourceItem === null)
            mock.reading = before
        }

        // Signed with a certificate: the shield says what proved the author, even when a check on
        // the way failed; the line in the full head, the certificate's details a press away.
        function test_a_message_signed_with_a_certificate() {
            const before = mock.reading
            const certificate = { fingerprint: "ab12", holder: "Ana <ana@example.org>", lines: ["Issued by Example Mail CA", "The authority checked: the address only"], kept: true }
            const shown = readerShown(900, { protection: { encrypted: false, line: "Signed by Ana <ana@example.org>", fine: true, security_key: false, author: true, author_by: "smime", certificates: [certificate] } })
            const shield = find(shown, "readerShield")
            compare([shield.origin, shield.said, shield.unconfirmed], ["author", "trust-origin-author-smime", ""])
            // The domain's check failed: said beside the good signature, which anyone may send again.
            const item = shown.item
            shown.item = Object.assign({}, item, { unconfirmed: "example.org" })
            compare([shield.origin, shield.unconfirmed], ["author", "example.org"])
            shown.item = item
            const details = find(shown, "readerCertificates")
            verify(!details.visible && !find(shown, "readerProtection").visible, "the full head's")
            find(shown, "readerHeadToggle").clicked()
            tryVerify(() => details.visible && find(shown, "readerProtection").visible)
            verify(!details.open, "folded until asked")
            details.want(true)
            tryVerify(() => all(details, i => i.text === "Issued by Example Mail CA" && i.visible).length === 1)
            const forget = find(details, "certificateForget")
            verify(forget.visible)
            // An OpenPGP key's says so, and shows no certificate.
            mock.reading = JSON.stringify(Object.assign(JSON.parse(mock.reading), { protection: { encrypted: false, line: "Signed by Ana", fine: true, security_key: false, author: true, author_by: "", certificates: [] } }))
            shown.key = ""
            shown.key = root.messageKey
            tryVerify(() => shield.said === "trust-origin-author")
            verify(!details.visible)
            mock.reading = before
        }

        function test_the_full_head_gives_each_check_its_line() {
            const before = mock.reading
            const shown = readerShown(900, { checks: "Checked by Sioul\nDKIM: pass (example.org)\nSPF: pass (example.org)" })
            const fold = find(shown, "reasonsFold")
            verify(!fold.visible, "the full head's")
            find(shown, "readerHeadToggle").clicked()
            tryVerify(() => fold.visible)
            shown.reasonsShown = true
            tryVerify(() => all(fold, i => i.text === "· DKIM: pass (example.org)" && i.visible).length === 1)
            for (const line of ["· Checked by Sioul", "· SPF: pass (example.org)"])
                compare(all(fold, i => i.text === line && i.visible).length, 1, line)
            mock.reading = before
        }

        function test_the_message_s_minimal_and_full_head() {
            const shown = readerShown(900, { received_at: "noa@work.example.org" })
            verify(find(shown, "cardType") !== null && find(shown, "cardType").visible)
            compare(find(shown, "cardTypeWord").text, "chain-kind-mail")
            verify(!shown.fullHead)
            for (const name of ["readerSecondLine", "readerTopic", "readerReceivedAt"])
                verify(!find(shown, name).visible, name + ": the full head's")
            find(shown, "readerHeadToggle").clicked()
            verify(shown.fullHead)
            tryVerify(() => find(shown, "readerReceivedAt").visible && find(shown, "readerTopic").visible)
            verify(find(shown, "readerStanding").visible, "« État » in the full head")
            shown.key = ""
            shown.key = root.messageKey
            verify(!shown.fullHead, "closed again at the next message")
            tryVerify(() => shown.reading !== null)
            find(shown, "readerMore").clicked()
            let first = null
            tryVerify(() => (first = all(root.Overlay.overlay, i => i.objectName === "act:state-legitimate" && i.visible)[0] || null) !== null)
            verify(first.checked, "the current state ticked")
            compare(first.menu.itemAt(0).objectName, "act:state-legitimate", "first in ⋮")
            closeMenu(first.menu)
            verify(!find(shown, "readerQuietLine").visible, "no site: no quiet line")
            const usurped = readerShown(900, { standing: standing("usurped", "sioul", { legitimate: "genuine", usurped: "", spam: "spam" }, "") })
            verify(!usurped.siteOffered && find(usurped, "readerSign").visible && find(usurped, "readerSign").kind === "usurped")
            verify(!find(usurped, "readerFace").visible, "its sign in the portrait's place")
        }

        // The reader's acts each in one place (13 December 2026, "the three dots menu has
        // redundant options with the 'Add...' menu"): ⋮ acts on the message (mark, flag, move,
        // its sender's contact and sheet, its source) and holds "For future mail like this
        // one…", the one door to a rule; Add… makes something new; every act it offered
        // before is still there; on a computer, and on a phone whose row folds into ⋮.
        // Regression (review of the light cards, 10): in the Trash the toolbar's Delete deletes
        // for good under the plain word. It says so now, as Trash's button did.
        function test_delete_says_for_good_in_the_trash() {
            const trash = readerShown(900, { role: "trash" })
            const remove = find(trash, "thingDelete")
            verify(remove !== null && remove.visible)
            compare(remove.text, "ui-delete-for-good")
            compare(remove.Accessible.name, "ui-delete-for-good")
        }

        function test_the_reader_s_acts_are_each_in_one_place_data() {
            return [{ tag: "computer", touch: false, width: 900 }, { tag: "phone", touch: true, width: 360 }]
        }
        function test_the_reader_s_acts_are_each_in_one_place(data) {
            testTheme.touch = data.touch
            try {
                mock.ruleWanted = true
                const shown = readerShown(data.width)
                const acts = readerActs(shown)
                const every = checkOnce(acts, data.tag)
                if (data.touch)
                    verify(acts.toolbar.indexOf("act:add") >= 0 && acts.row.length < 9, "a phone: Add… on the toolbar, part of the row folded into ⋮: " + JSON.stringify(acts))
                for (const was of readerBefore)
                    verify(every.concat(acts.standing).indexOf(was[1]) >= 0, data.tag + ": " + was[0] + " is still there, as " + was[1])
                // None of what Add… makes waits in ⋮ any more.
                for (const gone of ["act:contract", "act:payment", "act:add-contact", "act:task-like-this"])
                    verify(every.indexOf(gone) < 0, gone)
                // "For future mail like this one…": the rule's editor, filled from this message.
                fakeWindow.rules = []
                find(shown, "readerMore").clicked()
                let rule = null
                tryVerify(() => (rule = all(root.Overlay.overlay, i => i.objectName === "act:rule" && i.visible)[0] || null) !== null)
                compare(rule.text, "mail-rule-like-this")
                const menu = rule.menu
                rule.triggered()
                compare(fakeWindow.rules, [root.messageKey])
                if (menu.visible)
                    menu.close()
                tryVerify(() => !menu.visible)
            } finally {
                testTheme.touch = false
            }
        }

        // A sender who is a contact: « Contact card » in the row opens their card, Add… still offers a new contact
        // (a different act); a message no rule sees (held on the Porch): no door to a rule.
        function test_the_reader_s_known_sender_and_held_mail() {
            mock.ruleWanted = false
            const shown = readerShown(900, { sender_contact: "ana-card" })
            compare(shown.senderContact, "ana-card")
            const acts = readerActs(shown)
            const every = checkOnce(acts, "known sender")
            verify(acts.row.indexOf("act:contact") >= 0, "their card, in the row: " + acts.row)
            // Their card deleted, or its making taken back: looked for again.
            mock.actOff = (token, act, json) => mock.actedOff(token, JSON.stringify(act === "sender-card" && JSON.parse(json).email ? { key: "" } : {}))
            mock.contactsChanged()
            tryCompare(shown, "senderContact", "", 5000, "no card any more: the sheet is offered")
            // Changes that come together are looked up once; an address on two people's cards is
            // known, and the sheet chooses.
            let looks = 0
            mock.actOff = (token, act, json) => {
                if (act === "sender-card")
                    looks += 1
                mock.actedOff(token, JSON.stringify({ key: "", holders: [{ key: "a" }, { key: "b" }] }))
            }
            for (let i = 0; i < 3; i++)
                mock.contactsChanged()
            tryCompare(shown, "senderSeveral", true)
            compare(looks, 1)
            verify(shown.source.known, "Add… offers no one you have")
            mock.actOff = undefined
            verify(every.indexOf("act:rule") < 0, "no rule from mail no rule sees")
        }

        // Spam, usurped or legitimate (the words of 15 December 2026): one control on the card, three
        // exclusive entries, never a Junk, Spam, Not spam or "It is forged" button beside it.
        // From the Junk, Usurped hauls the message out; Legitimate is Not spam there.
        function test_the_reader_s_spam_is_one_of_three_states() {
            const junk = readerShown(900, { role: "junk", standing: standing("spam", "folder", { legitimate: "not-spam", usurped: "forged", spam: "" }, "INBOX.Usurpations") })
            const acts = readerActs(junk)
            checkOnce(acts, "in the Junk")
            compare(acts.foot, [], "no Spam or Not spam under the message")
            for (const gone of ["act:junk", "act:spam", "act:not-spam", "readerForged"])
                verify(acts.row.concat(acts.more).indexOf(gone) < 0, gone)
            compare(acts.standing, ["standing:legitimate", "standing:usurped", "standing:spam"])
            const control = find(junk, "readerStanding")
            compare(control.text, "standing-spam")
            compare(control.icon.name, "mail-mark-junk")
            let opened = standingMenu(junk)
            compare(opened.items.filter(i => i.checked).map(i => i.objectName), ["standing:spam"], "one state ticked")
            verify(opened.items[1].icon.name !== opened.items[2].icon.name, "usurped has an icon of its own")
            compare(opened.items[1].icon.name, "view-private")
            mock.acted = []
            let closed = 0
            junk.closeRequested.connect(() => closed++)
            opened.items[1].triggered()
            compare(mock.acted, [[root.messageKey, "forged"]], "out of the Junk into the folder for usurped mail")
            compare(closed, 1)
            closeMenu(opened.menu)
            // Spam again on spam in the Junk: nothing to do.
            const again = readerShown(900, { role: "junk", standing: standing("spam", "folder", { legitimate: "not-spam", usurped: "forged", spam: "" }, "INBOX.Usurpations") })
            mock.acted = []
            opened = standingMenu(again)
            opened.items[2].triggered()
            compare(mock.acted, [], "there already")
            closeMenu(opened.menu)
            // Legitimate on spam: Not spam, for every copy of a row.
            opened = standingMenu(again)
            opened.items[0].triggered()
            compare(mock.acted, [[root.messageKey, "not-spam"]])
            closeMenu(opened.menu)
        }

        // A note's link to a message, however spelled, opens the message's file.
        function test_a_note_s_mail_link_opens_its_message_however_spelled() {
            const page = createTemporaryObject(notesComponent, root)
            for (const href of ["mid:<abc@example.org>", "mid:abc@example.org", "mid:abc%40example.org"]) {
                fakeWindow.opened = []
                page.follow(href)
                compare(fakeWindow.opened.length, 1, href)
                compare(fakeWindow.opened[0].key, root.messageKey, href)
            }
        }

        // Without its notes folder (none set, or one that does not read), at a computer's
        // width and at a phone's: the folder asked for in the page's place (FolderNeeded.qml),
        // what it is or which one does not read, "Choose a folder…" within the screen, and
        // nothing of the page's own; chosen, the page back.
        function test_without_its_folder_it_asks_for_it_data() {
            return [
                { tag: "unset, computer", state: "unset", width: 1400, compact: false },
                { tag: "unset, phone", state: "unset", width: 412, compact: true },
                { tag: "unreadable, computer", state: "unreadable", width: 1400, compact: false },
                { tag: "unreadable, phone", state: "unreadable", width: 412, compact: true }
            ]
        }
        function test_without_its_folder_it_asks_for_it(data) {
            const all = (item, test, found) => {
                if (!item)
                    return found
                if (test(item))
                    found.push(item)
                const kids = item.children || []
                for (let i = 0; i < kids.length; ++i)
                    all(kids[i], test, found)
                if (item.contentItem && item.contentItem !== item && kids.indexOf(item.contentItem) < 0)
                    all(item.contentItem, test, found)
                return found
            }
            const within = (item, outer) => {
                for (let p = item; p; p = p.parent)
                    if (p === outer)
                        return true
                return false
            }
            mock.notesFolder = JSON.stringify(data.state === "unset" ? { state: "unset" } : { state: "unreadable", path: "/media/stand-in/Notes" })
            if (fakeWindow.compact !== undefined)
                fakeWindow.compact = data.compact
            testTheme.compact = data.compact
            const holder = createTemporaryObject(folderHolder, root, { width: data.width, height: 891 })
            const page = createTemporaryObject(notesComponent, holder)
            waitForRendering(page)
            const needed = all(page, i => i instanceof FolderNeeded, [])[0]
            verify(needed && needed.visible, "asked for in the page's place")
            const said = all(needed, i => i.objectName === "folderNeededSaid", [])[0]
            verify(said.visible && said.text !== "")
            if (data.state === "unreadable")
                verify(said.text.indexOf("/media/stand-in/Notes") >= 0, "the folder that does not read, by its path: " + said.text)
            else
                compare(said.text, mock.text("notes-folder-what-short"))
            const choose = all(needed, i => i.objectName === "folderNeededChoose", [])[0]
            verify(choose.visible, "Choose a folder…")
            const right = choose.mapToItem(holder, choose.width, 0).x
            verify(right <= data.width + 0.5, "within the screen: " + right)
            const shown = all(page, i => i.visible && typeof i.text === "string" && i.text !== "" && i.width > 0 && !within(i, needed), [])
            compare(shown.map(i => i.text), [], "nothing of the page's own")
            if (root.pictures !== "" && data.state === "unset") {
                let saved = false
                holder.grabToImage(result => saved = result.saveToFile(root.pictures + "/notes-no-folder-" + data.width + ".png"))
                tryVerify(() => saved, 3000)
            }
            // Chosen (as the backend says once it reads it): the page is back.
            mock.notesFolder = JSON.stringify({ state: "ready", path: "/stand-in/Notes" })
            verify(!needed.visible, "the page back")
            mock.notesFolder = ""
            if (fakeWindow.compact !== undefined)
                fakeWindow.compact = false
            testTheme.compact = false
        }
    }
}
