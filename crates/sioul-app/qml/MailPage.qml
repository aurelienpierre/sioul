// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The mail client, for when you choose to look: the accounts and their
// folders on the left, the main ones in view and the others folded; a folder's
// last two weeks in the middle, without previews, a small dot for the unread;
// a message on the right, the folders folding away while you read. No counts,
// no badges. Right click on a message for what is not in view. "More…" beside
// the search opens the search by conditions in the folders' place
// (MailSearch.qml): its results in the same list, dragged onto folders as any.
// At the top of the
// column, "All addresses": every address's mail in time order (the unified
// mailbox's parts 4 and 5, `mailbox::page`), chosen when Mail opens: one line
// a message on a computer, two on a phone, its rows coming by pages of sixty.
// Its filter (docs/areas.md, "A page's filter by area"): the areas ticked
// (AreaFilter.qml) and each address switched on or off, beside the chips on
// a computer, in the folders' sheet on a phone. Spam and Not spam on every
// message your filter flagged or that lies in a junk folder.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Controls.impl
import QtQuick.Layouts
import "style"

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // Read while shown: a page out of sight keeps what it showed, and reads
    // again when it comes back; results landing meanwhile cost nothing.
    property string mailAccountsText: ""
    readonly property var accounts: page.mailAccountsText ? JSON.parse(page.mailAccountsText) : []

    function takeShown() {
        if (page.visible)
            page.draftsText = page.sioul.drafts
        if (page.visible)
            page.mailFolderText = page.sioul.mailFolder
        if (page.visible)
            page.mailAccountsText = page.sioul.mailAccounts
        if (page.visible)
            page.searchText = page.sioul.mailSearch
    }

    Connections {
        target: page.sioul

        function onDraftsChanged() {
            page.takeShown()
        }
        function onMailFolderChanged() {
            page.takeShown()
        }
        function onMailAccountsChanged() {
            page.takeShown()
        }
        function onMailSearchChanged() {
            page.takeShown()
        }
        // Its rows changed in place: the mailbox keeps its place (ListPlace.qml).
        function onMailboxPage(text) {
            boxPlace.keep(() => {
                page.applyBoxPage(text)
            })
        }
        function onMailMoved(moves) {
            page.followMoved(JSON.parse(moves || "[]"))
        }
    }
    // Messages Sioul moved whose files followed them into their new folders
    // ([[before, after], …], the unified mailbox's part 3): one a link or the
    // opener opened stays open on its file now; one of the folder shown
    // leaves it with its file, and the reader closes (`onShownChanged`).
    function followMoved(moves) {
        for (const move of moves) {
            if (page.openKey === move[0])
                page.openKey = move[1]
            if (page.answer !== null && page.answer.file === move[0])
                page.answer = Object.assign({}, page.answer, { file: move[1] })
        }
    }
    // The mailbox is made while Mail shows it, and asked for again when Mail
    // comes back: only the pages that changed meanwhile come.
    onVisibleChanged: {
        page.takeShown()
        if (page.boxShown)
            page.sioul.openMailbox(page.visible ? page.boxAsk(false) : "")
        if (page.boxShown && page.visible)
            page.bringFolders()
    }
    Component.onCompleted: {
        // The chip chosen last, on this device; the filter is Rust's to keep.
        const kept = JSON.parse(page.sioul.mailboxView() || "{}")
        page.boxChip = kept.chip || "all"
        page.listThreads = kept.threads || {}
        page.byTopic = typeof page.sioul.viewDisplay === "function" && JSON.parse(page.sioul.viewDisplay("mail") || "{}").sort === "topic"
        // The topics ticked last, on this device; those no longer topics dropped once the topics come.
        page.boxTopics = kept.topics || []
        page.topicsAsk.again()
        page.takeShown()
    }
    // Mail's topics, read off the window's thread (`ask("topics-view")`): their count, and the
    // ticked ones that are still topics.
    readonly property Asked topicsAsk: Asked {
        sioul: page.sioul
        kind: "topics-view"
        direct: () => typeof page.sioul.topics === "function" ? page.sioul.topics() || "[]" : "[]"
        onArrived: text => {
            const yours = (JSON.parse(text || "[]") || []).map(t => t.id)
            page.topicsCount = yours.length
            if (page.boxTopics.some(t => yours.indexOf(t) < 0))
                page.boxTopics = page.boxTopics.filter(t => yours.indexOf(t) >= 0)
        }
    }
    property string mailFolderText: ""
    readonly property var shown: page.mailFolderText ? JSON.parse(page.mailFolderText) : null
    property string draftsText: ""
    readonly property var drafts: page.draftsText ? JSON.parse(page.draftsText) : []
    property string account: ""
    property string folder: ""
    // Sioul's own drafts, instead of a folder.
    property bool draftsShown: false
    // "All addresses": every address's mail in time order, instead of a folder
    // (`mailbox::page`): its chip (all, unread, sent, spam), everything kept
    // (no horizon), by pages as the list's end shows; its filter is kept by
    // Rust (`mail::mailbox_filter`).
    property bool boxShown: false
    // Its head as its last page said it (`mail::page_texts`): its sentence, the filter, the marks switched on or off; its rows in `boxModel`
    // (one ListView reusing its rows, the day as its section) and, as plain
    // rows for the menu, the selection and the opener, `boxRows`. `boxMore`:
    // the window holds more than the rows come, asked for when the list's end
    // shows; `boxWanted`, how many rows are asked for.
    property var box: null
    property var boxRows: []
    property bool boxMore: false
    property int boxWanted: page.boxPage
    readonly property int boxPage: 60
    property string boxChip: "all"
    // The topics shown (TopicFilter.qml), by id, a message in any one of them; none for
    // all: a way to look, never a place.
    property var boxTopics: []
    // « Plus de critères… »: the marks every message shown must have ("flagged",
    // "attachments", "answered"; `mailbox::Ask::marks`), none by default.
    property var boxMarks: []
    function toggleMark(mark, on) {
        const kept = page.boxMarks.filter(m => m !== mark)
        page.boxMarks = on ? kept.concat([mark]) : kept
        if (page.boxShown)
            page.askBoxAgain()
    }
    // How many topics there are: the filter shows once there is one, read again after each act.
    property int topicsCount: 0
    // The mailbox's own list, not a search's.
    readonly property bool boxListed: page.boxShown && !page.searchOpen && !page.draftsShown
    // A folder's rows asked for (`view::folder`): a page, one more each time
    // its end shows; where the list was, kept while the next page comes (`folderPlace`).
    property int folderRows: page.boxPage
    property string query: ""
    // The message being read, by its file, and its row.
    property string openKey: ""
    // A message the window's one opener asked for (`window.openMail`): its
    // ticket, and what Rust found ({state, file, place, reused}: openmail.rs),
    // the reader saying where things stand until a copy opens; null for a
    // message opened from the list.
    property int askedTicket: 0
    property var answer: null
    // A message shown, or asked for: the reader's place taken.
    readonly property bool reading: page.openKey !== "" || page.answer !== null
    // Whether a message was opened since the page was made: its reader is made then.
    property bool readerMade: false
    onOpenKeyChanged: {
        if (page.openKey !== "")
            page.readerMade = true
    }
    // The folders asked for beside the list, where they are folded away (a narrow window).
    property bool foldersShown: false
    // Every account resting (quiet time) and none chosen: no list, the line saying so.
    readonly property bool allResting: page.account === "" && !page.draftsShown && !page.boxShown && page.accounts.length > 0 && page.accounts.every(a => a.resting)
    // On a phone the folders are a sheet the window's bar opens (gui-redesign mockup 18): Back
    // from the list leaves Mail.
    readonly property bool canGoBack: page.reading || page.searchOpen || (!page.window.compact && page.foldersShown)
    // The guide's section about what is open, for the window's bar's « ? » on a phone; the page's own while empty.
    readonly property string barManual: page.reading ? "mail#reading" : ""
    // Back (a phone's button, Android's, Escape on the reader): a message the
    // window's opener brought from another page returns there, one level
    // (main.qml, `mailBack`); else Mail's own way: the message, the folders,
    // the search; on a phone, from the list out of Mail.
    function back() {
        if (page.reading)
            page.leaveMessage()
        else if (page.foldersShown && !page.window.compact)
            page.foldersShown = false
        else if (page.searchOpen && !page.searchFormShown)
            page.searchFormShown = true
        else if (page.searchOpen)
            page.closeSearch()
    }
    // The folders asked for: on a phone the sheet from the bottom, else their column.
    function showFolders() {
        if (page.window.compact)
            mailTreeDrop.unfold()
        else
            page.foldersShown = true
    }
    // On a phone the window's bar says where you are and opens the folders' sheet (main.qml).
    readonly property var barTree: page.window.compact ? mailTreeDrop : null
    readonly property var barWhere: ({ title: page.viewTitle, icon: page.draftsShown ? "document-edit" : page.boxShown ? "mail-folder-inbox" : (page.treeEntry(page.treePath) || {}).icon || "folder-symbolic", colour: page.boxShown || !page.addressColours ? "" : page.accentOf(page.account) })
    function openTreeSheet() {
        mailTreeDrop.unfold()
    }
    readonly property var opened: findItem(page.openKey)
    // What the list shows, in words: its title, and the dropdown's name.
    // A search's list: "Results", the column beside it being "Search".
    readonly property string viewTitle: page.draftsShown ? page.sioul.text("ui-drafts-here") : page.searchOpen ? page.sioul.text("search-results") : page.boxShown ? page.sioul.text("mailbox-title") : page.shown ? page.shown.title : ""

    // An address's inbox, by its folder of that purpose (its server's name for it).
    function openInbox(account) {
        const found = page.accounts.find(a => a.id === account)
        const inbox = found ? found.folders.find(f => f.role === "inbox") : null
        page.openFolder(account, inbox ? inbox.name : "INBOX")
    }

    // The title's dropdown, as lines: All addresses, Drafts when there are some,
    // each address (its inbox); on a phone, "All folders…" last.
    readonly property var viewLines: {
        const out = [{ kind: "all", text: page.sioul.text("mailbox-title") }]
        if (page.drafts.length > 0)
            out.push({ kind: "drafts", text: page.sioul.text("ui-drafts-here") })
        for (const a of page.accounts)
            out.push({ kind: "address", id: a.id, text: a.title })
        if (page.window.compact)
            out.push({ kind: "folders", text: page.sioul.text("mail-views-all") })
        // How the list shows its messages: the list's own switch, under a line.
        if (!page.draftsShown)
            out.push({ kind: "threads", text: page.sioul.text("set-mail-threads") })
        return out
    }
    // Each list's "By conversation" (`mail::MailboxView::threads`), as this device keeps it.
    property var listThreads: ({})
    readonly property string threadList: page.searchOpen ? "search" : page.boxShown ? "mailbox" : "folder"
    readonly property bool threadsOn: page.listThreads[page.threadList] === true
    // The list's switch turned: kept, then the list asked again by conversation or not.
    // The mailbox by category (« Par catégorie »), kept on this device (`viewdisplay`, "mail").
    property bool byTopic: false
    // The addresses switched off in the head's « Adresses ».
    readonly property int addressesOff: page.box ? page.box.addresses.filter(a => a.on === false).length : 0

    // The order chosen in the head: by date, or by category (the mailbox's); kept on this device.
    // By category groups single messages: conversations are let go for it.
    function chooseOrder(id) {
        page.keepByTopic(id === "topic")
        if (page.byTopic && page.threadsOn)
            page.switchThreads(false)
        else if (page.boxShown)
            page.askBoxAgain()
    }
    function keepByTopic(topic) {
        if (page.byTopic === topic)
            return
        const kept = JSON.parse(page.sioul.viewDisplay("mail") || "{}")
        kept.sort = topic ? "topic" : ""
        page.sioul.setViewDisplay("mail", JSON.stringify(kept))
        page.byTopic = topic
    }
    // « Par conversation », the head's switch beside the order: an option of the list, not an
    // order. Turned on, the order goes back to the date (a conversation is never under a category).
    function chooseThreads(on) {
        if (on)
            page.keepByTopic(false)
        page.switchThreads(on)
    }

    // « État ▾ » on a selection: each row as its own menu says it (`setStanding`), the rows
    // already in that state left as they are. Spam and Not spam go in one act for all, so one
    // Undo takes them back; « Usurpé » and « Légitime » on usurped mail go row by row, as the
    // forged folder's acts do.
    function standSelection(state) {
        const items = page.selectedKeys.map(k => page.findItem(k)).filter(i => i !== null && (i.standing || "legitimate") !== state)
        const usurped = items.filter(i => i.standing === "usurped")
        if (state === "usurped") {
            for (const item of items)
                page.sioul.act(item.key, "forged", "")
        } else if (state === "legitimate") {
            for (const item of usurped)
                page.sioul.act(item.key, "genuine", "")
        }
        const batch = state === "spam" ? items : state === "legitimate" ? items.filter(i => i.standing !== "usurped") : []
        if (batch.length > 0)
            page.sioul.actMany(JSON.stringify(page.rowsOf(batch.map(i => i.key))), state === "spam" ? "spam" : "not-spam")
        page.clearSelection()
    }

    function switchThreads(on) {
        const list = page.threadList
        page.listThreads = Object.assign({}, page.listThreads, { [list]: on })
        page.threadsOpen = ({})
        page.sioul.switchMailThreads(list, on)
        if (list === "mailbox")
            page.askBoxAgain()
        else if (list === "search")
            page.runSearch(true)
        else if (page.account && page.folder)
            page.sioul.openFolder(page.account, page.folder, page.folderRows, page.query)
    }
    function viewChosen(line) {
        if (line.kind === "all")
            return page.boxShown && !page.draftsShown && !page.searchOpen
        if (line.kind === "drafts")
            return page.draftsShown
        if (line.kind === "address")
            return !page.boxShown && !page.draftsShown && !page.searchOpen && page.account === line.id
        if (line.kind === "threads")
            return page.threadsOn
        return false
    }
    function chooseView(line) {
        page.forgetKept()
        if (line.kind === "all")
            page.openBox(false)
        else if (line.kind === "drafts")
            page.openDrafts()
        else if (line.kind === "address")
            page.openInbox(line.id)
        else if (line.kind === "threads")
            page.switchThreads(!page.threadsOn)
        else
            page.showFolders()
    }

    // The column's Drafts: Sioul's own, kept until sent.
    function openDrafts() {
        page.forgetKept()
        page.draftsShown = true
        page.openKey = ""
        page.foldersShown = false
    }

    // Let go after a while unseen (PageKeeper.qml), what it showed is held in the keeper's memory
    // (never written) and given back when it is made again: the folder, the mailbox or the
    // drafts, its search words and « Plus de critères », as many rows as were loaded, the
    // conversations unfolded, the search by conditions, and a message a link or the opener
    // brought; once its list holds every row asked, the message that was open in it, the
    // selection and the place in the list. Anything else asked of Mail meanwhile (a link, the
    // opener, a notification, a folder, the drafts, the search, a row, Back) drops what waits
    // (`forgetKept`); `openBox` does not, being the mailbox's own restore.
    property string keptOpen: ""
    // What waits for the list ({selected, choosing, scroll, rows}), and what waits for the
    // folder's or the mailbox's ask ({account, folder} or {box}, with {query, rows, search}).
    property var keptList: null
    property var keptAsk: null
    function forgetKept() {
        page.keptOpen = ""
        page.keptList = null
        page.keptAsk = null
    }
    // Never let go while the window's opener looks for a message (its answer comes to this page)
    // nor while a message the search found on its server is being brought here.
    function keepMade() {
        return (page.answer !== null && (page.answer.state === "opening" || page.answer.state === "asking")) || page.bringing !== ""
    }
    function keptState() {
        const box = page.boxShown
        const search = page.searchOpen && searchLoader.item ? JSON.parse(searchLoader.item.json(false)) : null
        return {
            account: box ? "" : page.account, folder: box ? "" : page.folder, drafts: page.draftsShown,
            open: page.fromLink ? "" : page.openKey, link: page.fromLink ? page.openKey : "",
            query: page.query, marks: page.boxMarks, threads: page.threadsOpen, search: search, form: page.searchFormShown,
            rows: search !== null ? 0 : box ? page.boxRows.length : page.folderItems.length,
            scroll: search !== null ? 0 : box ? boxScroll.place() : folderScroll.place(),
            selected: page.selectedKeys, choosing: page.choosing
        }
    }
    function restoreState(state) {
        if (!state)
            return
        // The mailbox as it shows already (Back after a link): its rows stay, and the place in them.
        const same = page.boxShown && !page.draftsShown && !page.searchOpen && !page.boxFresh && (page.boxRows.length >= (state.rows || 0) || !page.boxMore) && !state.search && !state.drafts && !state.account
            && page.query === (state.query || "") && JSON.stringify(page.boxMarks) === JSON.stringify(state.marks || [])
        page.boxMarks = state.marks || []
        page.threadsOpen = state.threads || ({})
        const ask = { query: state.query || "", rows: state.rows || 0, search: state.search || null, form: state.form === true }
        if (state.drafts) {
            page.openDrafts()
        } else if (state.account) {
            page.keptAsk = Object.assign({ account: state.account, folder: state.folder }, ask)
            page.openFolder(state.account, state.folder, false)
        } else {
            // The mailbox: as Mail opens anyway, once its addresses are read (`onAccountsChanged`).
            page.keptAsk = Object.assign({ box: true }, ask)
            // Mail there already (Back after a link): at once.
            if (same) {
                page.keptAsk = null
                page.clearSelection()
                page.fromLink = false
                page.openKey = ""
                page.answer = null
            } else if (page.accounts.length > 0) {
                page.openBox(false)
            }
        }
        // A message a link or the opener brought: open again at once, whatever the list shows.
        if (state.link) {
            page.fromLink = true
            page.answer = null
            page.openKey = state.link
        }
        page.keptOpen = state.open || ""
        page.keptList = { selected: state.selected || [], choosing: state.choosing === true, scroll: state.scroll || 0, rows: state.rows || 0 }
        page.reopenKept()
    }
    onListItemsChanged: {
        page.reopenKept()
        Qt.callLater(page.focusAgain)
    }
    // Once the list holds every row asked (or all there are): the message, the selection, the place.
    function reopenKept() {
        if ((page.keptOpen === "" && page.keptList === null) || page.listItems.length === 0)
            return
        // The mailbox asked anew: the rows still shown go as its first page comes.
        if (page.boxListed && page.boxFresh)
            return
        const list = page.keptList
        const more = page.searchOpen ? false : page.boxListed ? page.boxMore : page.shown !== null && page.shown.more === true
        if (list !== null && page.listItems.length < list.rows && more)
            return
        const open = page.keptOpen
        page.keptOpen = ""
        page.keptList = null
        const item = page.findItem(open)
        if (item !== null)
            page.openKey = item.key
        if (list === null)
            return
        const chosen = {}
        for (const key of list.selected) {
            const row = page.findItem(key)
            if (row !== null)
                chosen[row.key] = true
        }
        if (Object.keys(chosen).length > 0) {
            page.selected = chosen
            page.choosing = list.choosing
        }
        if (list.scroll > 0)
            (page.boxListed ? boxScroll : folderScroll).restore(list.scroll)
    }
    // Messages chosen with Ctrl or Shift: acted on together, or dragged onto a folder.
    property var selected: ({})
    property int anchorIndex: -1
    readonly property var selectedKeys: Object.keys(page.selected)
    // Conversations unfolded, by their first message.
    property var threadsOpen: ({})
    // Messages being dragged onto a folder.
    property bool dragging: false
    property var dragKeys: []
    // The search by conditions: open (its column in the folders' place, what
    // it finds in the list), made once asked for; on a phone, its fields or
    // its results, one at a time.
    property bool searchOpen: false
    property bool searchMade: false
    property bool searchFormShown: false
    property string searchText: ""
    readonly property var found: page.searchText ? JSON.parse(page.searchText) : null
    // The list's rows: the folder's, or what the search found.
    // A folder's or a search's rows, and what the list shows: the mailbox's when chosen.
    // Each list takes its own rows, never `listItems`: as the mailbox opens or closes,
    // `listItems` may still hold the other list's rows for a moment.
    readonly property var folderItems: page.searchOpen ? (page.found && page.found.items ? page.found.items : []) : (page.shown ? page.shown.items : [])
    readonly property var listItems: page.boxShown && !page.searchOpen ? page.boxRows : page.folderItems
    // What the rows are in: a folder's purpose ("trash"…); none for a search's or the mailbox's, each row its own.
    readonly property string listRole: page.searchOpen || page.boxShown || !page.shown ? "" : page.shown.role
    // A message being brought from its server, opened once here.
    property string bringing: ""
    // A selection begun from a row's menu (on a touch screen, a long press):
    // a tap then chooses, as Ctrl+click does.
    property bool choosing: false
    // Where "Move to…" leaves out: the folder its messages are in, when they share one.
    property string moveFromAccount: ""
    property string moveFromFolder: ""

    // Messages of several addresses mix here (the mailbox, a search): each row's
    // address said by the accent on its left edge (Theme.qml's `accents`), its name
    // to screen readers.
    readonly property bool mixed: page.accounts.length > 1 && (page.boxListed || page.searchOpen)
    // A row's left edge in its address's colour: where addresses mix, and in one address's folder.
    readonly property bool edged: page.mixed || !page.boxListed
    // The address's colour on a row's left edge: where addresses mix, and while « Codage couleur » is on.
    readonly property bool coded: page.edged && page.theme.rows.colour_coding
    // An address's colour said anywhere else (its dot in the folders, its mark in the views' list,
    // the window's bar): only while « Codage couleur » is on, as the rows' edge (16x).
    readonly property bool addressColours: page.theme.rows.colour_coding === true

    // An address's accent by its id; transparent for one unknown here.
    function accentOf(account) {
        const found = page.accounts.find(a => a.id === account)
        return found ? page.theme.accents[(found.tint || 0) % page.theme.accents.length] : "transparent"
    }

    // An address's whole name by its id, for screen readers; "" for one unknown here.
    function accountTitle(account) {
        const found = page.accounts.find(a => a.id === account)
        return found ? found.title : ""
    }

    // The name a row's initials are made from: who wrote; for what you sent, the address it went to.
    function faceName(row) {
        return row.trust_level === "own" && row.address ? row.address.split("@")[0] : row.who
    }

    function rowShown(item) {
        return !item.member || page.threadsOpen[item.thread] === true
    }

    // A click: alone, it opens the message; with Ctrl (or once a selection was
    // begun from a row's menu), it adds it to the selection or takes it out;
    // with Shift, everything from the last one clicked. A message the search
    // found on its server only is brought here first.
    function clickRow(index, key, modifiers) {
        if ((modifiers & Qt.ControlModifier) || (page.choosing && !(modifiers & Qt.ShiftModifier))) {
            const next = Object.assign({}, page.selected)
            if (next[key])
                delete next[key]
            else
                next[key] = true
            page.selected = next
            page.anchorIndex = index
            page.choosing = page.choosing && Object.keys(next).length > 0
            return
        }
        if ((modifiers & Qt.ShiftModifier) && page.anchorIndex >= 0) {
            const next = {}
            const items = page.listItems
            for (let i = Math.min(page.anchorIndex, index); i <= Math.max(page.anchorIndex, index) && i < items.length; i++)
                if (page.rowShown(items[i]))
                    next[items[i].key] = true
            page.selected = next
            return
        }
        page.selected = ({})
        page.choosing = false
        page.anchorIndex = index
        page.forgetKept()
        page.fromLink = false
        // Chosen in Mail's own list: Mail's, its Back Mail's own.
        page.answer = null
        page.window.mailFrom = null
        page.window.openedByHand()
        const item = page.listItems[index] && page.listItems[index].key === key ? page.listItems[index] : page.rowOf({ key: key })
        if (item && item.server) {
            page.bringing = key
            page.sioul.bringMessage(key)
            return
        }
        // The mailbox's row: through the window's one opener, by its address,
        // its file a hint; Back closes it, the list where it was.
        if (page.boxListed && item && item.uri) {
            page.window.openMailRow({ address: item.uri, file: key, account: item.account, folder: item.folder })
            return
        }
        page.openKey = key
    }

    // The mailbox as chosen, asked of Rust (`open_mailbox`): `fresh` when the
    // list holds nothing, every page then new to it.
    function boxAsk(fresh) {
        return JSON.stringify({ chip: page.boxChip, query: page.query, rows: page.boxWanted, fresh: fresh === true, topics: page.boxTopics, threads: page.listThreads.mailbox === true, by_topic: page.byTopic && page.listThreads.mailbox !== true, marks: page.boxMarks })
    }

    // Asked anew (another chip, order, search or filter): its first page asked for, the rows
    // shown kept until it comes (`boxFresh`), never an empty list meanwhile (17 December 2026:
    // a change of order emptied the list). `rows`: as many as Mail had loaded before it was let
    // go, so that the message open and the place in the list are there again.
    property bool boxFresh: false
    function askBoxAgain(rows) {
        page.boxFresh = true
        page.boxMore = false
        page.boxWanted = rows > page.boxPage ? rows : page.boxPage
        page.sioul.openMailbox(page.boxAsk(true))
    }

    // A row as it crossed (`mail::RowOut`), whole again: its keys under the
    // page's prefix, its flags and words where it left them out.
    function boxRowOf(row, prefix) {
        return {
            key: prefix + row.key,
            keys: row.keys ? row.keys.split("\n").map(k => prefix + k).join("\n") : "",
            uri: row.uri || "", account: row.account || "", folder: row.folder || "", role: row.role || "",
            who: row.who || "", address: row.address || "", subject: row.subject || "", day: row.day || "", time: row.time || "",
            unread: row.unread === true, read: row.read === true, flagged: row.flagged === true, answered: row.answered === true,
            attachments: row.attachments === true, hostile: row.hostile === true, trust_level: row.trust_level || "",
            trust: row.trust || "", spam: row.spam || "", flag: row.flag || "", marks: row.marks || "", server: false,
            topic: row.topic || "", topic_id: row.topic_id || "", topic_why: row.topic_why || "", topic_from: row.topic_from || "",
            thread: row.thread || "", size: row.size || 1, member: row.member === true, face: row.face || "",
            undelivered: row.undelivered || "", checks: row.checks || "", place: "",
            standing: row.standing || "legitimate", origin: row.origin || "", unconfirmed: row.unconfirmed || "", waits: row.waits === true, asks: row.asks || ""
        }
    }

    // A page of the mailbox (`mailbox_page`): its rows in their place from
    // `start`; without `more`, what followed goes. The model's rows change in
    // place, so that the list keeps where it was.
    function applyBoxPage(text) {
        const got = JSON.parse(text)
        // The topic chosen is no longer one of yours (removed here, on another device, by an
        // agent): Rust showed every topic and said so; the filter says so too (0c).
        if ((got.topics_dropped || []).some(t => page.boxTopics.indexOf(t) >= 0))
            page.boxTopics = page.boxTopics.filter(t => got.topics_dropped.indexOf(t) < 0)
        page.box = { sentence: got.sentence, hidden: got.hidden || [], addresses: got.addresses, filter: got.filter || null, chip: got.chip }
        const rows = got.rows.map(r => page.boxRowOf(r, got.prefix || ""))
        // The first page of a fresh ask: the rows held until now go, in the same turn as
        // the new ones come (never an empty list on the screen meanwhile).
        if (page.boxFresh && got.start === 0) {
            page.boxFresh = false
            boxModel.clear()
            page.boxRows = []
        }
        const start = Math.min(got.start, page.boxRows.length)
        const end = start + rows.length
        const last = end >= page.boxRows.length || !got.more
        const before = page.boxRows
        // Said before the rows: what waits for the whole list (`reopenKept`) reads it as they change.
        if (last)
            page.boxMore = got.more
        page.boxRows = page.boxRows.slice(0, start).concat(rows, got.more ? page.boxRows.slice(end) : [])
        for (let i = 0; i < rows.length; i++) {
            if (start + i < boxModel.count) {
                // A row that says the same is left alone: a sender's picture come changes its own row,
                // not every row in sight.
                if (JSON.stringify(before[start + i]) !== JSON.stringify(rows[i]))
                    boxModel.set(start + i, rows[i])
            } else
                boxModel.append(rows[i])
        }
        if (!got.more && boxModel.count > end)
            boxModel.remove(end, boxModel.count - end)
    }

    // The list's end in sight while the window holds more: the next page.
    function boxMoreRows() {
        if (!page.boxMore || page.boxWanted > page.boxRows.length)
            return
        page.boxWanted = page.boxRows.length + page.boxPage
        page.sioul.openMailbox(page.boxAsk(false))
    }

    // The mailbox shows on a phone: the other folders' round, at once (decision 19).
    function bringFolders() {
        if (page.window.compact)
            page.sioul.bringFolders()
    }

    // "All addresses": the mailbox instead of a folder; `keepOpen` as for a folder.
    function openBox(keepOpen) {
        // Mail made again on the mailbox: its words, its rows and its search given back.
        const kept = page.keptAsk !== null && page.keptAsk.box === true ? page.keptAsk : null
        page.keptAsk = null
        if (page.searchOpen)
            page.closeSearch()
        page.clearSelection()
        page.anchorIndex = -1
        if (!keepOpen) {
            page.fromLink = false
            page.openKey = ""
            page.answer = null
        }
        page.account = ""
        page.folder = ""
        page.draftsShown = false
        page.query = kept !== null ? kept.query : ""
        page.foldersShown = false
        page.boxShown = true
        page.askBoxAgain(kept !== null ? kept.rows : 0)
        page.bringFolders()
        if (kept !== null && kept.search !== null) {
            page.startSearch(kept.search.conditions || [], kept.search.match === "any", keepOpen)
            page.searchFormShown = kept.form
        }
    }

    // New mail's notification of several messages: the mailbox at its top (decision 3).
    function openBoxTop() {
        page.forgetKept()
        page.openBox(false)
        boxList.positionViewAtBeginning()
    }

    // A chip: one at a time; the list starts again from its newest.
    function chooseChip(chip) {
        page.boxChip = chip
        page.clearSelection()
        page.askBoxAgain()
    }

    // A topic's mail alone, or every message ("").
    // The topics ticked (TopicFilter's `picked`): a list of ids, or one id ("" for every message).
    function chooseTopic(topics) {
        page.boxTopics = Array.isArray(topics) ? topics : (topics ? [topics] : [])
        page.clearSelection()
        page.askBoxAgain()
    }

    // "Topic…" on rows (their keys) under `item` (null: in the middle, from a menu): one
    // row's current topic and sender's rules, or several's; the topic they all have
    // ticked (a doubt of Sioul's is no topic there), in the mailbox and in a folder alike.
    function askTopic(item, keys, row) {
        topicMenu.openAt(item, JSON.stringify(page.rowsOf(keys)), keys.length === 1 ? keys[0] : "", page.sharedTopic(keys, row))
    }

    // The topic every row of `keys` has, sure; "" when they differ or one has none.
    function sharedTopic(keys, row) {
        const sure = r => r && r.topic_why !== "maybe" ? (r.topic_id || "") : ""
        if (row && keys.length === 1)
            return sure(row)
        const topics = keys.map(key => sure(page.listItems.find(item => page.sameMessage(item.key, key))))
        return topics.length > 0 && topics.every(t => t !== "" && t === topics[0]) ? topics[0] : ""
    }

    // "Topic…" for the first row with a topic, in the middle (the pictures' step list "topics").
    function askTopicOfFirst() {
        const row = page.boxRows.find(r => (r.topic_id || "") !== "") || page.boxRows[0]
        if (row)
            page.askTopic(null, [row.key], row)
    }
    readonly property alias topicMenu: topicMenu

    TopicMenu {
        id: topicMenu

        objectName: "topicMenu"
        sioul: page.sioul
        theme: page.theme
    }

    // A topic made or removed, here or on another device: the topics counted again.
    Connections {
        target: page.sioul

        function onUndoLineChanged() {
            page.topicsAsk.again()
        }
        function onTopicsChanged() {
            page.topicsAsk.again()
        }
    }

    // The filter (docs/areas.md, "A page's filter by area"), kept by Rust: the
    // areas ticked ("work+leisure", "" for none), held until the hours change;
    // "As the hours say"; an address switched on or off. The list asked anew.
    function tickAreas(areas) {
        page.sioul.tickMailAreas(areas)
        page.filterAgain()
    }
    function areasAsHours() {
        page.sioul.mailAreasAsHours()
        page.filterAgain()
    }
    function switchAddress(id, on) {
        page.sioul.switchMailAddress(id, on)
        page.filterAgain()
    }
    // What the head of the mailbox says is not shown, brought back: an address
    // switched on (an area is the filter's button's own: never said there).
    function bringBack(act) {
        if (act.indexOf("on:") === 0)
            page.switchAddress(act.slice(3), true)
    }
    function filterAgain() {
        page.clearSelection()
        page.askBoxAgain()
    }

    // Whether a row's message is one to settle, Spam or Not spam: your filter
    // flagged it (probably spam, maybe spam, probably not spam), your
    // provider's word on it, or it lies in a junk folder.
    function settles(item) {
        return !!item && !item.server && (!!item.spam || !!item.flag || (item.role || page.listRole) === "junk")
    }

    // Delete, Alt+Left and Alt+Right: a row's own, kept from the message's shortcuts beside it.
    function rowsKey(event): bool {
        const held = event.modifiers & ~Qt.KeypadModifier
        return (event.key === Qt.Key_Delete && held === Qt.NoModifier) || ((event.key === Qt.Key_Left || event.key === Qt.Key_Right) && held === Qt.AltModifier)
    }
    // The row a key moves: the keyboard goes to the one that takes its place; -1 for a move asked otherwise.
    property int moveAt: -1
    // A row's own keys. Delete puts it in the trash (all the selection, when it is in it), with
    // Undo, never the message open beside another row; from the trash, where that would be for
    // good, its menu alone does. Alt+Left or Alt+Right asks where to move it (or the selection
    // it is in), on the folder last moved to. Shift+Up and Shift+Down select from row to row.
    function rowKey(event, view, index, item) {
        const plain = (event.modifiers & ~Qt.KeypadModifier) === Qt.NoModifier
        if (event.key === Qt.Key_Delete && plain) {
            event.accepted = true
            const row = page.rowOf(item)
            if (event.isAutoRepeat || !row || row.server || (row.role || page.listRole) === "trash")
                return
            page.focusAt = index
            if (page.selected[item.key] === true)
                page.actOnSelection("trash")
            else {
                const open = page.sameMessage(page.openKey, item.key)
                page.actOnRow(row, "trash")
                if (open)
                    page.back()
            }
        } else if (page.rowsKey(event)) {
            event.accepted = true
            const row = page.rowOf(item)
            if (event.isAutoRepeat || !row || row.server)
                return
            page.askMove(page.selected[item.key] === true ? page.selectedKeys : [item.key])
            page.moveAt = index
        } else if ((event.key === Qt.Key_Up || event.key === Qt.Key_Down) && (event.modifiers & ~Qt.KeypadModifier) === Qt.ShiftModifier && view) {
            event.accepted = true
            const items = page.listItems
            const step = event.key === Qt.Key_Up ? -1 : 1
            let to = index + step
            while (to >= 0 && to < items.length && !page.rowShown(items[to]))
                to += step
            if (to < 0 || to >= items.length)
                return
            if (page.selectedKeys.length === 0 || page.anchorIndex < 0)
                page.anchorIndex = index
            page.focusRow(view, to)
            page.clickRow(to, items[to].key, Qt.ShiftModifier)
        }
    }
    function focusRow(view, index) {
        view.currentIndex = index
        const row = view.itemAtIndex(index)
        if (row)
            row.forceActiveFocus(Qt.TabFocusReason)
    }
    // The row put in the trash by its key: the keyboard goes to the one that took its place,
    // as soon as the rows come again, whether there are as many or not. Gone to another
    // field meanwhile (the search), it stays there.
    property int focusAt: -1
    function focusAgain() {
        if (page.focusAt < 0)
            return
        const item = page.Window.activeFocusItem
        if (item && item.cursorPosition !== undefined && item.readOnly === false) {
            page.focusAt = -1
            return
        }
        page.focusNext(page.boxListed ? boxList : list)
    }
    function focusNext(view) {
        if (page.focusAt < 0 || view.count === 0 || !view.visible)
            return
        const at = Math.min(page.focusAt, view.count - 1)
        page.focusAt = -1
        Qt.callLater(page.focusRow, view, at)
    }

    // A row's menu, "Select": the selection begins with it; then a tap chooses.
    function beginChoosing(key) {
        const next = Object.assign({}, page.selected)
        next[key] = true
        page.selected = next
        page.choosing = true
    }

    function clearSelection() {
        page.selected = ({})
        page.choosing = false
    }

    function selectAll() {
        const next = {}
        for (const item of page.listItems)
            if (page.rowShown(item))
                next[item.key] = true
        page.selected = next
    }

    // What a drag carries: the selection when the row is in it, else the row alone.
    function startDrag(key) {
        page.dragKeys = page.selected[key] ? page.selectedKeys : [key]
        page.dragging = true
    }

    function endDrag() {
        if (!page.dragging)
            return
        ghost.Drag.drop()
        page.dragging = false
    }

    function dropOn(account, folder) {
        page.sioul.moveMessages(JSON.stringify(page.rowsOf(page.dragKeys)), account, folder)
        page.clearSelection()
    }

    // A mailbox row held by several addresses: each one's copy (`Row::keys`),
    // acted on as one message; null for a row of one copy.
    function rowKeys(item) {
        if (!item || !item.keys)
            return null
        const keys = Array.isArray(item.keys) ? item.keys : item.keys.split("\n")
        return keys.length > 1 ? keys : null
    }

    // Rows by their keys, as the actions take them: each mailbox row's copies together.
    function rowsOf(keys) {
        return keys.map(key => page.rowKeys(page.listItems.find(item => page.sameMessage(item.key, key))) || key)
    }

    // The row's menu: on each address's copy of it, as one message.
    function actOnRow(item, action) {
        if (!item)
            return
        const keys = page.rowKeys(item)
        if (keys)
            page.sioul.actMany(JSON.stringify([keys]), action)
        else
            page.sioul.act(item.key, action, "")
    }

    // A row's state chosen in its menu: « Usurpé » is "It is forged" (into the address's folder for
    // usurped mail, which the status line asks for first when none is chosen); « Indésirable » is
    // Spam; « Légitime » is "It is genuine" on usurped mail, Not spam otherwise. Each with its Undo.
    function setStanding(row, state) {
        if (!row || (row.standing || "legitimate") === state)
            return
        if (state === "usurped")
            page.sioul.act(row.key, "forged", "")
        else if (state === "spam")
            page.actOnRow(row, "spam")
        else if (row.standing === "usurped")
            page.sioul.act(row.key, "genuine", "")
        else
            page.actOnRow(row, "not-spam")
    }

    // "Move to…" for `keys`: the folder they are in left out of the choices, when they share one.
    function askMove(keys) {
        page.dragKeys = keys
        const items = page.listItems.filter(item => keys.indexOf(item.key) >= 0)
        const one = items.length > 0 && items.every(item => (item.account || page.account) === (items[0].account || page.account) && (item.folder || page.folder) === (items[0].folder || page.folder))
        page.moveFromAccount = one ? (items[0].account || page.account) : ""
        page.moveFromFolder = one ? (items[0].folder || page.folder) : ""
        page.moveAt = -1
        moveDialog.now().open()
    }

    // For the window's pictures: the first `n` rows chosen, as a long press,
    // "Select", then a tap would.
    function chooseFirst(n) {
        const items = page.listItems
        if (items.length === 0)
            return
        page.beginChoosing(items[0].key)
        for (let i = 1; i < Math.min(n, items.length); i++)
            page.clickRow(i, items[i].key, 0)
    }

    // For the window's pictures: the first message of two addresses chosen, as Ctrl+click would.
    function chooseAcross() {
        const seen = {}
        const next = {}
        for (const item of page.listItems) {
            if (seen[item.account])
                continue
            seen[item.account] = true
            next[item.key] = true
            if (Object.keys(seen).length === 2)
                break
        }
        page.selected = next
    }

    // For the window's pictures: messages held over the first folder of a
    // purpose ("archive"), as a drag holds them; never let go there.
    function holdOver(keys, role) {
        page.dragKeys = keys
        page.dragging = true
        Qt.callLater(() => {
            const path = Object.keys(page.treeLines.at).find(p => page.treeLines.at[p].entry && page.treeLines.at[p].entry.role === role)
            const row = path ? mailTree.findLine(path) : null
            if (row) {
                const at = row.mapToItem(page, Math.round(row.width / 2), Math.round(row.height / 2))
                ghost.x = at.x
                ghost.y = at.y
            }
        })
    }

    // The drag held for a picture ends without a drop: nothing moves.
    function letGo() {
        page.dragging = false
    }

    function closeMove() {
        moveDialog.close()
    }

    function findNamed(item, prefix) {
        if (item.visible && item.objectName && item.objectName.indexOf(prefix) === 0)
            return item
        for (let i = 0; i < item.children.length; i++) {
            const found = page.findNamed(item.children[i], prefix)
            if (found)
                return found
        }
        return null
    }

    // Sent and not delivered (9 December 2026): whether a click at (x, y) of
    // `from` fell on the row's word ("Not delivered", one of `names`), which
    // opens the delivery report; anywhere else, the message itself.
    function onUndelivered(row, from, x, y, names) {
        if (!row || !row.undelivered)
            return false
        for (const name of names) {
            const word = page.findNamed(from, name)
            if (!word || word.text === "")
                continue
            const at = word.mapFromItem(from, x, y)
            if (at.x >= 0 && at.y >= 0 && at.x <= Math.min(word.width, word.contentWidth + 8) && at.y <= word.height)
                return true
        }
        return false
    }

    // A press on a phone's row at `x`, `y`, on its conversation's size or on the hour after it, on the
    // row's first line: it unfolds or folds the conversation rather than open the message. Found by the
    // press's place, as `onUndelivered`, so that the row keeps to its objects and its one press (in the
    // window's tests, a handler inside the row never had a click: the row took it and opened the message).
    // A wide place for a finger: from a little before the size to the row's end.
    function onConversation(row, from, x, y) {
        if (!row || row.size <= 1 || !page.leadShown)
            return false
        const lead = page.findNamed(from, "conversation")
        if (lead === null || !lead.visible)
            return false
        const at = lead.mapFromItem(from, x, y)
        return at.x >= -12 && at.y <= lead.height + 3
    }

    // The delivery report a sent message's mark opens.
    function openUndelivered(row) {
        page.window.openThing({ kind: "mail", uri: row.undelivered })
    }

    // For the window's pictures: the filter unfolded where it is (the chips'
    // end; on a phone, the folders' sheet), then folded again.
    function unfoldAreas() {
        if (page.window.compact)
            mailTreeDrop.unfold()
        Qt.callLater(() => {
            const filter = page.findNamed(page.window.compact ? page.Overlay.overlay : page, page.window.compact ? "sheetAreas" : "mailboxAreas")
            if (filter)
                filter.unfold()
        })
    }
    function foldAreas() {
        for (const name of ["sheetAreas", "mailboxAreas"]) {
            const filter = page.findNamed(page, name)
            if (filter)
                filter.fold()
        }
        if (page.window.compact)
            mailTreeDrop.fold()
    }

    // For the window's pictures: a row's menu, as a right click or a long press opens it, then closed.
    function openRowMenu(index) {
        if (index < page.listItems.length)
            rowMenu.now().show(page.listItems[index], index)
    }
    function closeRowMenu() {
        if (rowMenu.item)
            rowMenu.item.close()
    }

    // For the window's tests: messages chosen by words of their subjects, as Ctrl+click would.
    function selectBySubjects(words) {
        const next = {}
        for (const item of page.listItems)
            if (words.some(w => item.subject.indexOf(w) >= 0))
                next[item.key] = true
        page.selected = next
    }

    function moveSelection(account, folder) {
        page.dragKeys = page.selectedKeys
        page.dropOn(account, folder)
    }

    function unfoldConversations() {
        const next = {}
        for (const item of page.listItems)
            if (item.size > 1)
                next[item.thread] = true
        page.threadsOpen = next
    }

    function actOnSelection(action) {
        page.sioul.actMany(JSON.stringify(page.rowsOf(page.selectedKeys)), action)
        page.clearSelection()
    }

    // A message keeps the start of its file name when reading or flagging it
    // renames it; one seen on its server only is known by its whole key.
    function sameMessage(a, b) {
        // A row being made again (another layout) may have no key for a moment.
        if (!a || !b)
            return false
        if (a.indexOf("imap://") === 0 || b.indexOf("imap://") === 0)
            return a === b
        return a.split(/[\/\\]/).pop().split(/[:!]/)[0] === b.split(/[\/\\]/).pop().split(/[:!]/)[0]
    }

    function findItem(key) {
        if (!key)
            return null
        for (const item of page.listItems)
            if (page.sameMessage(item.key, key))
                return item
        return null
    }

    // The search opens in the folders' place, with what the quick search held.
    function openSearch() {
        page.forgetKept()
        page.searchMade = true
        page.searchOpen = true
        page.searchFormShown = page.window.compact
        page.clearSelection()
        page.openKey = ""
        page.foldersShown = false
        searchLoader.item.start(page.query)
    }

    // The same, its conditions given (the window's pictures): [{field, test, value, until}].
    function searchWith(conditions, any) {
        page.forgetKept()
        page.startSearch(conditions, any)
    }
    // A search by conditions opened with them: asked, or given back to Mail made again
    // (`keepOpen`: the message a link brought stays open beside it).
    function startSearch(conditions, any, keepOpen) {
        page.searchMade = true
        page.searchOpen = true
        page.searchFormShown = page.window.compact
        page.clearSelection()
        if (keepOpen !== true)
            page.openKey = ""
        searchLoader.item.startWith(conditions, any)
    }

    // "Clear": the folder again.
    function closeSearch() {
        searchWait.stop()
        page.searchOpen = false
        page.searchFormShown = false
        page.clearSelection()
        page.openKey = ""
        page.bringing = ""
        page.sioul.clearMailSearch()
    }

    // A condition changed: the mail here at once, after a short pause in typing.
    function runSearch(now) {
        if (now) {
            searchWait.stop()
            page.sioul.searchMail(searchLoader.item.json(page.listThreads.search === true), true)
        } else {
            searchWait.restart()
        }
    }

    // A folder of an address; `keepOpen`: the message a link opened stays open beside it.
    function openFolder(account, folder, keepOpen) {
        // Mail made again on this folder: its words, its rows and its search given back.
        const kept = page.keptAsk !== null && page.keptAsk.account === account && page.keptAsk.folder === folder ? page.keptAsk : null
        if (kept === null)
            page.forgetKept()
        page.keptAsk = null
        if (page.searchOpen)
            page.closeSearch()
        page.clearSelection()
        page.anchorIndex = -1
        if (!keepOpen) {
            page.fromLink = false
            page.openKey = ""
            page.answer = null
        }
        page.account = account
        page.folder = folder
        page.draftsShown = false
        page.boxShown = false
        page.query = kept !== null ? kept.query : ""
        page.foldersShown = false
        page.folderRows = kept !== null ? Math.max(page.boxPage, kept.rows) : page.boxPage
        page.sioul.openFolder(account, folder, page.folderRows, page.query)
        if (kept !== null && kept.search !== null) {
            page.startSearch(kept.search.conditions || [], kept.search.match === "any", keepOpen)
            page.searchFormShown = kept.form
        }
    }

    // A folder's list end in sight while it holds more: its next page, the list kept where it was.
    function folderMoreRows() {
        if (page.searchOpen || page.boxShown || !page.shown || !page.shown.more || page.folderRows > page.folderItems.length)
            return
        page.folderRows = page.folderItems.length + page.boxPage
        page.sioul.openFolder(page.account, page.folder, page.folderRows, page.query)
    }

    // What went wrong, in the status line; nothing when all went well.
    function say(line) {
        if (line !== "")
            page.sioul.status = line
    }

    function toggle(map, id, value) {
        const next = Object.assign({}, map)
        next[id] = value
        return next
    }

    // A message opened from a link: it stays open whatever folder is shown.
    property bool fromLink: false

    function openMessage(key) {
        page.forgetKept()
        page.fromLink = true
        page.answer = null
        page.openKey = key
    }

    // The window's one opener (`window.openMail`): the reader says "Opening the
    // message…" at once, never the folder's first message; `answered` brings what
    // Rust found under `ticket`.
    function openFound(ticket) {
        page.forgetKept()
        page.askedTicket = ticket
        page.fromLink = true
        page.openKey = ""
        page.answer = { state: "opening" }
        page.readerMade = true
    }

    // What the opener found (`message_found`), if it is still the one asked:
    // the servers being asked, the message opening, or why it does not.
    function answered(ticket, answer) {
        if (ticket !== page.askedTicket || page.answer === null)
            return
        page.answer = answer
        if (answer.state === "here" && answer.file !== "")
            page.openKey = answer.file
    }

    // The message left (Back, Escape, filed away): one a link opened returns where that link
    // was, another message of Mail too; else the list again.
    function leaveMessage() {
        page.forgetKept()
        const elsewhere = page.window.cameByLink === true || page.answer !== null && page.window.mailFrom !== null
        // Before this one closes: what Back gives is told from what shows. Given back in Mail
        // itself, nothing more to close.
        if (elsewhere && page.window.mailBack() === true && page.window.shownPage === page)
            return
        page.openKey = ""
        page.answer = null
        page.askedTicket = 0
    }

    // A message by its subject, for the window's tests.
    function openSubject(text) {
        for (const item of page.listItems)
            if (item.subject.indexOf(text) >= 0) {
                page.openKey = item.key
                return
            }
    }

    // The first message of the folder, for the window's images.
    function openFirst() {
        if (page.listItems.length > 0)
            page.openKey = page.listItems[0].key
    }

    // The message open with its attachments unfolded and in view, for the window's images.
    function showAttachments() {
        const shown = readerLoader.item as Reader
        if (shown !== null)
            shown.showAttachments()
    }

    // The page's settings, open or not, scrolled to one of them, and their picture: for the window's images.
    function openSettings(open, key) {
        mailSettings.show(open)
        if (open && key)
            Qt.callLater(() => mailSettings.scrollTo(key))
    }

    function scrollSettings(key) {
        mailSettings.scrollTo(key)
    }

    function grabSettings(path) {
        mailSettings.grab(path)
    }

    // Once the bindings reading the accounts are done: the folder opened
    // changes what they read (a binding loop when done at once). The first
    // address's inbox shows beside a message a link opened, never over it:
    // the page made by the very link that opens it (`openThing`) keeps it.
    // On a computer, "All addresses" (decisions 8 and 9); on a phone the
    // first inbox, as before, until the phone's mailbox (part 5).
    // Mail opens on "All addresses", on a computer and a phone (§4.8, decision 8).
    onAccountsChanged: Qt.callLater(() => {
        if (page.account !== "" || page.boxShown || page.draftsShown || page.accounts.length === 0)
            return
        page.openBox(page.fromLink && page.reading)
    })

    // A message filed away leaves the folder: the reader closes with it.
    onShownChanged: {
        if (!page.searchOpen && !page.boxShown && page.openKey !== "" && !page.fromLink && page.shown !== null && page.findItem(page.openKey) === null)
            page.openKey = ""
    }

    // The search's results: a message brought from its server opens; one moved away closes.
    onFoundChanged: {
        if (!page.searchOpen || page.found === null)
            return
        if (page.found.brought && page.found.brought.from === page.bringing) {
            page.bringing = ""
            page.fromLink = false
            page.openKey = page.found.brought.to
        } else if (page.openKey !== "" && !page.fromLink && page.findItem(page.openKey) === null) {
            page.openKey = ""
        }
    }

    // Searching waits for a pause in typing.
    Timer {
        id: searching

        interval: 300
        onTriggered: {
            if (page.boxShown) {
                page.askBoxAgain()
            } else {
                page.folderRows = page.boxPage
                page.sioul.openFolder(page.account, page.folder, page.folderRows, page.query)
            }
        }
    }

    // The search by conditions, too.
    Timer {
        id: searchWait

        interval: 300
        onTriggered: page.sioul.searchMail(searchLoader.item.json(page.listThreads.search === true), false)
    }

    // The room of the columns. Beside a message, the folders stay while the page holds 160
    // points for them, 280 for the list and 480 for the message (question 19); else they are
    // in the head's drop-down (TreeDrop.qml). On a phone, a page of their own.
    readonly property real room: page.width - 2 * page.theme.gap
    readonly property bool treeFits: !page.reading || page.room - 2 * page.theme.gap >= 160 + 280 + 480
    readonly property bool treeShown: !page.window.compact && ((page.treeFits && !page.searchOpen) || page.dragging)
    readonly property real treeWidth: !page.reading ? mailTreeEdge.columnWidth : Math.max(160, Math.min(mailTreeEdge.columnWidth, page.room - 2 * page.theme.gap - 280 - 480))
    readonly property real listWidth: Math.max(280, Math.min(mailListEdge.columnWidth, page.room - (page.treeShown ? page.treeWidth + page.theme.gap : 0) - page.theme.gap - 480))

    // The folders as the tree's lines: each address a source with its colour, its folders as its
    // server ranks them, one inside another by their server names, the rarely used ones under
    // « Autres dossiers ». By path: {account, entry} for a folder, {account} for an address or that fold.
    readonly property string moreFold: "/more"
    readonly property var treeLines: {
        const out = { tops: [], paths: [], at: {} }
        // On a phone, made while the folders' sheet is open (§6).
        if (page.window.compact && !mailTreeDrop.opened)
            return out
        for (const a of page.accounts) {
            const source = encodeURIComponent(a.id)
            out.tops.push({ path: source, label: a.title, icon: "" })
            // Its colour's dot only while « Codage couleur » is on (16x): without it, nothing in its place.
            const look = { dotFolded: a.unread === true, quiet: a.resting === true, fold: true }
            if (page.addressColours)
                look.colour = page.accentOf(a.id)
            out.at[source] = { account: a.id, look: look }
            const place = (entries, under) => {
                const placed = []
                // The shorter names first: a folder is placed before those inside it; then said in the given order.
                for (const f of entries.slice().sort((x, y) => x.name.length - y.name.length)) {
                    const holder = placed.filter(g => g.entry.role !== "inbox" && f.name.startsWith(g.entry.name) && /^[./\\]./.test(f.name.slice(g.entry.name.length))).pop()
                    const path = (holder ? holder.path : under) + "/" + encodeURIComponent(f.name)
                    const title = holder && f.title.startsWith(holder.entry.title) ? f.title.slice(holder.entry.title.length + 1) || f.title : f.title
                    placed.push({ path: path, entry: f })
                    out.at[path] = { account: a.id, entry: f, look: { title: title, icon: f.icon, dot: f.unread === true, cloud: !f.kept, quiet: !f.kept } }
                }
                for (const f of entries)
                    out.paths.push(placed.find(g => g.entry === f).path)
            }
            place(a.folders, source)
            if (a.more.length > 0) {
                const more = source + "/" + encodeURIComponent(page.moreFold)
                out.paths.push(more)
                out.at[more] = { account: a.id, look: { title: page.sioul.text("ui-more-folders"), fold: true, quiet: true } }
                place(a.more, more)
            }
        }
        return out
    }
    // The tree's line of what the page shows; none while every address rests.
    readonly property string treePath: page.draftsShown ? "/drafts" : page.boxShown ? "" : Object.keys(page.treeLines.at).find(p => page.treeLines.at[p].entry && page.treeLines.at[p].account === page.account && page.treeLines.at[p].entry.name === page.folder) || "/nothing"
    onTreePathChanged: mailTree.show(page.treePath)

    function treeEntry(path) {
        const at = page.treeLines.at[path]
        return at && at.entry ? at.entry : null
    }

    // An act of the tree: a name or a place asked in the one dialog, done on the server; the
    // copy kept here or not, and a delete, asked as before.
    function folderAct(act, path) {
        const at = page.treeLines.at[path]
        if (act === "make")
            folderAsk.ask("make", "", path)
        else if (act === "rename")
            folderAsk.ask("rename", path)
        else if (act === "move")
            folderAsk.ask("move", path, encodeURIComponent(at.account))
        else if (act === "delete")
            deleteDialog.now().ask(at.account, at.entry)
        else if (act === "keep")
            page.say(page.sioul.keepFolder(at.account, at.entry.name, true))
        else if (act === "forget")
            forgetDialog.now().ask(at.account, at.entry)
    }
    // A folder put inside another of its address, or at its first level.
    function moveFolder(path, into) {
        const inside = page.treeEntry(into)
        page.sioul.renameMailFolder(page.treeLines.at[path].account, page.treeEntry(path).name, inside ? inside.name : "", true)
    }

    readonly property alias folderAsk: folderAsk
    // A folder's deletion asked once (its messages to the address's trash): for the window's tests.
    readonly property alias folderDeleteAsk: deleteDialog

    FolderTree {
        id: mailTree

        objectName: "mailTree"
        parent: mailTreeDrop.folded ? mailTreeDrop.room : treeSlot
        anchors.fill: parent
        visible: page.accounts.length > 0
        sioul: page.sioul
        theme: page.theme
        all: page.sioul.text("mailbox-title")
        allIcon: "mail-folder-inbox"
        // Drafts written here, kept until sent: only when there are some.
        virtuals: page.drafts.length > 0 ? [{ path: "/drafts", label: page.sioul.text("ui-drafts-here"), icon: "document-edit" }] : []
        tops: page.treeLines.tops
        folders: page.treeLines.paths
        ordered: true
        look: path => page.treeLines.at[path] ? page.treeLines.at[path].look : null
        // The first address that is not resting open at first.
        opensFirst: path => {
            const first = page.accounts.find(a => !a.resting)
            return first !== undefined && encodeURIComponent(first.id) === path
        }
        keptAs: "mail-folder"
        keepsLine: false
        makes: page.accounts.length > 0
        makesIn: path => page.treeLines.at[path] !== undefined && (page.treeEntry(path) !== null || path.indexOf("/") < 0)
        // At the top of the address where you are, else of the first that is not resting.
        newPlace: encodeURIComponent(page.account || (page.accounts.find(a => !a.resting) || page.accounts[0] || { id: "" }).id)
        own: path => page.treeEntry(path) !== null && page.treeEntry(path).role === "other"
        movesTo: (path, into) => page.treeLines.at[into] !== undefined && page.treeLines.at[path].account === page.treeLines.at[into].account
        extras: path => {
            const entry = page.treeEntry(path)
            if (entry === null || entry.role === "inbox")
                return []
            return [entry.kept ? { id: "forget", text: page.sioul.text("folder-forget") } : { id: "keep", text: page.sioul.text("folder-keep") }]
        }
        onChosen: path => {
            if (path === "")
                page.openBox(false)
            else if (path === "/drafts")
                page.openDrafts()
            else
                page.openFolder(page.treeLines.at[path].account, page.treeEntry(path).name)
        }
        onAsked: (act, path) => page.folderAct(act, path)
        onMoved: (path, into) => page.moveFolder(path, into)
        // Messages dropped on a folder move there, from this address or another.
        takes: ["sioul-mail"]
        takesOn: path => page.treeEntry(path) !== null
        onTook: into => page.dropOn(page.treeLines.at[into].account, page.treeEntry(into).name)

        // On a phone, the mailbox's filter in the folders' sheet, made only
        // while it shows (§6): the areas ticked, then each address switched
        // on or off, within 412 points.
        Loader {
            active: page.window.compact && mailTreeDrop.opened && page.boxShown && page.box !== null && page.box.filter !== null
            visible: active
            Layout.fillWidth: true
            Layout.leftMargin: 22
            Layout.bottomMargin: 8

            sourceComponent: ColumnLayout {
                objectName: "mailboxFilterSheet"
                spacing: 0

                AreaDrop {
                    objectName: "sheetAreas"
                    view: "mail"
                    sioul: page.sioul
                    theme: page.theme
                    shown: page.box ? page.box.filter : null
                    onTicked: areas => page.tickAreas(areas)
                    onHoursKept: page.areasAsHours()
                }
                TopicFilter {
                    id: sheetTopics

                    objectName: "sheetTopics"
                    visible: page.boxTopics.length > 0 || sheetTopics.topics.length > 0
                    sioul: page.sioul
                    theme: page.theme
                    chosen: page.boxTopics
                    onPicked: topic => page.chooseTopic(topic)
                }
                Repeater {
                    model: page.box && page.box.addresses ? page.box.addresses : []

                    delegate: RowLayout {
                        id: addressLine

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 6

                        AddressMark {
                            mark: addressLine.modelData
                            hollow: addressLine.modelData.on === false
                        }
                        CheckBox {
                            id: addressBox

                            objectName: "addressBox:" + addressLine.modelData.account
                            Layout.fillWidth: true
                            text: page.theme.plain(addressLine.modelData.title)
                            checked: addressLine.modelData.on !== false
                            onToggled: {
                                page.switchAddress(addressLine.modelData.account, addressBox.checked)
                                addressBox.checked = Qt.binding(() => addressLine.modelData.on !== false)
                            }
                        }
                    }
                }
            }
        }
    }

    TreeDialog {
        id: folderAsk

        objectName: "mailFolderAsk"
        sioul: page.sioul
        theme: page.theme
        top: false
        // A folder moves inside its address.
        places: folderAsk.mode === "move" ? mailTree.places.filter(p => mailTree.movesTo(folderAsk.path, p.path)) : mailTree.places
        nameOf: path => mailTree.nameOf(path)
        onActed: (mode, path, name, into) => {
            if (mode === "make") {
                const inside = page.treeEntry(into)
                page.sioul.createFolder(page.treeLines.at[into].account, name, inside ? inside.name : "")
            } else if (mode === "rename")
                page.sioul.renameMailFolder(page.treeLines.at[path].account, page.treeEntry(path).name, name, false)
            else
                page.moveFolder(path, into)
            folderAsk.close()
        }
    }

    // The border between the folders and the list (16 December 2026), which drags (CardEdge.qml):
    // the folders between 160 and 400 points, kept on this device per size of the window.
    CardEdge {
        id: mailTreeEdge

        objectName: "treeEdge"
        visible: page.treeShown && !page.window.compact
        x: columns.x + treeSlot.x + treeSlot.width + columns.spacing / 2 - width / 2
        y: columns.y
        height: columns.height
        sioul: page.sioul
        theme: page.theme
        side: "right"
        lined: true
        keyBase: "pane-width.mail.tree"
        least: 160
        most: 400
        naturalWidth: 240
        areaWidth: page.width
        windowWidth: page.Window.window ? page.Window.window.width : page.width
        name: page.sioul.text("column-width")
        help: page.sioul.text("column-width-help")
    }

    // The border between the list and the message beside it, which drags too.
    Loader {
        id: mailListEdge

        // The list's width beside a message, as dragged; its first width until the border is made.
        readonly property real columnWidth: mailListEdge.item ? mailListEdge.item.columnWidth : 440

        // Never on a phone, whose page keeps within its objects.
        active: !page.window.compact
        visible: page.reading && mailListEdge.active
        x: columns.x + listColumn.x + listColumn.width + columns.spacing / 2 - width / 2
        y: columns.y
        height: columns.height

        sourceComponent: Component {
            CardEdge {
                objectName: "listEdge"
                sioul: page.sioul
                theme: page.theme
                side: "right"
                keyBase: "pane-width.mail.list"
                least: 280
                most: 640
                naturalWidth: 440
                areaWidth: page.width
                windowWidth: page.Window.window ? page.Window.window.width : page.width
                name: page.sioul.text("column-width")
                help: page.sioul.text("column-width-help")
            }
        }
    }

    RowLayout {
        id: columns

        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // The folders' column (FolderTree.qml, below); no address at all, said in its place.
        Item {
            id: treeSlot

            visible: page.treeShown
            Layout.fillHeight: true
            Layout.fillWidth: page.window.compact
            // As wide as the search, whose place it takes during a drag: the list does not move.
            Layout.preferredWidth: page.searchOpen ? 290 : page.treeWidth

            Label {
                visible: page.accounts.length === 0
                width: parent.width
                text: page.sioul.text("ui-no-mail-accounts")
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
        }

        // The search by conditions, in the folders' place: made when first asked for.
        Loader {
            id: searchLoader

            active: page.searchMade
            visible: page.searchOpen && (page.window.compact ? page.searchFormShown && !page.reading : !page.reading && !page.dragging)
            Layout.fillHeight: true
            Layout.fillWidth: page.window.compact
            Layout.preferredWidth: 290

            sourceComponent: Component {
                MailSearch {
                    sioul: page.sioul
                    theme: page.theme
                    compact: page.window.compact
                    filterOffered: typeof page.window.newFilterFrom === "function"
                    onChanged: now => page.runSearch(now)
                    onClearRequested: page.closeSearch()
                    onShowRequested: page.searchFormShown = false
                    onFilterRequested: conditions => page.window.newFilterFrom(conditions)
                }
            }
        }

        // Quiet time, and only work addresses: nothing opens by itself.
        Label {
            // On a phone, the bar's folders still open an account.
            visible: page.allResting && !page.searchOpen
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: page.theme.gap
            text: page.sioul.text(page.window.moment.sleep === true ? "mail-rest" : "mail-resting")
            wrapMode: Text.Wrap
            color: page.theme.muted
        }

        // The folder's messages, or the drafts.
        ColumnLayout {
            id: listColumn

            visible: !(page.allResting && !page.searchOpen) && !(page.window.compact && (page.reading || (page.searchOpen && page.searchFormShown)))
            Layout.fillHeight: true
            Layout.fillWidth: !page.reading
            Layout.minimumWidth: 0
            // Alone, the room the folders leave (its rows' widths never widen the page); beside a message, its own width.
            Layout.preferredWidth: !page.reading ? 0 : page.listWidth
            Layout.maximumWidth: page.reading && !page.window.compact ? page.listWidth : Number.POSITIVE_INFINITY
            spacing: 8

            // On a phone, and over a search's results: the way back and the view's name, a
            // drop-down of the views (the tree's lines).
            RowLayout {
                // On a phone the window's bar says where you are: this row for a search's results alone.
                visible: page.searchOpen
                Layout.fillWidth: true
                spacing: 8

                ActionButton {
                    visible: page.reading
                    theme: page.theme
                    compact: true
                    iconName: "go-previous"
                    label: page.sioul.text(page.searchOpen ? "search-back" : "ui-folders")
                    onClicked: page.leaveMessage()
                }
                // A phone: back to the search's fields (the view chooser, 9 December 2026); the
                // folders are the window's bar's sheet.
                ActionButton {
                    objectName: "mailViewsBack"
                    visible: page.window.compact && !page.reading && page.searchOpen
                    theme: page.theme
                    compact: true
                    iconName: "system-search"
                    label: page.sioul.text("search-change")
                    onClicked: page.searchFormShown = true
                }
                // What the list shows, its name a dropdown: the same choices as the
                // computer's column, in its order and with its words.
                BareButton {
                    id: viewTitle

                    objectName: "mailTitleButton"
                    Layout.fillWidth: true
                    // On a phone, the room left, its words cut: the title never widens the row.
                    Layout.preferredWidth: page.window.compact ? 0 : -1
                    flat: true
                    leftPadding: 4
                    rightPadding: 4
                    Accessible.name: page.sioul.textWith("mail-view-choose", "view", page.viewTitle)
                    ToolTip.visible: hovered
                    ToolTip.text: page.sioul.text("mail-view-choose-tip")
                    ToolTip.delay: 600
                    onClicked: viewMenu.now().show(viewTitle)

                    contentItem: RowLayout {
                        spacing: 6

                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.preferredWidth: page.window.compact ? 0 : -1
                            spacing: 0

                            Label {
                                objectName: "mailTitle"
                                Layout.fillWidth: true
                                text: page.viewTitle
                                textFormat: Text.PlainText
                                font.pixelSize: 19
                                elide: Text.ElideRight
                                color: page.theme.text
                            }
                            Label {
                                visible: !page.draftsShown && !page.searchOpen && !page.boxShown
                                Layout.fillWidth: true
                                text: page.accountTitle(page.account) || page.account
                                textFormat: Text.PlainText
                                font.pixelSize: 12
                                elide: Text.ElideRight
                                color: page.theme.muted
                            }
                        }
                        Caret {
                            Layout.alignment: Qt.AlignVCenter
                            text: "▾"
                            color: page.theme.muted
                        }
                    }
                }
            }

            // The views' one head (ViewHead.qml): Chercher, the view (Tout, Non lus, Envoyés,
            // Indésirables, Usurpations: one at a time), Domaine, Catégorie, Adresses,
            // « Plus de critères… » (the search by conditions); at the end, apart, the order (by
            // date, by category) and « Par conversation », then ⚙. A selection takes the tools' place with its
            // acts, « État ▾ » among them. Beside an open message, or on a phone, the tools
            // fold to Chercher and « Filtres ».
            ViewHead {
                id: mailHead

                objectName: "mailHead"
                visible: !page.draftsShown && !page.searchOpen
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "mail#in-short"
                manualAbout: page.sioul.text("ui-mail")
                searchText: page.query
                filtersSet: page.boxListed ? (page.boxChip !== "all" ? 1 : 0) + (page.boxTopics.length > 0 ? 1 : 0) + (mailAddresses.visible && page.addressesOff > 0 ? 1 : 0) + (mailAreas.visible && mailAreas.isSet ? 1 : 0) : 0
                selectable: page.listItems.length > 0
                selectionCount: page.selectedKeys.length
                selectionTotal: page.listItems.filter(i => page.rowShown(i)).length
                onSearched: words => {
                    page.query = words
                    searching.restart()
                }
                onNewAsked: page.window.showNewMenu(mailHead.toolsLine)
                onSelectAsked: page.choosing = true
                onLetGo: page.clearSelection()
                onSelectEverything: page.selectAll()
                onShowAll: {
                    page.boxChip = "all"
                    page.boxTopics = []
                    for (const one of (page.box ? page.box.addresses : []))
                        if (one.on === false)
                            page.sioul.switchMailAddress(one.account, true)
                    page.sioul.tickMailAreas("work+admin+household+leisure")
                    page.filterAgain()
                }
                // Where you are, the folders behind it, while a message leaves them no column.
                navigation: TreeDrop {
                    id: mailTreeDrop

                    objectName: "mailTreeDrop"
                    sioul: page.sioul
                    theme: page.theme
                    tree: mailTree
                    folded: page.window.compact || (page.reading && !page.treeShown && !page.searchOpen)
                    // On a phone the window's bar draws its button (`barTree`).
                    ownButton: !page.window.compact
                    // What Chercher, « Filtres » and ⋮ leave on the folded line.
                    most: Math.max(96, mailHead.width - 270)
                }
                settings: SettingsButton {
                    id: mailSettings

                    sioul: page.sioul
                    theme: page.theme
                    view: "mail"
                }
                // The order, and « Par conversation » ticked in its list (the views' one head: never a
                // button of its own, which made the line fold in a 1600-point window).
                sort: SortDrop {
                    objectName: "mailSort"
                    sioul: page.sioul
                    theme: page.theme
                    offersReverse: false
                    options: [{ id: "date", text: page.sioul.text("view-sort-date") }].concat(page.boxListed ? [{ id: "topic", text: page.sioul.text("view-sort-category") }] : [])
                    chosen: page.byTopic && page.boxListed && !page.threadsOn ? "topic" : "date"
                    extras: [{ id: "threads", text: page.sioul.text("set-mail-threads"), checked: page.threadsOn }]
                    onPicked: id => page.chooseOrder(id)
                    onExtraToggled: (id, on) => page.chooseThreads(on)
                }
                selectionActs: [
                    Button {
                        text: page.sioul.text("ui-mark-read")
                        onClicked: page.actOnSelection("read")
                    },
                    Button {
                        visible: page.listRole !== "archive"
                        text: page.sioul.text("ui-archive")
                        onClicked: page.actOnSelection("archive")
                    },
                    Button {
                        text: page.listRole === "trash" ? page.sioul.text("ui-delete-for-good") : page.sioul.text("ui-trash")
                        onClicked: page.actOnSelection("trash")
                    },
                    Button {
                        text: page.sioul.text("ui-move-to")
                        onClicked: page.askMove(page.selectedKeys)
                    },
                    Button {
                        id: topicChosen

                        objectName: "selectionTopic"
                        text: page.sioul.text("view-filter-category")
                        onClicked: page.askTopic(topicChosen, page.selectedKeys, null)
                    },
                    // Légitime, Usurpé, Indésirable: the rows' own three states, for every row chosen.
                    Button {
                        id: standingChosen

                        objectName: "selectionStanding"
                        text: page.sioul.text("view-filter-state") + " ▾"
                        onClicked: standingMenu.popup(standingChosen, 0, standingChosen.height)

                        SioulMenu {
                            id: standingMenu

                            Repeater {
                                model: ["legitimate", "usurped", "spam"]

                                delegate: MenuItem {
                                    required property string modelData

                                    objectName: "standing:" + modelData
                                    text: page.sioul.text("standing-" + modelData)
                                    onTriggered: page.standSelection(modelData)
                                }
                            }
                        }
                    }
                ]

                // One view at a time, in the mailbox (a folder is its own view).
                FilterDrop {
                    objectName: "mailView"
                    visible: page.boxListed
                    sioul: page.sioul
                    theme: page.theme
                    kind: "mail"
                    name: page.sioul.text("mailbox-chip-all")
                    multi: false
                    alwaysValue: true
                    options: ["all", "unread", "sent", "spam", "forged"].map(c => ({ id: c, text: page.sioul.text("mailbox-chip-" + c) }))
                    chosen: [page.boxChip]
                    usual: ["all"]
                    onPicked: ids => page.chooseChip(ids[0])
                }
                // What shows: every area until you tick others, at any hour (docs/areas.md).
                AreaDrop {
                    id: mailAreas

                    objectName: "mailboxAreas"
                    // A phone's is in the folders' sheet, until the shared tree's sheet replaces it.
                    visible: !page.window.compact && page.boxListed && page.box !== null && page.box.filter !== null
                    view: "mail"
                    sioul: page.sioul
                    theme: page.theme
                    shown: page.box ? page.box.filter : null
                    onTicked: areas => page.tickAreas(areas)
                    onHoursKept: page.areasAsHours()
                }
                // The categories' filter, once there are categories.
                TopicFilter {
                    objectName: "mailboxTopics"
                    visible: page.boxListed && (page.boxTopics.length > 0 || page.topicsCount > 0)
                    sioul: page.sioul
                    theme: page.theme
                    chosen: page.boxTopics
                    onPicked: topic => page.chooseTopic(topic)
                }
                // The addresses shown, ticked together: one switched off leaves the list.
                FilterDrop {
                    id: mailAddresses

                    objectName: "mailAddresses"
                    visible: !page.window.compact && page.boxListed && page.box !== null && page.box.addresses.length > 1
                    sioul: page.sioul
                    theme: page.theme
                    kind: "addresses"
                    name: page.sioul.text("view-filter-addresses")
                    options: page.box ? page.box.addresses.map(a => ({ id: a.account, text: a.title })) : []
                    usual: page.box ? page.box.addresses.map(a => a.account) : []
                    chosen: page.box ? page.box.addresses.filter(a => a.on !== false).map(a => a.account) : []
                    onPicked: ids => {
                        for (const one of (page.box ? page.box.addresses : [])) {
                            const on = ids.indexOf(one.account) >= 0
                            if (on !== (one.on !== false))
                                page.sioul.switchMailAddress(one.account, on)
                        }
                        page.filterAgain()
                    }
                }
                // The search by conditions: who sent it, to whom, when, what it says or carries.
                // Its own criteria in its list (17 December 2026: it opened the search by
                // conditions, a mode of its own, instead of narrowing the list).
                MoreCriteria {
                    objectName: "mailMore"
                    sioul: page.sioul
                    theme: page.theme
                    setCount: page.boxMarks.length

                    Repeater {
                        model: [{ id: "flagged", key: "mail-more-flagged" }, { id: "attachments", key: "mail-more-attachments" }, { id: "answered", key: "mail-more-answered" }]

                        CheckBox {
                            required property var modelData

                            objectName: "mailMark:" + modelData.id
                            text: page.sioul.text(modelData.key)
                            checked: page.boxMarks.indexOf(modelData.id) >= 0
                            onToggled: page.toggleMark(modelData.id, checked)
                        }
                    }
                }
            }
            Label {
                visible: !page.draftsShown && (page.searchOpen ? page.found !== null && page.found.sentence !== "" : page.boxShown ? page.box !== null && page.box.sentence !== "" : page.shown !== null && page.shown.sentence !== "")
                Layout.fillWidth: true
                text: page.searchOpen ? (page.found ? page.found.sentence : "") : page.boxShown ? (page.box ? page.box.sentence : "") : page.shown ? page.shown.sentence : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.searchOpen ? page.theme.text : page.theme.muted
            }
            // What the search found, here and on the servers, in words.
            Label {
                visible: page.searchOpen && page.found !== null && page.found.status !== ""
                Layout.fillWidth: true
                text: page.found ? page.found.status : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            // A message read, moved or deleted, here or elsewhere, a page more: the list keeps its
            // place (ListPlace.qml); another folder or search starts at its top.
            // Where each list was, given back when Mail is made again (`keptState`): in memory only.
            KeptScroll {
                id: folderScroll

                sioul: page.sioul
                writes: false
                view: list
            }
            KeptScroll {
                id: boxScroll

                sioul: page.sioul
                writes: false
                view: boxList
            }
            ListPlace {
                id: folderPlace

                view: list
                // The mailbox draws its own rows (`boxList`): none made here meanwhile.
                source: page.boxListed ? [] : page.folderItems.map(page.folderRowOf)
                scope: [page.boxListed, page.searchOpen, page.account, page.folder, page.query]
            }
            ListView {
                id: list

                objectName: "folderList"
                visible: !page.draftsShown && !page.boxListed
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 0
                model: folderPlace.rows
                ScrollBar.vertical: ScrollBar {}
                // The list's end in sight: the folder's next page, while it holds more;
                // the rows come back where they were.
                onAtYEndChanged: {
                    if (list.atYEnd)
                        page.folderMoreRows()
                }
                onCountChanged: {
                    page.focusAgain()
                    if (list.atYEnd)
                        Qt.callLater(page.folderMoreRows)
                }
                // This Escape is the field's, before the card's or the page's beside it.
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Escape && page.selectedKeys.length > 0)
                        event.accepted = true
                }
                Keys.onPressed: event => {
                    if (event.matches(StandardKey.SelectAll)) {
                        page.selectAll()
                        event.accepted = true
                    } else if (event.key === Qt.Key_Escape && page.selectedKeys.length > 0) {
                        page.clearSelection()
                        event.accepted = true
                    }
                }

                // The mailbox's own rows (one row for both lists, 11 December 2026),
                // each folder row put in their shape (`folderRowOf`).
                delegate: page.window.compact ? twoLines : oneLine
            }

            // The mailbox: its rows under their days, one line each on a
            // computer, two on a phone (§4.4); the rows its own (`mailbox::page`,
            // by pages of sixty: `applyBoxPage`), the selection, the menu and the
            // drag as a folder's. One ListView reusing its rows (§6).
            ListPlace {
                id: boxPlace

                view: boxList
                rows: boxModel
            }
            ListView {
                id: boxList

                objectName: "mailboxList"
                visible: page.boxListed
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 0
                model: page.boxListed ? boxModel : null
                reuseItems: true
                delegate: page.window.compact ? twoLines : oneLine
                ScrollBar.vertical: ScrollBar {}
                // The list's end in sight: its next page, while the window holds more.
                onAtYEndChanged: {
                    if (boxList.atYEnd)
                        page.boxMoreRows()
                }
                onCountChanged: {
                    page.focusAgain()
                    if (boxList.atYEnd)
                        Qt.callLater(page.boxMoreRows)
                }
                // This Escape is the field's, before the card's or the page's beside it.
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Escape && page.selectedKeys.length > 0)
                        event.accepted = true
                }
                Keys.onPressed: event => {
                    if (event.matches(StandardKey.SelectAll)) {
                        page.selectAll()
                        event.accepted = true
                    } else if (event.key === Qt.Key_Escape && page.selectedKeys.length > 0) {
                        page.clearSelection()
                        event.accepted = true
                    }
                }

                section.property: "day"
                section.delegate: Label {
                    required property string section

                    width: boxList.width - 12
                    topPadding: 10
                    bottomPadding: 4
                    leftPadding: 10
                    text: section
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: page.theme.muted
                }
            }

            // Drafts written here: a click opens one again. One sent or deleted: the list keeps its
            // place (ListPlace.qml).
            ListPlace {
                id: draftsPlace

                view: draftList
                source: page.drafts
                key: "id"
            }
            ListView {
                id: draftList

                visible: page.draftsShown
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 2
                model: draftsPlace.rows

                delegate: ItemDelegate {
                    id: draftRow

                    required property var modelData

                    width: draftList.width - 12
                    padding: 10
                    Accessible.name: [draftRow.modelData.to, draftRow.modelData.subject].filter(t => !!t).join(", ")
                    onClicked: page.window.openDraft(draftRow.modelData.id)

                    background: Rectangle {
                        color: draftRow.hovered ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                        border.color: draftRow.visualFocus ? page.theme.focus : "transparent"
                    }

                    contentItem: ColumnLayout {
                        spacing: 3

                        RowLayout {
                            spacing: 8

                            Label {
                                Layout.fillWidth: true
                                text: draftRow.modelData.to
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: page.theme.text
                            }
                            Label {
                                text: draftRow.modelData.date
                                textFormat: Text.PlainText
                                color: page.theme.muted
                                font.pixelSize: 13
                            }
                            Button {
                                flat: true
                                text: page.sioul.text("ui-discard")
                                onClicked: page.sioul.discard(draftRow.modelData.id)
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            text: draftRow.modelData.subject
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: page.theme.text
                        }
                    }
                }
            }
        }

        // The reader is made with the first message opened, then kept; on a
        // phone, while a message is open only: the list's page keeps within
        // its objects (§6), the reader made again at the next.
        Loader {
            id: readerLoader

            active: page.readerMade && (!page.window.compact || page.reading)
            visible: page.reading && readerLoader.item !== null && readerLoader.item.showing
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: 0
            // No margin around the card (card-unity, 24 December 2026): it leaves the page's on its top,
            // right and bottom, and a phone's on its left too, where it stands alone; beside the list,
            // the row's gap stays between them, the card's line marking its edge (Reader.qml).
            Layout.topMargin: -page.theme.gap
            Layout.bottomMargin: -page.theme.gap
            Layout.rightMargin: -page.theme.gap
            Layout.leftMargin: page.window.compact ? -page.theme.gap : 0

            sourceComponent: Component {
                Reader {
                    id: reader

                    objectName: "mailReader"
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    key: page.openKey
                    item: page.opened
                    answer: page.answer
                    onCloseRequested: page.leaveMessage()
                }
            }
        }
    }

    // What is being dragged, under the pointer.
    Rectangle {
        id: ghost

        visible: page.dragging
        z: 10
        width: ghostLabel.implicitWidth + 24
        height: ghostLabel.implicitHeight + 12
        radius: page.theme.radius
        color: page.theme.accent
        Drag.active: page.dragging
        Drag.keys: ["sioul-mail"]
        Drag.hotSpot.x: 0
        Drag.hotSpot.y: 0

        Label {
            id: ghostLabel

            anchors.centerIn: parent
            text: page.sioul.textWith("ui-drag-count", "n", String(page.dragKeys.length))
            color: page.theme.accentText
        }
    }

    Later {
        id: moveDialog

        sourceComponent: Component {
            MoveDialog {
                id: moveDialogForm

                sioul: page.sioul
                theme: page.theme
                fromAccount: page.moveFromAccount
                fromFolder: page.moveFromFolder
                window: page.window
                onChosen: (account, folder) => {
                    page.focusAt = page.moveAt
                    page.dropOn(account, folder)
                }
            }
        }
    }

    // Right click on a message: what is not in view.
    // Not kept here: the copy goes, the server keeps everything.
    Later {
        id: forgetDialog

        sourceComponent: Component {
            SafeDialog {
                id: forgetDialogForm

                property string account: ""
                property var folder: null

                function ask(account, folder) {
                    forgetDialogForm.account = account
                    forgetDialogForm.folder = folder
                    forgetDialogForm.open()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(440, (parent ? forgetDialogForm.roomWidth : 440) - 2 * page.theme.gap)
                title: forgetDialogForm.folder ? page.theme.plain(forgetDialogForm.folder.title) : ""

                header: DialogHead {
                    sioul: page.sioul
                    theme: page.theme
                    title: forgetDialogForm.title
                    closes: false
                }

                contentItem: ScrollView {
                    id: forgetDialogFormScroll

                    contentWidth: availableWidth
                    clip: true

                    Label {
                        width: forgetDialogFormScroll.availableWidth
                        text: page.sioul.text("folder-forget-ask")
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                }

                footer: DialogFoot {
                    sioul: page.sioul
                    theme: page.theme
                    mainText: page.sioul.text("folder-forget")
                    cautious: true
                    onAccepted: forgetDialogForm.accept()
                    onRejected: forgetDialogForm.reject()
                }

                onAccepted: page.say(page.sioul.keepFolder(forgetDialogForm.account, forgetDialogForm.folder.name, false))
            }
        }
    }

    // An empty folder of yours, taken off the server.
    Later {
        id: deleteDialog

        sourceComponent: Component {
            SafeDialog {
                id: deleteDialogForm

                property string account: ""
                property var folder: null

                function ask(account, folder) {
                    deleteDialogForm.account = account
                    deleteDialogForm.folder = folder
                    deleteDialogForm.open()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(440, (parent ? deleteDialogForm.roomWidth : 440) - 2 * page.theme.gap)
                objectName: "mailFolderDeleteAsk"
                title: deleteDialogForm.folder ? page.theme.plain(deleteDialogForm.folder.title) : ""

                header: DialogHead {
                    sioul: page.sioul
                    theme: page.theme
                    title: deleteDialogForm.title
                    closes: false
                }

                contentItem: ScrollView {
                    id: deleteDialogFormScroll

                    contentWidth: availableWidth
                    clip: true

                    Label {
                        width: deleteDialogFormScroll.availableWidth
                        // On Gmail a folder is a label: it goes alone, its messages stay in All Mail.
                        text: page.sioul.text(page.accounts.some(a => a.id === deleteDialogForm.account && a.labels === true) ? "folder-delete-ask-labels" : "folder-delete-ask")
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                }

                footer: DialogFoot {
                    sioul: page.sioul
                    theme: page.theme
                    mainText: page.sioul.text("folder-delete")
                    cautious: true
                    onAccepted: deleteDialogForm.accept()
                    onRejected: deleteDialogForm.reject()
                }

                onAccepted: page.sioul.deleteFolder(deleteDialogForm.account, deleteDialogForm.folder.name)
            }
        }
    }

    // The title's dropdown: the views in the column's order and words (All
    // addresses, Drafts, each address's inbox); on a phone, "All folders…" last,
    // the list of views whole, as the back arrow opens it.
    Later {
        id: viewMenu

        sourceComponent: Component {
            SioulMenu {
                id: viewMenuForm

                // Under the title.
                function show(under) {
                    viewMenuForm.popup(under, 0, under.height)
                }

                // One list of lines: a Repeater's lines land out of order in a menu once
                // their model changes (SitesList.qml).
                Repeater {
                    model: page.viewLines

                    delegate: MenuItem {
                        id: viewLine

                        required property var modelData

                        objectName: "view:" + viewLine.modelData.kind + ":" + (viewLine.modelData.id || "")
                        text: page.theme.plain(viewLine.modelData.text)
                        checkable: viewLine.modelData.kind !== "folders"
                        checked: page.viewChosen(viewLine.modelData)
                        leftPadding: viewLine.modelData.kind === "address" ? 18 : 10
                        // A click toggles a checkable item and breaks its binding: the
                        // tick is bound again, so it follows the view chosen, never the click.
                        onTriggered: {
                            page.chooseView(viewLine.modelData)
                            viewLine.checked = Qt.binding(() => page.viewChosen(viewLine.modelData))
                        }
                        ToolTip.visible: hovered && viewLine.modelData.kind === "threads"
                        ToolTip.text: page.sioul.text("set-mail-threads-help")
                        ToolTip.delay: 600

                        // An address's accent, as its rows show it; above "All folders…", a line.
                        Rectangle {
                            visible: viewLine.modelData.kind === "address" && page.accounts.length > 1 && page.addressColours
                            x: 6
                            anchors.verticalCenter: parent.verticalCenter
                            width: 4
                            height: parent.height - 12
                            radius: 2
                            color: page.accentOf(viewLine.modelData.id || "")
                        }
                        Rectangle {
                            visible: viewLine.modelData.kind === "folders" || viewLine.modelData.kind === "threads"
                            width: parent.width
                            height: 1
                            color: page.theme.line
                        }
                    }
                }
            }
        }
    }

    // A row's menu: what acts on the message itself first, then "For future mail like this
    // one…", then Add ▸ and Link to…, each act once (docs/client.md, "A message's menus";
    // 13 December 2026: "A payment…" stood here and in Add ▸ both). Each entry is named
    // by its act ("act:…", Add's "add:<kind>"), which tst_mailbox.qml checks appears once.
    Later {
        id: rowMenu

        sourceComponent: Component {
            SioulMenu {
                id: rowMenuForm

                property var target: null
                property var source: null
                property int index: -1
                // A rule can start from it: the engine's own judgement, asked as the menu opens
                // (never for mail the Porch holds, nor for a row seen on its server only).
                property bool ruleOffered: false
                property bool helperKnown: false
                // Seen on its server only: what needs it here waits until it is opened.
                readonly property bool remote: rowMenuForm.target !== null && rowMenuForm.target.server === true
                // Its folder's purpose: the folder's, or, for a search's row, its own.
                readonly property string role: rowMenuForm.target && rowMenuForm.target.role ? rowMenuForm.target.role : page.listRole
                // Not read yet: a mailbox's row says it apart from its dot (`read`), which waits for its time.
                readonly property bool unread: rowMenuForm.target !== null && (rowMenuForm.target.read !== undefined ? !rowMenuForm.target.read : rowMenuForm.target.unread === true)
                // What it is now: legitimate, usurped or spam (`mailbox::Row::standing`).
                readonly property string standing: rowMenuForm.target !== null ? (rowMenuForm.target.standing || "legitimate") : ""

                function show(item, index) {
                    // A row gone meanwhile: no menu for another.
                    if (!item)
                        return
                    rowMenuForm.target = item
                    rowMenuForm.index = index
                    rowMenuForm.source = item.server ? null : { uri: item.uri || page.sioul.uriOf("mail", item.key), kind: "mail", key: item.key, title: item.subject, name: item.who, address: item.address, known: false, trust: item.trust_level || "" }
                    rowMenuForm.ruleOffered = !item.server && page.sioul.ruleOffered(item.key)
                    rowMenuForm.helperKnown = page.sioul.helperKnown()
                    rowMenuForm.popup()
                }

                // What the message is, first (the mail rows' design, accepted 16 December 2026): the
                // three states with the card's own words and icons, the current one ticked; each its
                // act with its Undo (`standing::act`). Two gestures; no button on the row.
                Repeater {
                    model: rowMenuForm.remote ? [] : ["legitimate", "usurped", "spam"]

                    delegate: MenuItem {
                        required property string modelData

                        objectName: "state:" + modelData
                        text: page.sioul.text("standing-" + modelData)
                        icon.name: modelData === "usurped" ? "view-private" : modelData === "spam" ? "mail-mark-junk" : "mail-mark-notjunk"
                        checkable: true
                        checked: rowMenuForm.standing === modelData
                        onTriggered: {
                            checked = Qt.binding(() => rowMenuForm.standing === modelData)
                            page.setStanding(rowMenuForm.target, modelData)
                        }
                    }
                }
                MenuSeparator {
                    visible: !rowMenuForm.remote
                    height: visible ? implicitHeight : 0
                }
                // A selection begins here: then a tap chooses (on a touch screen, after a long press).
                MenuItem {
                    objectName: "act:select"
                    visible: rowMenuForm.target !== null && page.selected[rowMenuForm.target.key] !== true
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("ui-select")
                    onTriggered: page.beginChoosing(rowMenuForm.target.key)
                }
                MenuItem {
                    objectName: "act:reply"
                    visible: !rowMenuForm.remote
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("ui-reply")
                    onTriggered: page.window.compose("reply", rowMenuForm.target.key)
                }
                MenuItem {
                    objectName: "act:forward"
                    visible: !rowMenuForm.remote
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("ui-forward")
                    onTriggered: page.window.compose("forward", rowMenuForm.target.key)
                }
                // Once a project says who helps with it (HandOver.qml).
                MenuItem {
                    objectName: "act:forward-helper"
                    visible: !rowMenuForm.remote && rowMenuForm.helperKnown
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("hand-forward")
                    onTriggered: page.window.forwardToHelper(rowMenuForm.target.key)
                }
                // Who wrote it, copied without opening it (the reader copies the name too).
                MenuItem {
                    objectName: "act:copy-sender"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.address || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("copy-sender")
                    onTriggered: {
                        if (page.sioul.copyText(rowMenuForm.target.address))
                            page.sioul.status = page.sioul.text("ui-copied")
                    }
                }
                MenuSeparator {}
                MenuItem {
                    objectName: "act:read"
                    text: rowMenuForm.unread ? page.sioul.text("ui-mark-read") : page.sioul.text("ui-mark-unread")
                    onTriggered: page.actOnRow(rowMenuForm.target, rowMenuForm.unread ? "read" : "unread")
                }
                MenuItem {
                    objectName: "act:flag"
                    text: rowMenuForm.target && rowMenuForm.target.flagged ? page.sioul.text("ui-unflag") : page.sioul.text("ui-flag")
                    onTriggered: page.actOnRow(rowMenuForm.target, rowMenuForm.target.flagged ? "unflag" : "flag")
                }
                MenuItem {
                    objectName: "act:topic"
                    visible: !rowMenuForm.remote
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("topic-menu")
                    onTriggered: page.askTopic(null, [rowMenuForm.target.key], rowMenuForm.target)
                }
                MenuSeparator {}
                MenuItem {
                    objectName: "act:archive"
                    visible: rowMenuForm.role !== "archive"
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("ui-archive")
                    onTriggered: page.actOnRow(rowMenuForm.target, "archive")
                }
                MenuItem {
                    objectName: "act:trash"
                    text: rowMenuForm.role === "trash" ? page.sioul.text("ui-delete-for-good") : page.sioul.text("ui-trash")
                    onTriggered: page.actOnRow(rowMenuForm.target, "trash")
                }
                MenuItem {
                    objectName: "act:move"
                    text: page.sioul.text("ui-move-to")
                    onTriggered: page.askMove(page.selected[rowMenuForm.target.key] ? page.selectedKeys : [rowMenuForm.target.key])
                }
                // Mail like this one, from now on: the rule's editor filled from it (main.qml's `ruleFromMail`).
                MenuItem {
                    objectName: "act:rule"
                    visible: rowMenuForm.ruleOffered
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("mail-rule-like-this")
                    onTriggered: page.window.ruleFromMail(rowMenuForm.target.key)
                }
                MenuSeparator {}
                // Something new made from it: a task, a contract, a payment, its sender as a contact…
                AddMenu {
                    enabled: !rowMenuForm.remote
                    sioul: page.sioul
                    window: page.window
                    source: rowMenuForm.source
                }
                MenuItem {
                    objectName: "act:link"
                    enabled: rowMenuForm.source !== null && rowMenuForm.source.uri !== ""
                    text: page.sioul.text("ui-link-existing")
                    onTriggered: page.window.linkFrom(rowMenuForm.source)
                }
            }
        }
    }

    // The whole of a cut label, and what a sign or a mark means: one tooltip for the list (WholeTip.qml).
    WholeTip {
        id: rowTip
    }

    // The mailbox's rows (§4.4, §6). Both read their row from `boxModel`, act
    // on it as `boxRows` gives it, and draw the marks as text, the dot, who,
    // the subject, the quiet marks and the time.
    ListModel {
        id: boxModel
    }

    // Its words for screen readers: a row has no text of its own. Its address
    // where several mix; its check's word after who ("forged" is its quiet word).
    function boxRowWords(row) {
        const marks = row.marks && page.box !== null ? row.marks.split(",").map(i => (page.box.addresses[Number(i)] || {}).title).filter(t => !!t) : page.mixed && row.account ? [page.accountTitle(row.account)] : []
        // What its sign or its struck name says, in words, whatever is drawn (accessible names, question 22).
        const state = row.standing === "usurped" ? page.sioul.text("standing-usurped") : row.standing === "spam" ? page.sioul.text("standing-spam") : ""
        const waits = row.waits ? page.sioul.text("mail-row-waits") : ""
        const asks = row.asks ? page.sioul.text("mail-asks-" + row.asks) : ""
        return marks.concat([state, row.who, row.subject, waits]).concat(page.rowMarkWords(row)).concat([asks, page.rowWord(row), row.time]).filter(t => !!t).join(", ")
    }

    // The page's own row for a drawn row, by its key, never by its place: a
    // folder's list shows its new rows a moment later than the page has them
    // (ListPlace.qml, held while the list moves), and a row's menu or its Spam
    // and Not spam must act on the message it draws (review S6). Null once gone.
    function rowOf(row) {
        if (!row || !row.key)
            return null
        return page.listItems.find(r => r.key === row.key) || null
    }

    // A row's own data, as a plain object: a folder's array gives its object
    // (`modelData`); the mailbox's ListModel its roles, copied here, each read so
    // that a role changed in place makes the copy again. Never the model's own
    // object kept: a `var` holding one reads null once the list lets it go, and
    // the row's bindings with it. A delegate on its way out: an empty row.
    function rowItemOf(model) {
        if (!model)
            return page.noRow
        if (model.key === undefined)
            return model.modelData ? model.modelData : page.noRow
        const row = {}
        for (const role in page.noRow)
            row[role] = model[role] === undefined ? page.noRow[role] : model[role]
        return row
    }

    readonly property var noRow: ({ key: "", keys: "", uri: "", account: "", folder: "", role: "", who: "", address: "", subject: "", day: "", time: "", unread: false, read: false, flagged: false, answered: false, attachments: false, hostile: false, trust_level: "own", trust: "", checks: "", spam: "", flag: "", marks: "", server: false, place: "", topic: "", topic_id: "", topic_why: "", topic_from: "", thread: "", size: 1, member: false, face: "", undelivered: "", standing: "legitimate", origin: "", unconfirmed: "", waits: false, asks: "" })

    // A folder's or a search's row (`view::MailItem`) in the mailbox's row's
    // shape (`boxRowOf`): both lists draw it with one row (oneLine, twoLines).
    function folderRowOf(item) {
        return {
            key: item.key, keys: "", uri: item.uri || "", account: item.account || page.account, folder: item.folder || page.folder, role: item.role || "",
            who: item.who || "", address: item.address || "", subject: item.subject || "", day: "", time: item.date || "",
            unread: item.unread === true, read: item.read === true, flagged: item.flagged === true, answered: item.answered === true,
            attachments: item.attachments === true, hostile: item.hostile === true, trust_level: item.trust_level || "",
            // A folder's `spam` is your filter's or your provider's quiet word on a message where it lies:
            // the mailbox's `flag` (`view::MailItem::spam`); a message in Junk says it by its state.
            trust: item.trust || "", checks: item.checks || "", spam: "", flag: item.spam || "", marks: "", server: item.server === true, place: item.place || "",
            topic: item.topic || "", topic_id: item.topic_id || "", topic_why: item.topic_why || "", topic_from: item.topic_from || "",
            thread: item.thread || "", size: item.size || 1, member: item.member === true, face: item.face || "",
            undelivered: item.undelivered || "", standing: item.standing || "legitimate", origin: item.origin || "",
            unconfirmed: item.unconfirmed || "", waits: item.waits === true, asks: item.asks || ""
        }
    }

    // ---- The rows (the mail rows' design, accepted 16 December 2026) ----

    // The pictures shown beside the rows (Settings ▸ Display ▸ Rows of the lists): in colour, in black and white, or hidden.
    readonly property bool rowPictures: page.theme.rows.pictures !== "hidden"
    // Who's column: 24 % of the row, never under 140 nor over 220 points (question 9).
    function whoWidth(available) {
        return Math.round(Math.min(220, Math.max(140, available * 0.24)))
    }

    // ---- A conversation drawn as a tree (29 December 2026) ----
    // While the list shows conversations (« Par conversation »), a conversation's first row holds its
    // arrow and how many it holds at the end of who's column (on a phone and in a narrow list, before
    // the hour); unfolded, its other rows hang under its picture (`TreeLine`), a step to the right.
    // Any other row is as with conversations off: no room is kept for either (the owner's word of
    // 30 December 2026). The step is taken out of who's width, so that the subjects stay in line.
    readonly property bool leadShown: page.threadsOn
    // The arrow and the size: room for two digits in the rows' font, narrower on a phone.
    readonly property real leadWidth: page.leadShown ? Math.ceil(leadMetrics.advanceWidth) + (page.window.compact ? 4 : 10) : 0
    // Where the tree's line goes down, from the row's content: the picture's middle, or the dot's.
    readonly property real treeTrunk: !page.rowPictures ? 3 : page.window.compact ? 18 : 12
    // How far right of its first row a conversation's other row starts: past the line, and a branch.
    readonly property real treeStep: page.leadShown ? page.treeTrunk + (page.window.compact ? 8 : 10) : 0

    TextMetrics {
        id: leadMetrics

        font.family: page.theme.windowFamily !== "" ? page.theme.windowFamily : Application.font.family
        font.pixelSize: 12
        text: "▾ 99"
    }

    // Whether the row at `index` of a list's `rows` (a folder's array, or the mailbox's ListModel)
    // is the last of its conversation: the row after it is none of its conversation's others. Rust
    // gives a conversation's rows together, its first row then the others (`mailbox::by_conversation`,
    // `view::conversations`), and a page never cuts one.
    function closesConversation(rows, index) {
        if (!rows)
            return true
        // The ListView gives a folder's array back as a list of its own, which is no Array: a ListModel is known by `get`.
        const listModel = typeof rows.get === "function"
        const count = listModel ? rows.count : rows.length
        if (!(index + 1 < count))
            return true
        const next = listModel ? rows.get(index + 1) : rows[index + 1]
        return !next || next.member !== true
    }

    // A conversation's other row, for a screen reader: in which conversation, by its first row's subject.
    function conversationWords(row) {
        if (!row || !row.member || !row.thread)
            return ""
        const first = page.listItems.find(r => r.thread === row.thread && r.member !== true)
        return first ? page.sioul.textWith("mail-row-in-conversation", "subject", first.subject || "") : ""
    }

    // Its sign in the picture's place: "usurped", "spam", or "" (a failed check and a filter's doubt have none).
    function signOf(row) {
        return row.standing === "usurped" ? "usurped" : row.standing === "spam" ? "spam" : ""
    }
    // The pictures hidden, no sign: a usurped row's sender is struck through, a spam row's subject (the owner's word of 16 December 2026).
    function struckWho(row) {
        return !page.rowPictures && row.standing === "usurped"
    }
    function struckSubject(row) {
        return !page.rowPictures && row.standing === "spam"
    }
    // Its ink: muted when it can wait, for usurped and unwanted mail, and hostile mail's words.
    function inkOf(row) {
        return row.hostile || row.waits || row.standing === "usurped" || row.standing === "spam" ? page.theme.muted : page.theme.text
    }
    // What a row asks of you (`wiring::asks`, set by the rules): the icon of the place where it is done.
    function askIcon(asks) {
        return asks === "answer" ? page.theme.kindIcons.event : asks === "check" ? page.theme.kindIcons.movement : asks === "use" ? "dialog-password" : ""
    }
    // How far its origin is proven, in words: the confidence ladder's (never drawn on a row).
    function originWords(row) {
        if (row.trust_level === "own" || row.standing === "usurped")
            return ""
        if (row.unconfirmed)
            return page.sioul.text("trust-unconfirmed") + ". " + page.sioul.textWith("trust-unconfirmed-why", "domain", row.unconfirmed)
        return row.origin ? page.sioul.text("trust-origin-" + row.origin) : ""
    }
    // Who's tooltip: the whole name, the real address, then how far its origin is proven (always, cut or not).
    function whoTip(row) {
        return [row.who, row.address && row.address !== row.who ? row.address : "", page.originWords(row)].filter(t => !!t).join("\n")
    }
    // The sign's words: « Usurpé : l'expéditeur n'est pas celui qu'il prétend être », and why; « Indésirable », and who said so.
    function signTip(row) {
        const sign = page.signOf(row)
        if (sign === "usurped")
            return [page.sioul.text("row-sign-usurped"), row.flag || ""].filter(t => !!t).join("\n")
        if (sign === "spam")
            return [page.sioul.text("row-sign-spam"), row.spam || ""].filter(t => !!t).join("\n")
        return ""
    }
    // The subject's tooltip: the whole subject when it is cut, then the start of its text.
    function subjectTip(row, cut) {
        return [cut ? row.subject : "", page.startOf(row)].filter(t => t !== "").join("\n")
    }
    // A mark's word: answered, an attachment, followed, what it asks.
    function markTip(kind, row) {
        return kind === "asks" ? page.sioul.text("mail-asks-" + row.asks) : page.sioul.text(kind === "answered" ? "mail-row-answered" : kind === "attachments" ? "mail-row-attachment" : "mail-row-flagged-tip")
    }

    // Its quiet words: where a search found it ("Inbox · noa@example.com"), then its quiet word.
    function rowWord(row) {
        return [row.place || "", page.quietWord(row)].filter(t => t !== "").join(" · ")
    }

    // The start of a row's text, its subject's tooltip on a computer (11 December 2026):
    // as the file kept here says it (`message_start` in Rust, read on hover, kept for
    // the window's life), plain text; a search's row found on its server only says it
    // is not here, and asks nothing; a hostile message's words stay its own. "" until known.
    property var starts: ({})

    function startOf(row) {
        if (!row || row.hostile)
            return ""
        if (row.server)
            return page.sioul.text("mail-start-not-here")
        return page.starts[row.key] || ""
    }

    function askStart(row) {
        if (!row || row.server || row.hostile || page.window.compact || page.starts[row.key] !== undefined)
            return
        const known = page.sioul.ask("message-start", row.key)
        if (known !== "")
            page.keepStart(row.key, known)
    }

    // Kept for the window's life, two hundred at most (then begun again); "not here"
    // never kept, so that the text is read once it comes (review N5).
    function keepStart(key, words) {
        if (words === page.sioul.text("mail-start-not-here"))
            return
        const next = Object.keys(page.starts).length >= 200 ? {} : Object.assign({}, page.starts)
        next[key] = words
        page.starts = next
    }

    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (key.indexOf("message-start ") === 0)
                page.keepStart(key.slice("message-start ".length), answer)
        }
    }

    // What a row's dot and marks show, in words, for its name (accessibility pass 1: the dot
    // and the icons were the only signal): not read, answered, an attachment, flagged.
    function rowMarkWords(row) {
        return [row.unread ? page.sioul.text("mail-row-unread") : "",
                row.answered ? page.sioul.text("mail-row-answered") : "",
                row.attachments ? page.sioul.text("mail-row-attachment") : "",
                row.flagged ? page.sioul.text("ui-flagged") : ""].filter(t => t !== "")
    }

    // Its one word, only when something disagrees (the mail rows' design, 16 December 2026):
    // « Non remis »; a usurped row's reason; your provider's or your filter's doubt where it
    // lies ("probably not spam"); a doubt of Sioul's on a category, under that category's
    // filter. Never the category's name, never spam's word under its sign.
    function quietWord(row) {
        // Sent and not delivered: said before all (9 December 2026).
        if (row.undelivered)
            return page.sioul.text("mail-undelivered")
        if (row.flag)
            return row.flag
        // A doubt of Sioul's ("maybe") shows only under its topic's filter, as "Perhaps".
        return row.topic_why === "maybe" && page.boxTopics.length > 0 ? page.sioul.textWith("topic-perhaps", "topic", row.topic || "") : ""
    }

    // The category's look for its icon before the subject (Settings ▸ Display ▸ Rows of the
    // lists, « Icône de la catégorie »; docs/looks.md): null when it has none, or for a doubt.
    function topicLook(row) {
        if (!row || !row.topic_id || row.topic_why === "maybe" || row.standing === "spam")
            return null
        return page.theme.tagLook("topic", row.topic_id)
    }

    // A computer's row: one line, its marks, the dot, who, the subject, its quiet marks, the time.
    Component {
        id: oneLine

        StyleItemDelegate {
            id: boxRow

            required property var model
            required property int index
            // Its row: a role of the mailbox's ListModel, or a folder's row as the array holds it.
            readonly property var item: page.rowItemOf(boxRow.model)
            readonly property bool chosen: page.selected[boxRow.item.key] === true
            // Its subject hovered: the start of its text shows, not the marks' words.
            property bool subjectHovered: false
            // Narrow (the list beside an open message): who and the time on its first
            // line, the subject under them, as a phone's row, each readable.
            readonly property bool narrow: boxRow.width < 560
            // A conversation's other row starts a step to the right.
            readonly property real step: boxRow.item.member ? page.treeStep : 0
            // The last row of its conversation: its tree's line ends at its face.
            readonly property bool closing: boxRow.item.member && page.closesConversation(boxRow.ListView.view ? boxRow.ListView.view.model : null, boxRow.index)

            objectName: "mailboxRow:" + boxRow.item.subject
            // Ctrl+Up and Ctrl+Down go from conversation to conversation, while the list shows them.
            inGroups: page.threadsOn
            startsGroup: page.threadsOn && boxRow.item.member !== true
            // Folded inside its conversation: no room taken.
            visible: page.rowShown(boxRow.item)
            height: visible ? implicitHeight : 0
            width: boxRow.ListView.view ? boxRow.ListView.view.width - 12 : 0
            highlighted: page.sameMessage(page.openKey, boxRow.item.key) || boxRow.chosen
            Accessible.name: page.boxRowWords(boxRow.item)
            // A conversation's other row: in which conversation it is. Then the start of its text,
            // asked when the row takes the keyboard's focus, as its tooltip is when the subject is hovered.
            Accessible.description: [page.conversationWords(boxRow.item), page.startOf(boxRow.item)].filter(t => t !== "").join("\n")
            onActiveFocusChanged: {
                if (boxRow.activeFocus)
                    page.askStart(boxRow.item)
            }
            padding: 6
            leftPadding: page.coded ? 12 : 8
            rightPadding: 8
            topInset: 1
            bottomInset: 1
            Keys.onReturnPressed: page.clickRow(boxRow.index, boxRow.item.key, 0)
            Keys.onEnterPressed: page.clickRow(boxRow.index, boxRow.item.key, 0)
            // Space opens it too, as on every other list's row; Ctrl+Space selects it.
            Keys.onSpacePressed: event => page.clickRow(boxRow.index, boxRow.item.key, event.modifiers & Qt.ControlModifier)
            Keys.onPressed: event => {
                if (page.theme.menuKey(event, boxRow))
                    rowMenu.now().show(page.rowOf(boxRow.item), boxRow.index)
                else
                    page.rowKey(event, boxRow.ListView.view, boxRow.index, boxRow.item)
            }
            // Its Delete and its Alt+arrows, not the message's open beside it.
            Keys.onShortcutOverride: event => {
                if (page.rowsKey(event))
                    event.accepted = true
            }

            background: Rectangle {
                color: boxRow.chosen ? page.theme.hover : boxRow.highlighted || boxRow.hovered ? page.theme.surface : "transparent"
                radius: page.theme.radius
                border.color: boxRow.visualFocus ? page.theme.focus : boxRow.chosen ? page.theme.accent : boxRow.highlighted ? page.theme.line : "transparent"
                border.width: boxRow.visualFocus ? 2 : 1

                AccountEdge {
                    objectName: "rowEdge"
                    visible: page.coded
                    color: page.accentOf(boxRow.item.account)
                }
            }

            TapHandler {
                acceptedButtons: Qt.LeftButton
                onTapped: {
                    if (point.modifiers === Qt.NoModifier && !page.choosing && page.onUndelivered(boxRow.item, boxRow, point.position.x, point.position.y, ["rowWord"]))
                        page.openUndelivered(boxRow.item)
                    else
                        page.clickRow(boxRow.index, boxRow.item.key, point.modifiers)
                }
            }
            onPressAndHold: {
                boxRow.Window.window.menuAt = boxRow.mapToItem(null, boxRow.pressX, boxRow.pressY)
                rowMenu.now().show(page.rowOf(boxRow.item), boxRow.index)
            }
            TapHandler {
                acceptedButtons: Qt.RightButton
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onTapped: rowMenu.now().show(page.rowOf(boxRow.item), boxRow.index)
            }
            DragHandler {
                id: boxDragger

                target: null
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                grabPermissions: PointerHandler.CanTakeOverFromAnything
                onActiveChanged: {
                    if (boxDragger.active)
                        page.startDrag(boxRow.item.key)
                    else
                        page.endDrag()
                }
                onCentroidChanged: {
                    if (boxDragger.active) {
                        const at = boxRow.mapToItem(page, boxDragger.centroid.position.x, boxDragger.centroid.position.y)
                        ghost.x = at.x + 12
                        ghost.y = at.y + 12
                    }
                }
            }
            HoverHandler {
                id: marksHover
            }
            // Several addresses: their names; a search's row found on its server only: so.
            ToolTip.visible: marksHover.hovered && !boxRow.subjectHovered && !rowTip.visible && (boxRow.item.server || boxRow.item.marks.indexOf(",") > 0)
            ToolTip.text: boxRow.item.server ? page.sioul.text("search-on-server-tip") : page.theme.plain(page.boxRowWords(boxRow.item))
            ToolTip.delay: 900

            // Its conversation's tree, drawn over the row's whole height.
            TreeLine {
                x: boxRow.leftPadding + page.treeTrunk
                rowHeight: boxRow.height
                middle: boxRow.topPadding + wideLine.height / 2
                reach: boxRow.leftPadding + boxRow.step - 2
                from: middle + (page.rowPictures ? 12 : 4) + 2
                first: boxRow.item.size > 1 && page.threadsOpen[boxRow.item.thread] === true
                member: boxRow.item.member
                closing: boxRow.closing
            }

            contentItem: ColumnLayout {
                spacing: 3

                // [the picture or the sign] [the dot] [who] [its conversation's size] [the category's
                // icon, the subject] [its one word] [answered, attachment, followed] [what it asks]
                // [the hour] [⋮]: what the row means first, then the message's own marks (the owner's
                // word of 16 December 2026). Every subject starts at one place.
                RowLayout {
                    id: wideLine

                    Layout.fillWidth: true
                    Layout.leftMargin: boxRow.step
                    spacing: 8

                    // The first place: the picture, in colour or in black and white at the chosen
                    // opacity; usurped or unwanted mail, its sign. The pictures hidden: nothing.
                    Item {
                        objectName: "rowPicture"
                        visible: page.rowPictures
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24

                        Face {
                            objectName: "rowFace"
                            visible: page.rowPictures && page.signOf(boxRow.item) === ""
                            theme: page.theme
                            size: 24
                            grey: page.theme.rows.pictures === "grey"
                            opacity: page.theme.rows.opacity
                            source: boxRow.item.face
                            name: page.faceName(boxRow.item)
                        }
                        RowSign {
                            id: wideSign

                            visible: page.rowPictures && kind !== ""
                            theme: page.theme
                            size: 24
                            kind: page.signOf(boxRow.item)

                            HoverHandler {
                                onHoveredChanged: hovered ? rowTip.ask(wideSign, page.signTip(boxRow.item)) : rowTip.leave(wideSign)
                            }
                        }
                    }
                    // The addresses a message reached are said by the row's left edge and, for
                    // several, its tooltip and screen-reader name: no letters beside the face.
                    // Unread, and its time has come: a small dot, not bold.
                    Rectangle {
                        Layout.preferredWidth: 7
                        Layout.preferredHeight: 7
                        radius: 3.5
                        color: boxRow.item.unread ? page.theme.accent : "transparent"
                    }
                    // A message's own words are plain text: a "<" opens no tag, loads nothing.
                    // Its tooltip: the whole name, the real address, how far its origin is proven.
                    Label {
                        id: wideWho

                        objectName: "rowWho"
                        Layout.fillWidth: boxRow.narrow
                        // Less its step in the tree, or its conversation's size: the subject stays in its place.
                        Layout.preferredWidth: boxRow.narrow ? 0 : page.whoWidth(boxRow.availableWidth) - boxRow.step - (wideConversation.visible ? page.leadWidth + wideLine.spacing : 0)
                        text: boxRow.item.who
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.strikeout: page.struckWho(boxRow.item)
                        color: page.inkOf(boxRow.item)

                        HoverHandler {
                            onHoveredChanged: hovered ? rowTip.ask(wideWho, page.whoTip(boxRow.item)) : rowTip.leave(wideWho)
                        }
                    }
                    // A conversation's first row: its arrow and size, at the end of who's column.
                    ConversationButton {
                        id: wideConversation

                        Layout.preferredWidth: page.leadWidth
                        Layout.preferredHeight: 20
                        thread: boxRow.item.thread
                        size: page.leadShown ? boxRow.item.size : 1
                    }
                    // The category's icon before the subject, when its setting is on: what the
                    // message is about goes with its subject; its name in the tooltip. Its room is
                    // kept, empty, on a row whose message has no icon, so that every subject starts
                    // at the same place; the setting off, no room at all.
                    Item {
                        objectName: "rowTopicSlot"
                        visible: !boxRow.narrow && page.theme.rows.category_icon
                        // The icon's width (its pixel size and 3) and the room its empty name keeps after it.
                        implicitWidth: wideTopic.pixelSize + 3 + 4
                        implicitHeight: wideTopic.implicitHeight
                        Layout.preferredWidth: implicitWidth

                        TagChip {
                            id: wideTopic

                            objectName: "rowTopicIcon"
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            visible: page.topicLook(boxRow.item) !== null && page.topicLook(boxRow.item).icon !== ""
                            theme: page.theme
                            kind: "topic"
                            key: boxRow.item.topic_id || ""
                            framed: false
                            quiet: true
                            pixelSize: 12

                            HoverHandler {
                                onHoveredChanged: hovered ? rowTip.ask(wideTopic, boxRow.item.topic || "") : rowTip.leave(wideTopic)
                            }
                        }
                    }
                    Label {
                        id: wideSubject

                        objectName: "rowSubject"
                        visible: !boxRow.narrow
                        Layout.fillWidth: true
                        // The room left: a long subject is cut, never widens the list.
                        Layout.preferredWidth: 0
                        text: boxRow.item.subject
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.strikeout: page.struckSubject(boxRow.item)
                        color: page.inkOf(boxRow.item)

                        // Hovered: the whole subject, then the start of its text (`startOf`), asked then.
                        HoverHandler {
                            onHoveredChanged: {
                                boxRow.subjectHovered = hovered
                                if (hovered) {
                                    page.askStart(boxRow.item)
                                    rowTip.ask(wideSubject, page.subjectTip(boxRow.item, wideSubject.truncated))
                                } else {
                                    rowTip.leave(wideSubject)
                                }
                            }
                        }
                    }
                    // One word, muted, only when something disagrees (`quietWord`).
                    Label {
                        objectName: "rowWord"
                        visible: text !== "" && !boxRow.narrow
                        Layout.maximumWidth: Math.round(boxRow.availableWidth * 0.3)
                        text: page.rowWord(boxRow.item)
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.pixelSize: 12
                        color: boxRow.item.standing === "usurped" || boxRow.item.undelivered ? page.theme.forged : page.theme.muted
                    }
                    // The message's own marks, only those it has (« Marques des courriels »): « suivi » in
                    // the text's ink, the others muted; each says itself in a tooltip.
                    Icon {
                        id: wideAnswered

                        objectName: "rowAnswered"
                        visible: page.theme.rows.marks && boxRow.item.answered
                        iconName: "mail-replied"
                        size: 14
                        opacity: 0.7

                        HoverHandler {
                            onHoveredChanged: hovered ? rowTip.ask(wideAnswered, page.markTip("answered", boxRow.item)) : rowTip.leave(wideAnswered)
                        }
                    }
                    Icon {
                        id: wideAttachment

                        objectName: "rowAttachment"
                        visible: page.theme.rows.marks && boxRow.item.attachments
                        iconName: "mail-attachment"
                        size: 14
                        opacity: 0.7

                        HoverHandler {
                            onHoveredChanged: hovered ? rowTip.ask(wideAttachment, page.markTip("attachments", boxRow.item)) : rowTip.leave(wideAttachment)
                        }
                    }
                    Icon {
                        id: wideFlag

                        objectName: "rowFlag"
                        visible: page.theme.rows.marks && boxRow.item.flagged
                        iconName: "mail-flag"
                        size: 14

                        HoverHandler {
                            onHoveredChanged: hovered ? rowTip.ask(wideFlag, page.markTip("flagged", boxRow.item)) : rowTip.leave(wideFlag)
                        }
                    }
                    // What it asks of you, one mark at most, set by the rules: its column kept, so that the hours line up.
                    Item {
                        visible: page.theme.rows.marks && !boxRow.narrow
                        Layout.preferredWidth: 14
                        Layout.preferredHeight: 14

                        Icon {
                            id: wideAsks

                            objectName: "rowAsks"
                            anchors.centerIn: parent
                            visible: boxRow.item.asks !== ""
                            iconName: page.askIcon(boxRow.item.asks)
                            size: 14

                            HoverHandler {
                                onHoveredChanged: hovered ? rowTip.ask(wideAsks, page.markTip("asks", boxRow.item)) : rowTip.leave(wideAsks)
                            }
                        }
                    }
                    // The hour: its own column, its digits aligned.
                    Label {
                        objectName: "rowTime"
                        Layout.preferredWidth: boxRow.narrow ? implicitWidth : Math.max(34, implicitWidth)
                        horizontalAlignment: Text.AlignRight
                        text: boxRow.item.time
                        textFormat: Text.PlainText
                        font.pixelSize: 13
                        font.features: { "tnum": 1 }
                        color: page.theme.muted
                    }
                    // Its menu, on the row under the pointer, the open one and the one with the keyboard;
                    // its place kept on every row (no button appears or moves on hover).
                    ToolButton {
                        objectName: "rowMenuButton"
                        visible: !page.window.compact
                        Layout.preferredWidth: 20
                        Layout.preferredHeight: 20
                        padding: 0
                        opacity: boxRow.hovered || boxRow.highlighted || boxRow.activeFocus ? 1 : 0
                        enabled: opacity > 0
                        icon.name: "overflow-menu"
                        icon.width: 16
                        icon.height: 16
                        Accessible.name: page.sioul.text("ui-more")
                        onClicked: rowMenu.now().show(page.rowOf(boxRow.item), boxRow.index)
                    }
                }
                // Narrow: the subject on a line of its own under who, its one word after it; made only then.
                Loader {
                    active: boxRow.narrow
                    visible: active
                    Layout.fillWidth: true
                    Layout.leftMargin: boxRow.step + (page.rowPictures ? 24 + wideLine.spacing : 0) + 7 + wideLine.spacing

                    sourceComponent: Component {
                        ColumnLayout {
                            spacing: 2

                            Label {
                                id: narrowSubject

                                objectName: "rowSubject"
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                text: boxRow.item.subject
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.strikeout: page.struckSubject(boxRow.item)
                                color: page.inkOf(boxRow.item)

                                HoverHandler {
                                    onHoveredChanged: {
                                        boxRow.subjectHovered = hovered
                                        if (hovered) {
                                            page.askStart(boxRow.item)
                                            rowTip.ask(narrowSubject, page.subjectTip(boxRow.item, narrowSubject.truncated))
                                        } else {
                                            rowTip.leave(narrowSubject)
                                        }
                                    }
                                }
                            }
                            Label {
                                objectName: "rowWordNarrow"
                                visible: text !== ""
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                text: page.rowWord(boxRow.item)
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 12
                                color: boxRow.item.standing === "usurped" || boxRow.item.undelivered ? page.theme.forged : page.theme.muted
                            }
                        }
                    }
                }
            }
        }
    }

    // A phone's row (§4.4): two lines, the marks, the dot, who and the time on
    // the first, the subject and its quiet marks on the second; a tap opens
    // it over the page, a long press its menu, Select a selection; Space and
    // Enter open it from a keyboard. Twelve items at most (§6): no layout, no
    // pointer handler of its own (its keys are no items).
    Component {
        id: twoLines

        StyleItemDelegate {
            id: phoneRow

            required property var model
            required property int index
            readonly property var item: page.rowItemOf(phoneRow.model)
            readonly property bool chosen: page.selected[phoneRow.item.key] === true
            // A conversation's other row starts a step to the right.
            readonly property real step: phoneRow.item.member ? page.treeStep : 0
            // The last row of its conversation: its tree's line ends at its face.
            readonly property bool closing: phoneRow.item.member && page.closesConversation(phoneRow.ListView.view ? phoneRow.ListView.view.model : null, phoneRow.index)

            objectName: "mailboxRow:" + phoneRow.item.subject
            // Ctrl+Up and Ctrl+Down go from conversation to conversation, while the list shows them.
            inGroups: page.threadsOn
            startsGroup: page.threadsOn && phoneRow.item.member !== true
            // Folded inside its conversation: no room taken.
            visible: page.rowShown(phoneRow.item)
            height: visible ? implicitHeight : 0
            width: phoneRow.ListView.view ? phoneRow.ListView.view.width : 0
            highlighted: page.sameMessage(page.openKey, phoneRow.item.key) || phoneRow.chosen
            Accessible.name: page.boxRowWords(phoneRow.item)
            // A conversation's other row: in which conversation it is.
            Accessible.description: page.conversationWords(phoneRow.item)
            padding: 6
            leftPadding: page.coded ? 12 : 8
            rightPadding: 8
            topInset: 1
            bottomInset: 1
            onClicked: {
                if (!page.choosing && page.onUndelivered(phoneRow.item, phoneRow, phoneRow.pressX, phoneRow.pressY, ["phoneRowWord"]))
                    page.openUndelivered(phoneRow.item)
                else if (!page.choosing && page.onConversation(phoneRow.item, phoneRow, phoneRow.pressX, phoneRow.pressY))
                    page.threadsOpen = page.toggle(page.threadsOpen, phoneRow.item.thread, page.threadsOpen[phoneRow.item.thread] !== true)
                else
                    page.clickRow(phoneRow.index, phoneRow.item.key, 0)
            }
            // The keyboard (a tablet's, or a window as narrow): Space, Enter open it, as a
            // computer's row; the Menu key or Shift+F10 its menu.
            Keys.onSpacePressed: event => page.clickRow(phoneRow.index, phoneRow.item.key, event.modifiers & Qt.ControlModifier)
            Keys.onReturnPressed: page.clickRow(phoneRow.index, phoneRow.item.key, 0)
            Keys.onEnterPressed: page.clickRow(phoneRow.index, phoneRow.item.key, 0)
            Keys.onPressed: event => {
                if (page.theme.menuKey(event, phoneRow))
                    rowMenu.now().show(page.rowOf(phoneRow.item), phoneRow.index)
                else
                    page.rowKey(event, phoneRow.ListView.view, phoneRow.index, phoneRow.item)
            }
            // Its Delete and its Alt+arrows, not the message's open beside it.
            Keys.onShortcutOverride: event => {
                if (page.rowsKey(event))
                    event.accepted = true
            }
            onPressAndHold: {
                phoneRow.Window.window.menuAt = phoneRow.mapToItem(null, phoneRow.pressX, phoneRow.pressY)
                rowMenu.now().show(page.rowOf(phoneRow.item), phoneRow.index)
            }

            // The address's accent on its left edge, drawn by the background's own
            // gradient: a phone's row keeps to its few objects.
            background: Rectangle {
                id: phoneBack

                readonly property color fill: phoneRow.chosen ? page.theme.hover : phoneRow.highlighted || phoneRow.pressed ? page.theme.surface : "transparent"
                readonly property color edge: page.coded ? page.accentOf(phoneRow.item.account) : phoneBack.fill
                readonly property real edgeEnd: 4 / Math.max(4, phoneBack.width)

                objectName: "rowEdge"
                color: phoneBack.fill
                radius: page.theme.radius
                border.color: phoneRow.chosen ? page.theme.accent : "transparent"
                gradient: Gradient {
                    orientation: Gradient.Horizontal

                    GradientStop {
                        position: 0
                        color: phoneBack.edge
                    }
                    GradientStop {
                        position: phoneBack.edgeEnd
                        color: phoneBack.edge
                    }
                    GradientStop {
                        position: phoneBack.edgeEnd + 0.0001
                        color: phoneBack.fill
                    }
                    GradientStop {
                        position: 1
                        color: phoneBack.fill
                    }
                }
            }

            // Its conversation's tree, drawn over the row's whole height.
            TreeLine {
                x: phoneRow.leftPadding + page.treeTrunk
                rowHeight: phoneRow.height
                middle: phoneRow.topPadding + (page.rowPictures ? 2 + 18 : phoneWho.height / 2)
                reach: phoneRow.leftPadding + phoneRow.step - 2
                from: middle + (page.rowPictures ? 18 : 4) + 2
                first: phoneRow.item.size > 1 && phoneLead.open
                member: phoneRow.item.member
                closing: phoneRow.closing
            }

            // Two lines whatever it holds (the mail rows' design, 16 December 2026): the picture or the
            // sign, the dot, who, its conversation's size, what it asks and the hour; then the subject,
            // under who, its one word, its marks and its category's icon. The pictures hidden: who starts
            // after the dot, a usurped row's name and a spam row's subject struck through.
            contentItem: Item {
                // Where the dot goes.
                readonly property real start: phoneRow.step + (page.rowPictures ? 36 + 8 : 0)

                implicitHeight: Math.max(page.rowPictures ? 36 + 4 : 0, phoneWho.implicitHeight + phoneSubject.implicitHeight + 3)

                // A conversation's first row: its arrow and how many it holds, before the hour; a tap
                // there unfolds it (the row's own press, `onConversation`).
                Label {
                    id: phoneLead

                    readonly property bool open: page.threadsOpen[phoneRow.item.thread] === true

                    objectName: "conversation"
                    visible: page.leadShown && phoneRow.item.size > 1
                    anchors.right: phoneAsks.left
                    anchors.rightMargin: visible ? 6 : 0
                    anchors.verticalCenter: phoneWho.verticalCenter
                    width: visible ? page.leadWidth : 0
                    horizontalAlignment: Text.AlignHCenter
                    text: (phoneLead.open ? "▾ " : "▸ ") + phoneRow.item.size
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    font.features: { "tnum": 1 }
                    color: page.theme.accent
                    Accessible.role: Accessible.Button
                    Accessible.name: page.sioul.textWith("ui-conversation", "n", String(phoneRow.item.size))
                    Accessible.onPressAction: page.threadsOpen = page.toggle(page.threadsOpen, phoneRow.item.thread, !phoneLead.open)
                }
                Face {
                    id: phoneFace

                    objectName: "rowFace"
                    visible: page.rowPictures && page.signOf(phoneRow.item) === ""
                    anchors.left: parent.left
                    anchors.leftMargin: phoneRow.step
                    anchors.top: parent.top
                    anchors.topMargin: 2
                    theme: page.theme
                    size: 36
                    grey: page.theme.rows.pictures === "grey"
                    opacity: page.theme.rows.opacity
                    source: phoneRow.item.face
                    name: page.faceName(phoneRow.item)
                }
                // Usurped or unwanted: its sign in the picture's place, made only for such a row.
                Loader {
                    active: page.rowPictures && page.signOf(phoneRow.item) !== ""
                    visible: active
                    anchors.left: parent.left
                    anchors.leftMargin: phoneFace.anchors.leftMargin
                    anchors.top: parent.top
                    anchors.topMargin: 2
                    sourceComponent: Component {
                        RowSign {
                            theme: page.theme
                            size: 36
                            kind: page.signOf(phoneRow.item)
                        }
                    }
                }
                // Unread, and its time has come: a dot before who, as on a computer; its place kept
                // on every row, so that who starts at one place.
                Rectangle {
                    id: phoneDot

                    objectName: "rowDot"
                    anchors.left: parent.left
                    anchors.leftMargin: parent.start
                    anchors.verticalCenter: phoneWho.verticalCenter
                    width: 7
                    height: 7
                    radius: 3.5
                    color: phoneRow.item.unread ? page.theme.accent : "transparent"
                }
                // A message's own words are plain text: a "<" opens no tag, loads nothing.
                Label {
                    id: phoneWho

                    objectName: "rowWho"
                    anchors.left: phoneDot.right
                    anchors.leftMargin: 6
                    anchors.right: phoneLead.left
                    anchors.rightMargin: 6
                    anchors.top: parent.top
                    text: phoneRow.item.who
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.strikeout: page.struckWho(phoneRow.item)
                    color: page.inkOf(phoneRow.item)
                }
                // What it asks of you (« Marques des courriels »), before the hour.
                Icon {
                    id: phoneAsks

                    objectName: "rowAsks"
                    anchors.right: phoneTime.left
                    anchors.rightMargin: visible ? 6 : 0
                    anchors.verticalCenter: phoneWho.verticalCenter
                    width: visible ? 14 : 0
                    visible: page.theme.rows.marks && phoneRow.item.asks !== ""
                    iconName: visible ? page.askIcon(phoneRow.item.asks) : ""
                    size: 14
                }
                Label {
                    id: phoneTime

                    objectName: "phoneTime"
                    anchors.right: parent.right
                    anchors.verticalCenter: phoneWho.verticalCenter
                    text: phoneRow.item.time
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    font.features: { "tnum": 1 }
                    color: page.theme.muted
                }
                Label {
                    id: phoneSubject

                    objectName: "rowSubject"
                    anchors.left: phoneWho.left
                    anchors.right: phoneWord.left
                    anchors.rightMargin: phoneWord.text !== "" ? 6 : 0
                    anchors.top: phoneWho.bottom
                    anchors.topMargin: 3
                    text: phoneRow.item.subject
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.pixelSize: 14
                    font.strikeout: page.struckSubject(phoneRow.item)
                    color: page.inkOf(phoneRow.item)
                }
                // Its one word, short, only when something disagrees: never cutting the subject's line in two.
                Label {
                    id: phoneWord

                    objectName: "phoneRowWord"
                    anchors.right: phoneAnswered.left
                    anchors.rightMargin: visible ? 6 : 0
                    anchors.verticalCenter: phoneSubject.verticalCenter
                    width: Math.min(implicitWidth, phoneRow.width * 0.35)
                    visible: text !== ""
                    text: page.rowWord(phoneRow.item)
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.pixelSize: 12
                    color: phoneRow.item.standing === "usurped" || phoneRow.item.undelivered ? page.theme.forged : page.theme.muted
                }
                // Its marks, right to left: the category's icon, flagged, an attachment, answered.
                Icon {
                    id: phoneAnswered

                    anchors.right: phoneAttachment.left
                    anchors.rightMargin: visible ? 4 : 0
                    anchors.verticalCenter: phoneSubject.verticalCenter
                    width: visible ? 14 : 0
                    visible: page.theme.rows.marks && phoneRow.item.answered
                    iconName: "mail-replied"
                    size: 14
                    opacity: 0.7
                }
                Icon {
                    id: phoneAttachment

                    anchors.right: phoneFlag.left
                    anchors.rightMargin: visible ? 4 : 0
                    anchors.verticalCenter: phoneSubject.verticalCenter
                    width: visible ? 14 : 0
                    visible: page.theme.rows.marks && phoneRow.item.attachments
                    iconName: "mail-attachment"
                    size: 14
                    opacity: 0.7
                }
                Icon {
                    id: phoneFlag

                    anchors.right: phoneTopicIcon.left
                    anchors.rightMargin: visible ? 4 : 0
                    anchors.verticalCenter: phoneSubject.verticalCenter
                    width: visible ? 14 : 0
                    visible: page.theme.rows.marks && phoneRow.item.flagged
                    iconName: "mail-flag"
                    size: 14
                }
                // Its category's bare icon at the line's end, when its setting is on (docs/looks.md).
                IconImage {
                    id: phoneTopicIcon

                    objectName: "phoneTopicIcon"
                    readonly property var look: page.topicLook(phoneRow.item)

                    visible: page.theme.rows.category_icon && phoneTopicIcon.look !== null && phoneTopicIcon.look.icon !== ""
                    anchors.right: parent.right
                    anchors.verticalCenter: phoneSubject.verticalCenter
                    width: visible ? 15 : 0
                    source: visible ? "qrc:/tags/" + phoneTopicIcon.look.icon + ".svg" : ""
                    sourceSize: Qt.size(15, 15)
                    color: phoneTopicIcon.look !== null && phoneTopicIcon.look.coloured ? "transparent" : (phoneTopicIcon.look !== null && phoneTopicIcon.look.colour !== "" ? page.theme.tagColour(phoneTopicIcon.look.colour) : page.theme.muted)
                }
            }
        }
    }

    // An address's mark: its first letter on its tint, the whole address said
    // by its tooltip and to screen readers (the unified mailbox's part 4).
    component AddressMark: Rectangle {
        id: markBox

        property var mark: null
        // Switched off in the filter: its outline alone.
        property bool hollow: false

        implicitWidth: 16
        implicitHeight: 16
        radius: 4
        color: markBox.mark && !markBox.hollow ? page.theme.tints[markBox.mark.tint % page.theme.tints.length] : "transparent"
        border.width: markBox.hollow ? 1 : 0
        border.color: markBox.mark ? page.theme.tints[markBox.mark.tint % page.theme.tints.length] : "transparent"
        Accessible.name: markBox.mark ? markBox.mark.title : ""
        ToolTip.visible: markHover.hovered
        ToolTip.text: markBox.mark ? page.theme.plain(markBox.mark.title) : ""
        ToolTip.delay: 600

        HoverHandler {
            id: markHover
        }
        Label {
            anchors.centerIn: parent
            text: markBox.mark ? markBox.mark.letter : ""
            textFormat: Text.PlainText
            font.pixelSize: 10
            font.weight: Font.DemiBold
            color: page.theme.text
        }
    }

    // An address's accent on the left edge of a message's row, where several addresses mix.
    // A conversation's first row in the mailbox: how many messages it holds,
    // and the arrow that unfolds it (the folder's list has its own, the same).
    component ConversationButton: ToolButton {
        id: conversation

        property string thread: ""
        property int size: 1
        readonly property bool open: page.threadsOpen[conversation.thread] === true

        objectName: "conversation"
        visible: conversation.size > 1
        padding: 2
        text: page.theme.plain((conversation.open ? "▾ " : "▸ ") + conversation.size)
        font.pixelSize: 12
        Accessible.name: page.sioul.textWith("ui-conversation", "n", String(conversation.size))
        ToolTip.visible: hovered
        ToolTip.text: page.theme.plain(page.sioul.textWith("ui-conversation", "n", String(conversation.size)))
        ToolTip.delay: 400
        onClicked: page.threadsOpen = page.toggle(page.threadsOpen, conversation.thread, !conversation.open)
    }

    // A conversation's tree, on its rows: on its first row, while it is open, a line down from under
    // its picture to the row's foot; on each of its other rows, the line from the row's top to its
    // foot and a branch to the row's picture (`reach`); on its last row, the line ends at that branch.
    // From edge to edge, so that the lines of the rows meet. Two objects, the line and its branch: a
    // phone's row keeps to its budget.
    component TreeLine: Rectangle {
        id: tree

        // In the row's own place: its height and its picture's middle; where the branch ends; where
        // the first row's line starts, under its picture.
        property real rowHeight: 0
        property real middle: 0
        property real reach: 0
        property real from: 0
        // What the row is in its conversation: its first row, open; one of the others; the last of them.
        property bool first: false
        property bool member: false
        property bool closing: false

        objectName: "treeLine"
        visible: tree.first || tree.member
        y: tree.first ? Math.round(tree.from) : 0
        width: 1
        height: tree.first ? tree.rowHeight - tree.y : tree.closing ? Math.round(tree.middle) + 1 : tree.rowHeight
        color: Qt.alpha(page.theme.muted, 0.6)
        Accessible.ignored: true

        Rectangle {
            objectName: "treeBranch"
            visible: tree.member
            y: Math.round(tree.middle)
            width: Math.max(0, tree.reach - tree.x)
            height: 1
            color: tree.color
        }
    }

    component AccountEdge: Rectangle {
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.topMargin: 3
        anchors.bottomMargin: 3
        width: 4
        radius: 2
    }
}
