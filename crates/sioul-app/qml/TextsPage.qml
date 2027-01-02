// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Texts (« SMS »), on a computer (docs/texts.md): a page of the window, laid
// out as Mail is. Your phone's texts, read there and carried sealed by the
// sharing's part "Texts", and those you write here for your phone to send.
// On the left, the conversations, newest first, people by your address books'
// names, their last words, when, and "a draft waits" where an AI agent left
// one; over them, the search through every text's words. On the right, the
// conversation chosen, as a thread: the whole history in time order, each day
// said once, yours on the right and theirs on the left, quietly; a multimedia
// message's pictures shown and its other media opened or saved (each kept
// sealed here; the copies opened for the page deleted when it goes out of
// sight); a text deleted on your phone said so; what became of each text you
// sent, in words, never in red: waiting for your phone, sent at, delivered at
// (only when your carrier says so), not sent and why, expired, may not have
// been sent; and "Send again", which makes a new text. Under it, an AI
// agent's drafts, then writing, with how many texts it takes; and what you
// attach (Attach, or files dropped on the page), offered once your phone has
// said what its carrier takes: made fit for one multimedia message off the
// window's thread (texts.rs `attach`), each shown as it will go, a picture
// as it was written again (small, with no place, camera or time in it) with
// its size, the others as they are when they fit, five at most; why any did
// not go, in words; and how much the message takes of its limit ("One
// multimedia message (412 kB of 600 kB)"). Never sent from here: short
// numbers, several people at once. In a narrow window,
// one at a time, as Mail: the list, then the conversation, and Back. Read
// again at once whenever the sharing brings texts, while the page is open:
// the conversation open, the draft, the row chosen and the place read back
// to all stay (tests/qml/tst_texts.qml). Its ⚙, at the end of the
// list's first row, holds the multimedia messages sent from here
// (TextsSending.qml). Each text is an object (docs/texts.md, "A text is an
// object"): its menu (a right click, a long press) copies it, makes
// something new from it (Add ▸: a task, an event, a note, their number to
// your contacts, a payment…), ties it to what exists (Link to…) and opens its
// card (Details…, TextCard.qml); what is tied to it shows under it, each a
// link; Add ▾ over the conversation makes things from its newest text
// received. On a phone (`on_phone`), the same page reads the same archive and
// writes nothing: Reply, and an agent's draft, open the phone's messages app
// at the conversation, and the ⚙ and Attach are not there.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // texts.rs's `view`, as its text: compared before it is taken, so a list
    // that did not change keeps its place. {can, phone: {id, name, shared,
    // said}, conversations, said, never, empty}.
    property string listedText: ""
    readonly property var listed: page.listedText ? JSON.parse(page.listedText) : ({ can: false, conversations: [], said: "", never: "", empty: "" })
    readonly property var rows: page.listed.conversations || []
    // What the menu of a text copies: its selection, else its words.
    property string copying: ""
    // The archived conversations listed instead of the others (25 October 2026).
    property bool archivedView: false
    // How a link of a text opens: in the browser, never fetched by Sioul (a test puts its own).
    property var opener: url => Qt.openUrlExternally(url)

    // A text's link: http and https alone, handed to the browser.
    function openLink(url) {
        const text = String(url)
        if (/^https?:\/\//i.test(text) && page.opener(text) === false)
            page.sioul.status = page.sioul.textWith("link-not-opened", "address", text)
    }

    // The question before a conversation is deleted, for the window's tests.
    readonly property alias deleteAsk: deleteChoice
    // The page's ⚙, open at one of its settings (from a link by key: SettingDoor.qml), or closed.
    function openSettings(open, key) {
        textsSettings.show(open)
        if (open && key)
            Qt.callLater(() => textsSettings.scrollTo(key))
    }

    // The conversation open, by its id ("+33199001234"), and texts.rs's
    // `conversation` for it: {id, title, messages, drafts, can_write, group}.
    property string openId: ""
    property string talkText: ""
    readonly property var talk: page.talkText ? JSON.parse(page.talkText) : null
    readonly property var messages: page.talk !== null ? page.talk.messages : []
    // The search through the texts' words, and what was said of the last action.
    property string query: ""
    // The conversation chosen in the list when it was read again, by its id.
    property string chosenId: ""
    property string said: ""
    property var counted: ({ parts: 0, said: "" })
    // What you attach (texts.rs `attach`, off the window's thread): the files
    // chosen, the round last asked (an older one's answer is let go), what
    // came of it: each medium made fit {source, kind, ct, path, url, size,
    // said}, why the others did not go, and the limit they were made for.
    property var attachSources: []
    property int attachRound: 0
    property bool attaching: false
    property var attached: []
    property var attachSaid: []
    property real attachMax: 0
    // The thread held at its end while its rows take their heights, until you scroll back.
    property bool atEnd: true
    // The text a link asked for, by its address: shown once its conversation is read
    // (`takeTalk`), then held in view while the rows take their heights, until you scroll.
    property string wantedText: ""
    property string heldText: ""
    // The text a link opened, ringed until another conversation opens.
    property string reachedText: ""
    // Let go after a while unseen (PageKeeper.qml): made again on the conversation that was open
    // and the place in the list of conversations, held in the keeper's memory (never written);
    // words in the box keep it, typed or not (an agent's draft taken in is no longer kept
    // anywhere else, `useDraft`), and files being made fit; what is attached goes as the page
    // hides, `onVisibleChanged`.
    readonly property bool keepMade: draft.text !== "" || page.attaching || page.writing > 0 || Object.keys(page.unsent).length > 0 || Object.keys(page.unsentFiles).length > 0
    function keptState() {
        return { open: page.openId, text: page.reachedText, list: listScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        if (state.open)
            page.select(state.open, state.text || "")
        listScroll.restore(state.list)
    }
    // The place in the list of conversations, given back as above (in memory only); the thread
    // opens at its end, as always.
    KeptScroll {
        id: listScroll

        sioul: page.sioul
        writes: false
        view: list
    }

    // What each text of the conversation open is tied to (`ask("text-ties")`): {address: [{uri, kind, title, …}]}.
    property var ties: ({})
    // The addresses last asked for, the key their answer comes back with.
    property string tiesAsked: ""
    // The text whose menu is open (a message of the thread), for Add ▸, Link to… and Details….
    property var menuText: null
    // On a phone: the page reads, its messages app writes (texts.rs `conversation`'s `on_phone`).
    readonly property bool onPhone: page.talk !== null && page.talk.on_phone === true
    // The text Add ▾ over the conversation makes things from: its newest received, else its newest.
    readonly property var newestText: {
        const filed = page.messages.filter(m => !!m.address)
        const theirs = filed.filter(m => m.direction === "in")
        return theirs.length > 0 ? theirs[theirs.length - 1] : (filed.length > 0 ? filed[filed.length - 1] : null)
    }
    // The list moved through with the keyboard: its ring shows; a click hides it.
    property bool keyed: false
    // In a narrow window, one at a time: the list, the conversation; Back goes the other way (main.qml).
    readonly property bool canGoBack: page.openId !== ""

    // Back: to the list, or to where the link that opened the conversation was.
    function back() {
        const linked = !!page.window.textsFrom || page.window.cameByLink === true
        // Asked before this one closes: another conversation, or the list, may be given back here.
        if (!linked || page.window.textsBack() !== true || page.window.shownPage !== page)
            page.close()
    }

    // What the page writes or opens (a text to send, a conversation archived, a picture's copy),
    // off the window's thread, one after the other: `then` is given the answer.
    readonly property ActsOff acts: ActsOff {
        sioul: page.sioul
    }
    // How many of them wait for their answer; the conversation a text is on its way for, its
    // box waiting with its words; and the words that did not go, by their conversation, for
    // its box once it is open again (in memory only).
    property int writing: 0
    property string sendingTo: ""
    property var unsent: ({})
    // The files of a message your phone refused, by the conversation left before its answer.
    property var unsentFiles: ({})
    // The files attached now are of a message that could not go: kept if the conversation is left.
    property bool attachedUnsent: false
    // An agent's draft is on its way into the box: nothing goes before it is there.
    property bool taking: false
    // The words on their way to your phone (`sendingTo`).
    property string sendingWords: ""

    function actOff(verb, args, then) {
        if (!page.sioul)
            return
        page.writing += 1
        page.acts.act("texts", { verb: verb, args: args || {} }, () => page.sioul.texts(verb, JSON.stringify(args || {})), answer => {
            page.writing -= 1
            if (then)
                then(answer)
        })
    }
    // An act on a whole conversation answered: the list read again, its words in the status line.
    function settled(done) {
        page.reload()
        if (done.said)
            page.sioul.status = done.said
    }
    // Words back in the box of their conversation: at once while it is open, else once it is.
    function giveBack(id, words) {
        if (page.openId === id)
            draft.text = words
        else if (words !== "")
            page.unsent = Object.assign({}, page.unsent, { [id]: words })
    }

    function act(verb, args) {
        // Before the window hands the page its backend (its first visibility change): nothing to do.
        if (!page.sioul)
            return ({})
        return JSON.parse(page.sioul.texts(verb, JSON.stringify(args || {})) || "null") || ({})
    }

    // Read while shown, as Mail, and again whenever the sharing brings texts
    // (`onSharedIn`). What did not change keeps its place: the list keeps the
    // row chosen, and the row at its top (`listPlace`); a thread read to its
    // end stays at its end as a new text comes, one read back keeps the message
    // at its top.
    //
    // Both are made off the window's thread (`ask`, docs/store.md, "Threads"):
    // the phones' logs are read and opened whole, megabytes each, and were
    // read on the window's thread at every start (perf, 16 December 2026).
    // What was last made shows at once; the new answer comes by `answered`.
    function listAsked() {
        return JSON.stringify({ query: page.query, archived: page.archivedView })
    }
    function talkAsked() {
        return JSON.stringify({ id: page.openId })
    }
    function reload() {
        if (!page.sioul)
            return
        page.takeListed(page.sioul.ask("texts-view", page.listAsked()))
        if (page.openId === "") {
            page.talkText = ""
            return
        }
        page.takeTalk(page.sioul.ask("texts-conversation", page.talkAsked()))
    }
    function takeListed(listed) {
        if (listed !== "" && listed !== page.listedText) {
            // The row chosen, chosen again once the list has its new rows (its `onModelChanged`).
            const shown = listPlace.rows
            page.chosenId = list.currentIndex >= 0 && list.currentIndex < shown.length ? shown[list.currentIndex].id : page.openId
            page.listedText = listed
        }
    }
    function takeTalk(talk) {
        if (talk === "" || page.openId === "")
            return
        // Its ties, whether or not its texts changed: a task made from one of them since.
        page.readTies(JSON.parse(talk))
        // The answer last made may be older than the text a link asks for: shown in the next one.
        const reach = () => {
            if (page.wantedText !== "")
                Qt.callLater(() => page.showText(page.wantedText))
        }
        if (talk === page.talkText) {
            reach()
            return
        }
        page.atEnd = page.atEnd || page.talkText === "" || thread.atYEnd
        // Read back: the messages at the top of the view (the top one, found a
        // few pixels down past the rows' spacing, and the next two), each kept
        // by its words and its time within its second (the copy shown may come
        // from another phone now, timed to another millisecond), its rank among
        // messages so alike, and its offset from the top; found again by the
        // first that is still there (a request's bubble replaced by its text:
        // the next one), else the top one's place with its offset: never the
        // view's old coordinates, which a model laid out again moves (the
        // review of 16 October 2026, LOW 10).
        let top = -1
        for (let dy = 1; !page.atEnd && top < 0 && dy <= 48; dy += 4) {
            const i = thread.indexAt(1, thread.contentY + dy)
            if (i >= 0 && i < page.messages.length)
                top = i
        }
        const second = m => Math.floor(m.at / 1000)
        const anchors = []
        for (let i = top; top >= 0 && i < Math.min(page.messages.length, top + 3); i++) {
            const m = page.messages[i]
            const item = thread.itemAtIndex(i)
            const rank = page.messages.slice(0, i).filter(o => o.body === m.body && second(o) === second(m)).length
            anchors.push({ second: second(m), body: m.body, rank: rank, index: i, offset: item ? item.y - thread.contentY : 0 })
        }
        const keptY = thread.contentY
        page.talkText = talk
        if (page.wantedText !== "" && page.messages.some(m => m.address === page.wantedText))
            reach()
        else if (page.heldText !== "")
            Qt.callLater(thread.toHeld)
        else if (page.atEnd)
            Qt.callLater(() => thread.positionViewAtEnd())
        else
            Qt.callLater(() => {
                const place = (i, offset) => {
                    thread.positionViewAtIndex(i, ListView.Beginning)
                    thread.contentY = thread.contentY - offset
                }
                for (const a of anchors) {
                    const alike = []
                    page.messages.forEach((m, i) => {
                        if (m.body === a.body && second(m) === a.second)
                            alike.push(i)
                    })
                    if (alike.length > 0) {
                        place(alike[Math.min(a.rank, alike.length - 1)], a.offset)
                        return
                    }
                }
                if (anchors.length > 0 && page.messages.length > 0)
                    place(Math.min(anchors[0].index, page.messages.length - 1), anchors[0].offset)
                else
                    thread.contentY = keptY
            })
    }

    // No card has their number yet: where to add it (SenderCard.qml); none for several people
    // at once. The cards that have it are links under the name (`TalkCards`).
    component TalkContact: SenderButton {
        sioul: page.sioul
        theme: page.theme
        window: page.window
        who: page.newestText !== null && page.talk !== null && page.talk.group !== true && page.talkCards.length === 0 ? { text: page.newestText.address, tie: page.newestText.address } : null
    }
    // The contact cards of the conversation's numbers, as they are now (texts.rs `conversation`):
    // one, several for one number, or a group's.
    readonly property var talkCards: page.talk !== null ? (page.talk.cards || []) : []

    // What the texts of a conversation (texts.rs `conversation`'s answer) are tied to.
    function readTies(talk) {
        const addresses = talk && talk.messages ? talk.messages.map(m => m.address).filter(a => !!a) : []
        // Made off the window's thread: every tie the things hold is walked (`ask`).
        page.tiesAsked = addresses.length > 0 ? JSON.stringify(addresses) : ""
        page.takeTies(page.tiesAsked === "" ? "{}" : page.sioul.ask("text-ties", page.tiesAsked))
    }
    function takeTies(read) {
        if (read !== "" && JSON.stringify(page.ties) !== read)
            page.ties = JSON.parse(read)
    }

    // A text as AddMenu and Link to… tie things to it.
    function sourceOf(m) {
        return m && m.address ? { uri: m.address, kind: "text", key: m.address, title: page.talk !== null ? page.talk.title : "" } : null
    }

    // A text's menu (a right click, a long press, the Menu key), with what its words copy.
    function textMenu(m, copying) {
        page.menuText = m
        page.copying = copying
        copyMenu.now().popup()
    }

    // A text's card (TextCard.qml), beside the page or over it on a phone.
    function details(m) {
        if (m && m.address)
            page.window.openCard({ kind: "text", srcKey: m.address, title: page.talk !== null ? page.talk.title : "" })
    }

    // A conversation opened: from the list, the Porch's Text back, a person's
    // sheet (window.openTexts). Its newest text in view.
    // At one of its texts, by its address, when `text` names one (a text's card's "Open the conversation").
    function select(id, text) {
        let files = []
        if (id !== page.openId) {
            page.reachedText = ""
            page.setAside()
            page.said = ""
            page.talkText = ""
            page.atEnd = true
            page.clearAttached(true)
            const waiting = Object.assign({}, page.unsent)
            // The words on their way are in its box until their answer.
            draft.text = page.sendingTo === id ? page.sendingWords : waiting[id] || ""
            if (page.sendingTo !== id)
                delete waiting[id]
            page.unsent = waiting
            const attachments = Object.assign({}, page.unsentFiles)
            files = page.sendingTo === id ? [] : attachments[id] || []
            if (page.sendingTo !== id)
                delete attachments[id]
            page.unsentFiles = attachments
        }
        page.openId = id
        page.wantedText = text || ""
        page.heldText = ""
        page.reload()
        if (files.length > 0) {
            page.makeAttached(files)
            page.attachedUnsent = true
        }
        list.currentIndex = listPlace.rows.findIndex(r => r.id === id)
    }

    // A conversation chosen by hand: Back then goes to the list, not to where a link was.
    function choose(id) {
        if (page.window.textsFrom)
            page.window.textsFrom = null
        page.window.openedByHand()
        page.select(id)
    }

    // One text of the conversation open in view, by its address; the thread no longer held at
    // its end. Not read yet: waited for (`wantedText`).
    function showText(address) {
        const i = page.messages.findIndex(m => m.address === address)
        if (i < 0)
            return
        page.wantedText = ""
        page.heldText = address
        page.reachedText = address
        page.atEnd = false
        thread.toHeld()
    }

    // The words typed in the conversation open, kept for its return; what is on its
    // way waits for its answer instead (`send`).
    function setAside() {
        // The word a phone's keyboard still composes, with the rest.
        Qt.inputMethod.commit()
        if (page.openId === "" || page.sendingTo === page.openId)
            return
        if (draft.text.trim() !== "")
            page.unsent = Object.assign({}, page.unsent, { [page.openId]: draft.text })
        // The files of a message that could not go, as long as it has not gone.
        if (page.attachedUnsent && page.attachSources.length > 0)
            page.unsentFiles = Object.assign({}, page.unsentFiles, { [page.openId]: page.attachSources })
    }

    // Archived, deleted: the list, and where a link opened the conversation from forgotten.
    function closeHere() {
        if (page.window.textsFrom)
            page.window.textsFrom = null
        page.close()
    }

    // Back to the list alone.
    function close() {
        page.wantedText = ""
        page.heldText = ""
        page.reachedText = ""
        page.setAside()
        draft.text = ""
        page.openId = ""
        page.talkText = ""
        page.said = ""
        page.clearAttached(true)
        list.forceActiveFocus()
    }

    // Files chosen (Attach, or dropped on the page): made fit again with those
    // attached already, as they share one message. Before your phone said what
    // its carrier takes, why not, in words.
    function attachFiles(urls) {
        if (page.talk === null || !page.talk.can_write || page.sendingTo !== "")
            return
        if (page.talk.attach !== true) {
            page.said = page.talk.attach_said || ""
            return
        }
        const all = page.attachSources.slice()
        for (const url of urls) {
            const text = url.toString()
            if (text !== "" && all.indexOf(text) < 0)
                all.push(text)
        }
        page.makeAttached(all)
    }

    // The files chosen made fit for one message (their answer: onTextsAttached); none, let go.
    function makeAttached(sources) {
        page.attachSources = sources
        page.attachRound += 1
        if (sources.length === 0) {
            page.clearAttached(true)
            page.count()
            return
        }
        page.attaching = true
        page.sioul.textsAttach(JSON.stringify({ round: page.attachRound, id: page.openId, sources: sources }))
    }

    // One let go: the others made again, sharing the message anew.
    function unattach(index) {
        page.makeAttached(page.attached.filter((m, i) => i !== index).map(m => m.source))
    }

    // Every file attached let go (another conversation, the list, sent, the
    // page out of sight); `remove`: their files deleted too.
    function clearAttached(remove) {
        page.attachRound += 1
        page.attaching = false
        const had = page.attached.length > 0 || page.attachSources.length > 0
        page.attachSources = []
        page.attachedUnsent = false
        page.attached = []
        page.attachSaid = []
        page.attachMax = 0
        // While a message goes, its files are still read: let go after it, in its turn.
        if (remove && had && page.sendingTo !== "")
            page.actOff("unattach", {})
        else if (remove && had)
            page.act("unattach", {})
    }

    // How many texts the words take; with media attached, how much the
    // multimedia message takes of its limit. A limit changed since they were
    // made (the Texts page's ⚙): made again for it, once.
    function count() {
        if (page.attached.length === 0) {
            page.counted = page.act("parts", { body: draft.text })
            return
        }
        page.counted = page.act("parts", { body: draft.text, media: page.attached.map(m => ({ ct: m.ct, size: m.size })), id: page.openId })
        if (page.counted.over && !page.attaching && (page.counted.max || 0) > 0 && page.counted.max !== page.attachMax)
            page.makeAttached(page.attachSources)
    }

    // The words, and what is attached, to your phone: a text, or one multimedia message.
    // The box waits for the answer with its words: refused, they stay.
    function send() {
        if (page.sendingTo !== "" || page.taking || page.talk === null)
            return
        const id = page.openId
        const words = draft.text
        const multimedia = page.attached.length > 0
        const sources = page.attachSources
        page.said = ""
        page.sendingTo = id
        page.sendingWords = words
        const then = answer => {
            page.sendingTo = ""
            page.sendingWords = ""
            const here = page.openId === id
            if (here)
                page.said = answer.said || ""
            else if (answer.said)
                page.sioul.status = answer.said
            if (answer.shared && here) {
                draft.text = ""
                // Their files went with it, sealed (texts.rs deleted the ones made here).
                page.clearAttached(false)
                page.count()
            } else if (!answer.shared && !here) {
                page.giveBack(id, words)
                if (sources.length > 0)
                    page.unsentFiles = Object.assign({}, page.unsentFiles, { [id]: sources })
            } else if (!answer.shared && sources.length > 0 && page.attachSources.length === 0) {
                // Left and come back meanwhile: its files with it again.
                page.makeAttached(sources)
            }
            if (here && !answer.shared && page.attachSources.length > 0)
                page.attachedUnsent = true
            page.heldText = ""
            page.reload()
            if (here)
                Qt.callLater(() => thread.positionViewAtEnd())
        }
        if (multimedia)
            page.actOff("send-mms", { to: page.talk.id, words: words, media: page.attached.map(m => ({ ct: m.ct, path: m.path })) }, then)
        else
            page.actOff("send", { to: page.talk.id, body: words }, then)
    }

    // The search through the texts' words (also the window's pictures).
    function search(words) {
        page.query = words
        page.reload()
    }

    // The archived conversations, or the others again (25 October 2026).
    function showArchived(on) {
        if (page.archivedView === on)
            return
        page.archivedView = on
        page.closeHere()
        page.reload()
    }

    // An AI agent's draft (the conversation's `drafts`, by its place): its words in the
    // box, the draft taken away; sending stays the Send button's.
    function useDraft(index) {
        const waiting = page.talk !== null ? (page.talk.drafts || []) : []
        if (index < 0 || index >= waiting.length)
            return
        if (page.onPhone) {
            page.opener("sms:" + page.openId + "?body=" + encodeURIComponent(waiting[index].body || ""))
            return
        }
        // A message on its way empties the box once gone.
        if (page.sendingTo !== "" || page.taking)
            return
        const id = page.openId
        page.taking = true
        page.actOff("draft-use", { id: waiting[index].id }, answer => {
            page.taking = false
            // After the words typed already, which stay.
            const typed = page.openId === id ? draft.text : page.unsent[id] || ""
            if (answer.body)
                page.giveBack(id, typed.trim() === "" ? answer.body : typed + "\n" + answer.body)
            page.reload()
        })
    }

    // A media file opened for the page, saved where you choose.
    function save(part) {
        saving.part = part
        saving.open()
    }

    // For the window's pictures: the page as it is before texts are read on this computer.
    function showNotSetUp() {
        page.close()
        page.listedText = JSON.stringify({ can: false, said: page.sioul.text("texts-page-off"), conversations: [] })
    }

    // The thread a screen further back (the window's pictures, PageUp).
    function scrollBack() {
        page.heldText = ""
        page.atEnd = false
        thread.contentY = Math.max(thread.originY, thread.contentY - thread.height * 0.9)
    }

    // Out of sight: the plain copies of the media opened for the page deleted
    // (each stays sealed here), and the files attached let go.
    onVisibleChanged: {
        if (page.visible) {
            page.reload()
        } else {
            page.clearAttached(false)
            page.actOff("close", {})
        }
    }
    Component.onCompleted: page.reload()

    // A new minute, news from your phone: read again, the draft kept.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onLinksChanged() {
            if (page.openId !== "" && page.talkText !== "")
                page.readTies(page.talk)
        }
        function onTiesRead() {
            if (page.openId !== "" && page.talkText !== "")
                page.readTies(page.talk)
        }
        function onPorchChanged() {
            if (page.visible)
                page.reload()
        }
        // A number put on a contact's card, or a card made for it: the conversations by that name.
        function onContactsChanged() {
            if (page.visible)
                page.reload()
        }
        // Texts, your phone's word on one sent, or media come through the
        // sharing (an exchange's end, the media brought here): read again at
        // once, the conversation open, the draft and the place in it kept.
        function onSharedIn(stores) {
            if (page.visible && stores.indexOf("data/texts/") >= 0)
                page.reload()
        }
        // The list and the conversation, made off the window's thread (`reload`):
        // the answer to what is asked now only.
        function onAnswered(key, answer) {
            if (key === "texts-view " + page.listAsked())
                page.takeListed(answer)
            else if (page.openId !== "" && key === "texts-conversation " + page.talkAsked())
                page.takeTalk(answer)
            else if (page.tiesAsked !== "" && key === "text-ties " + page.tiesAsked)
                page.takeTies(answer)
        }
        // What you attached, made fit (`attachFiles`): the round last asked only.
        function onTextsAttached(attached) {
            const made = JSON.parse(attached || "null")
            if (!made || made.round !== page.attachRound)
                return
            page.attaching = false
            page.attached = made.media || []
            page.attachSaid = made.said || []
            page.attachMax = made.max || 0
            page.attachSources = page.attached.map(m => m.source)
            page.count()
        }
    }

    // Searching waits for a pause in typing.
    Timer {
        id: searching

        interval: 300
        onTriggered: page.reload()
    }

    Shortcut {
        sequence: "Escape"
        // A card open over the page takes Escape first (main.qml).
        enabled: page.visible && !page.window.cardRef && page.openId !== ""
        onActivated: page.back()
    }

    // Attach: the files to send, chosen.
    FileDialog {
        id: choosing

        title: page.sioul.text("texts-attach-choose")
        fileMode: FileDialog.OpenFiles
        onAccepted: page.attachFiles(choosing.selectedFiles)
    }

    FileDialog {
        id: saving

        property var part: null

        fileMode: FileDialog.SaveFile
        onAccepted: {
            page.actOff("save-media", { hash: saving.part.hash, ct: saving.part.ct, path: saving.selectedFile.toString() }, answer => {
                page.said = page.sioul.text(answer.saved ? "texts-saved" : "texts-not-saved")
            })
        }
    }

    RowLayout {
        id: columns

        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // ---------------------------------------------------------------- the conversations
        ColumnLayout {
            id: listColumn

            visible: !(page.window.compact && page.openId !== "")
            Layout.fillHeight: true
            Layout.fillWidth: page.openId === ""
            Layout.minimumWidth: 0
            Layout.preferredWidth: page.openId === "" ? columns.width : Math.round((columns.width - columns.spacing) * 0.38)
            spacing: 8

            // The one head (ViewHead.qml): Chercher and État (the conversations going on, or the
            // archived ones), ⋮ and ⚙ at the right. No title (the rail names the page); the
            // phone they come from is the first line of ⋮.
            ViewHead {
                id: head

                objectName: "textsHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "texts#what-you-see"
                manualAbout: page.sioul.text("texts-page-title")
                tools: page.listed.can
                searchText: page.query
                filtersSet: page.archivedView ? 1 : 0
                onSearched: words => {
                    page.query = words
                    searching.restart()
                }
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: page.showArchived(false)
                moreActions: [
                    Action {
                        text: page.theme.plain(page.listed.can && page.listed.phone ? page.listed.phone.said : "")
                        enabled: false
                    }
                ]
                navigation: ActionButton {
                    visible: page.openId !== ""
                    theme: page.theme
                    compact: true
                    iconName: "go-previous"
                    label: page.sioul.text("texts-page-back")
                    onClicked: page.back()
                }
                // The page's ⚙: the multimedia messages sent from here (`settings::for_view("texts")`).
                settings: SettingsButton {
                    id: textsSettings

                    objectName: "textsSettings"
                    visible: page.sioul.telephony !== true
                    sioul: page.sioul
                    theme: page.theme
                    view: "texts"
                }

                // The conversations going on, or the archived ones (one or the other: the phone's
                // store lists one at a time).
                FilterDrop {
                    objectName: "textsArchivedView"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "state"
                    name: page.sioul.text("view-filter-state")
                    alwaysValue: true
                    multi: false
                    options: [{ id: "going", text: page.sioul.text("texts-all-view") }, { id: "archived", text: page.sioul.text("texts-archived-view") }]
                    chosen: [page.archivedView ? "archived" : "going"]
                    usual: ["going"]
                    onPicked: ids => page.showArchived(ids[0] === "archived")
                }
            }
            // Not read on this computer yet: why, and where to turn it on.
            Label {
                visible: !page.listed.can && page.listedText !== ""
                Layout.fillWidth: true
                Layout.topMargin: page.theme.gap
                text: page.listed.said || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
            // No conversation, or none holds the words searched.
            Label {
                visible: page.listed.can && page.rows.length === 0
                Layout.fillWidth: true
                Layout.topMargin: page.theme.gap
                text: page.listed.empty || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            // A conversation that gets a text, archived or deleted: the list keeps its place
            // (ListPlace.qml); at its top, it stays at its top, the conversation that just got a
            // text showing there. Another search, or the archive: from its top.
            ListPlace {
                id: listPlace

                view: list
                source: page.rows
                key: "id"
                scope: [page.query, page.archivedView]
            }
            ListView {
                id: list

                objectName: "textsList"
                visible: page.listed.can && page.rows.length > 0
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 0
                activeFocusOnTab: true
                keyNavigationEnabled: true
                currentIndex: -1
                model: listPlace.rows
                onModelChanged: list.currentIndex = listPlace.rows.findIndex(r => r.id === page.chosenId)
                ScrollBar.vertical: ScrollBar {}
                Accessible.name: page.sioul.text("texts-page-title")
                Keys.onReturnPressed: list.openCurrent()
                Keys.onEnterPressed: list.openCurrent()
                Keys.onPressed: event => {
                    page.keyed = true
                    event.accepted = false
                }

                function openCurrent() {
                    if (list.currentIndex >= 0 && list.currentIndex < listPlace.rows.length)
                        page.choose(listPlace.rows[list.currentIndex].id)
                }

                delegate: ItemDelegate {
                    id: row

                    required property var modelData
                    required property int index
                    readonly property bool focused: page.keyed && list.activeFocus && list.currentIndex === row.index

                    width: list.width - 12
                    highlighted: row.modelData.id === page.openId
                    // Its words for screen readers: the row has no text of its own.
                    Accessible.name: [row.modelData.title, row.modelData.last, row.modelData.when].filter(t => !!t).join(", ")
                    padding: 10
                    topInset: 1
                    bottomInset: 1
                    focusPolicy: Qt.NoFocus
                    onClicked: {
                        page.keyed = false
                        list.currentIndex = row.index
                        page.choose(row.modelData.id)
                    }

                    background: Rectangle {
                        color: row.highlighted || row.hovered ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                        border.color: row.focused ? page.theme.focus : row.highlighted ? page.theme.line : "transparent"
                        border.width: row.focused ? 2 : 1
                    }

                    contentItem: ColumnLayout {
                        spacing: 3

                        RowLayout {
                            spacing: 8

                            // Their contact's photo, else their initials (a group: its first names').
                            Face {
                                objectName: "textsFace"
                                theme: page.theme
                                size: 28
                                source: row.modelData.face || ""
                                name: row.modelData.title
                            }
                            // A person's own words are plain text: a "<" opens no tag, loads nothing.
                            Label {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                text: row.modelData.title
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                // Unread until opened here (23 October 2026): its name in bold, how many said.
                                font.weight: (row.modelData.unread || 0) > 0 ? Font.DemiBold : Font.Normal
                                color: page.theme.text
                            }
                            Label {
                                objectName: "textsUnread"
                                visible: (row.modelData.unread || 0) > 0
                                text: page.sioul.textWith("texts-unread", "count", String(row.modelData.unread || 0))
                                textFormat: Text.PlainText
                                font.pixelSize: 13
                                color: page.theme.accent
                            }
                            Label {
                                text: row.modelData.when
                                textFormat: Text.PlainText
                                font.pixelSize: 13
                                color: page.theme.muted
                            }
                        }
                        // Their last words, on one line.
                        Label {
                            visible: row.modelData.last !== ""
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            text: String(row.modelData.last).replace(/\s+/g, " ")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            color: page.theme.text
                        }
                        // A draft an AI agent wrote waits there, said once, quietly.
                        Label {
                            visible: (row.modelData.drafts || 0) > 0
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            text: page.sioul.text("texts-agent-draft-waits")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 13
                            color: page.theme.muted
                        }
                    }
                }

                // What Android keeps to your messages app, said once, at the end of the list.
                footer: Label {
                    width: list.width - 12
                    topPadding: 12
                    leftPadding: 10
                    rightPadding: 10
                    text: page.listed.never || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: page.theme.muted
                }
            }
            // With no list, the rest of the column: what is said stays at its top.
            Item {
                visible: !list.visible
                Layout.fillHeight: true
            }
        }

        // ---------------------------------------------------------------- a conversation
        ColumnLayout {
            id: threadColumn

            visible: page.openId !== "" && page.talk !== null
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: page.theme.gap

                Label {
                    Layout.fillWidth: true
                    text: page.talk !== null ? page.talk.title : ""
                    textFormat: Text.PlainText
                    font.pixelSize: 17
                    elide: Text.ElideRight
                    color: page.theme.text
                }
                TalkContact {
                    visible: who !== null && !page.window.compact
                }
                // Something new from its newest text received (a task to answer, an
                // appointment, their number to your contacts…), tied to that text.
                Button {
                    id: talkAdd

                    objectName: "textsAdd"
                    visible: page.newestText !== null
                    flat: true
                    text: page.sioul.text("ui-add-new") + "  ▾"
                    icon.name: "list-add"
                    icon.color: page.theme.text
                    onClicked: talkAddMenu.now().popup(talkAdd, 0, talkAdd.height)
                }
                // Archived: out of the list until its next text; in the archived view, put back.
                Button {
                    objectName: "textsArchive"
                    flat: true
                    text: page.archivedView ? page.sioul.text("texts-restore") : page.sioul.text("texts-archive")
                    onClicked: {
                        page.actOff(page.archivedView ? "restore" : "archive", { id: page.openId }, page.settled)
                        page.closeHere()
                    }
                }
                // Deleted in Sioul: Sioul is not the phone's SMS app, so its texts
                // leave Sioul on every device and the phone's own app keeps them (23 October 2026).
                Button {
                    objectName: "textsDelete"
                    flat: true
                    text: page.sioul.text("texts-delete")
                    onClicked: deleteChoice.now().ask(page.talk !== null ? page.talk.title : "", page.sioul.text("texts-delete-said"), page.sioul.text("texts-delete-action"))
                }
            }
            // In a narrow window, under the name: the other buttons leave it no room beside.
            TalkContact {
                visible: who !== null && page.window.compact
            }
            // The contact card of their number, one press away: each of them when several cards
            // have it, and everyone's for a group.
            Flow {
                objectName: "textsCards"
                visible: page.talkCards.length > 0
                Layout.fillWidth: true
                spacing: 10

                Label {
                    text: page.sioul.text(page.talkCards.length > 1 ? "texts-contact-cards" : "texts-contact-card")
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: page.theme.muted
                }
                Repeater {
                    model: page.talkCards

                    delegate: Link {
                        required property var modelData

                        objectName: "textsCard"
                        theme: page.theme
                        text: modelData.name || page.sioul.text("texts-contact-unnamed")
                        font.pixelSize: 13
                        onActivated: page.window.openCard({ kind: "contact", srcKey: modelData.key, title: modelData.name || "" })
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: page.theme.line
            }

            ListView {
                id: thread

                objectName: "textsThread"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 6
                activeFocusOnTab: true
                model: page.messages
                ScrollBar.vertical: ScrollBar {
                    // Dragged: no longer held.
                    onPressedChanged: page.heldText = ""
                }
                Accessible.name: page.talk !== null ? page.talk.title : ""
                // Held at its end as its rows take their heights, or the window its size; let go when you scroll back.
                onContentHeightChanged: {
                    if (page.atEnd)
                        Qt.callLater(thread.toEnd)
                    else if (page.heldText !== "")
                        Qt.callLater(thread.toHeld)
                }
                onHeightChanged: {
                    if (page.atEnd)
                        Qt.callLater(thread.toEnd)
                    else if (page.heldText !== "")
                        Qt.callLater(thread.toHeld)
                }

                // The text a link opened, in view, as above.
                function toHeld() {
                    const i = page.heldText === "" ? -1 : page.messages.findIndex(m => m.address === page.heldText)
                    if (i >= 0)
                        thread.positionViewAtIndex(i, ListView.Center)
                }
                // Scrolled by hand, the wheel or the bar: no longer held.
                onMovementStarted: page.heldText = ""

                // Once per turn of the event loop, however many rows changed meanwhile.
                function toEnd() {
                    if (page.atEnd)
                        thread.positionViewAtEnd()
                }
                onMovementEnded: page.atEnd = thread.atYEnd
                onFlickEnded: page.atEnd = thread.atYEnd
                // The keyboard reads back and forth: a line, a screen, the ends.
                Keys.onPressed: event => {
                    const last = thread.contentHeight + thread.originY - thread.height
                    page.heldText = ""
                    Qt.callLater(() => page.atEnd = thread.atYEnd)
                    if (event.key === Qt.Key_Up) {
                        thread.contentY = Math.max(thread.originY, thread.contentY - 48)
                        event.accepted = true
                    } else if (event.key === Qt.Key_Down) {
                        thread.contentY = Math.max(thread.originY, Math.min(last, thread.contentY + 48))
                        event.accepted = true
                    } else if (event.key === Qt.Key_PageUp) {
                        page.scrollBack()
                        event.accepted = true
                    } else if (event.key === Qt.Key_PageDown) {
                        thread.contentY = Math.max(thread.originY, Math.min(last, thread.contentY + thread.height * 0.9))
                        event.accepted = true
                    } else if (event.key === Qt.Key_End) {
                        thread.positionViewAtEnd()
                        event.accepted = true
                    } else if (event.key === Qt.Key_Home) {
                        thread.positionViewAtBeginning()
                        event.accepted = true
                    }
                }

                delegate: ColumnLayout {
                    id: message

                    required property var modelData
                    required property int index
                    readonly property bool mine: message.modelData.direction === "out"
                    // Each day said once, over its first message.
                    readonly property bool newDay: message.index === 0 || page.messages[message.index - 1].day !== message.modelData.day

                    width: thread.width - 14
                    spacing: 6

                    RowLayout {
                        visible: message.newDay
                        Layout.fillWidth: true
                        Layout.topMargin: message.index > 0 ? 10 : 2
                        spacing: 10

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: page.theme.line
                        }
                        Label {
                            text: message.modelData.day
                            textFormat: Text.PlainText
                            font.pixelSize: 12
                            color: page.theme.muted
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: page.theme.line
                        }
                    }

                    // The message, on its side: yours on the right, theirs on the left.
                    Item {
                        Layout.fillWidth: true
                        implicitHeight: block.implicitHeight

                        Rectangle {
                            id: block

                            x: message.mine ? parent.width - block.width : 0
                            // Rounded up, and a little more: a text as wide as its line never wraps its last word.
                            width: Math.min(parent.width * 0.78, Math.ceil(Math.max(from.implicitWidth, wordsWidth.implicitWidth, metaWidth.implicitWidth, media.implicitWidth, again.visible ? again.implicitWidth : 0)) + 26)
                            implicitHeight: column.implicitHeight + 16
                            radius: page.theme.radius
                            color: message.mine ? page.theme.button : page.theme.surface
                            // The text a link opened: ringed, to be found among the others.
                            border.width: page.reachedText !== "" && message.modelData.address === page.reachedText ? 2 : 0
                            border.color: page.theme.accent

                            // Its menu: a right click anywhere on it, a long press on a touch screen.
                            TapHandler {
                                acceptedButtons: Qt.RightButton
                                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                                onTapped: page.textMenu(message.modelData, words.selectedText !== "" ? words.selectedText : words.plain)
                            }
                            TapHandler {
                                acceptedDevices: PointerDevice.TouchScreen
                                onLongPressed: page.textMenu(message.modelData, words.plain)
                            }

                            // The words' and the line's widths unwrapped: a short text keeps to one line.
                            Label {
                                id: wordsWidth

                                visible: false
                                text: words.plain
                                textFormat: Text.PlainText
                                font: words.font
                            }
                            Label {
                                id: metaWidth

                                visible: false
                                text: meta.text
                                textFormat: Text.PlainText
                                font: meta.font
                            }

                            ColumnLayout {
                                id: column

                                x: 12
                                y: 8
                                width: block.width - 24
                                spacing: 4

                                Label {
                                    id: from

                                    visible: message.modelData.from !== ""
                                    Layout.fillWidth: true
                                    text: message.modelData.from
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    font.pixelSize: 13
                                    font.weight: Font.DemiBold
                                    color: page.theme.muted
                                }
                                // A multimedia message's media: a picture here shown; the others opened or saved; one not here said why.
                                ColumnLayout {
                                    id: media

                                    visible: message.modelData.parts.length > 0
                                    Layout.fillWidth: true
                                    spacing: 4

                                    Repeater {
                                        model: message.modelData.parts

                                        delegate: ColumnLayout {
                                            id: shown

                                            required property var modelData
                                            readonly property bool here: shown.modelData.hash !== ""
                                            // A picture's copy for the page; the other media copied only when opened.
                                            // Opened off the window's thread; its box is set, so the rows stay.
                                            property string picture: ""

                                            Component.onCompleted: {
                                                if (!shown.here || shown.modelData.kind !== "picture")
                                                    return
                                                page.actOff("media", { hash: shown.modelData.hash, ct: shown.modelData.ct }, answer => {
                                                    // The row may be gone by then.
                                                    if (shown)
                                                        shown.picture = answer.url || ""
                                                })
                                            }

                                            Layout.fillWidth: true
                                            spacing: 2

                                            // Read at the width it is drawn at, at most: a phone's photo
                                            // read whole held some 48 MB, drawn 320 pixels wide.
                                            // Its box set before it loads: a row whose height changed as its
                                            // picture came moved the thread, which made rows again, each
                                            // opening its picture again (the window froze on long threads).
                                            Image {
                                                id: photo

                                                visible: shown.here && shown.modelData.kind === "picture"
                                                Layout.preferredWidth: Math.min(320, column.width)
                                                Layout.preferredHeight: visible ? 240 : 0
                                                horizontalAlignment: Image.AlignLeft
                                                sourceSize.width: Math.ceil(320 * Screen.devicePixelRatio)
                                                source: shown.picture
                                                fillMode: Image.PreserveAspectFit
                                                asynchronous: true
                                                Accessible.name: shown.modelData.said
                                            }
                                            Label {
                                                Layout.fillWidth: true
                                                text: shown.modelData.said + (shown.modelData.name !== "" ? "  ·  " + shown.modelData.name : "")
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                font.pixelSize: 13
                                                color: page.theme.muted
                                            }
                                            RowLayout {
                                                visible: shown.here
                                                spacing: 4

                                                Button {
                                                    flat: true
                                                    text: page.sioul.text("texts-open")
                                                    onClicked: page.actOff("media", { hash: shown.modelData.hash, ct: shown.modelData.ct }, answer => {
                                                        if (answer.url)
                                                            page.opener(answer.url)
                                                    })
                                                }
                                                Button {
                                                    flat: true
                                                    text: page.sioul.text("texts-save")
                                                    onClicked: page.save(shown.modelData)
                                                }
                                            }
                                        }
                                    }
                                }
                                // Its words: selected with the mouse and copied (Ctrl+C, or the menu),
                                // their web links clickable, opened in the browser (25 October 2026).
                                TextEdit {
                                    id: words

                                    readonly property string plain: message.modelData.body !== "" ? message.modelData.body : (message.modelData.picture && message.modelData.parts.length === 0 ? page.sioul.text("phonemsgs-picture") : "")

                                    objectName: "textsWords"
                                    visible: words.plain !== ""
                                    Layout.fillWidth: true
                                    // rich on purpose: escaped in Rust, web links alone made (`reading::linkify_whole`), nothing loads.
                                    text: message.modelData.html || page.theme.escaped(words.plain).replace(/\n/g, "<br>")
                                    textFormat: TextEdit.RichText
                                    readOnly: true
                                    selectByMouse: true
                                    persistentSelection: true
                                    wrapMode: TextEdit.Wrap
                                    font.family: page.theme.readingFamily || page.theme.windowFamily || Application.font.family
                                    font.pixelSize: page.theme.readingSize
                                    color: page.theme.text
                                    selectionColor: page.theme.accent
                                    onLinkActivated: link => page.openLink(link)

                                    HoverHandler {
                                        cursorShape: words.hoveredLink !== "" ? Qt.PointingHandCursor : Qt.IBeamCursor
                                    }
                                    TapHandler {
                                        acceptedButtons: Qt.RightButton
                                        onTapped: page.textMenu(message.modelData, words.selectedText !== "" ? words.selectedText : words.plain)
                                    }
                                }
                                // Its time (when it was written); for a text that reached the phone
                                // 5 minutes or more later, when it arrived; for a text sent from here,
                                // what became of it, in words.
                                Label {
                                    id: meta

                                    objectName: "textsMeta"
                                    Layout.fillWidth: true
                                    text: message.modelData.time + (message.modelData.late ? "  ·  " + message.modelData.late : "") + (message.modelData.said ? "  ·  " + message.modelData.said.text : "") + (message.modelData.deleted ? "  ·  " + page.sioul.text("texts-deleted-on-phone") : "")
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 12
                                    horizontalAlignment: message.mine ? Text.AlignRight : Text.AlignLeft
                                    color: page.theme.muted
                                }
                                // What is tied to it (a task made from it, a note quoting it…), each
                                // a link to its card (docs/texts.md, "A text is an object").
                                Flow {
                                    id: tiedTo

                                    readonly property var rows: message.modelData.address ? (page.ties[message.modelData.address] || []) : []

                                    objectName: "textsTies"
                                    visible: tiedTo.rows.length > 0
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Label {
                                        text: page.sioul.text("texts-tied")
                                        textFormat: Text.PlainText
                                        font.pixelSize: 12
                                        color: page.theme.muted
                                    }
                                    Repeater {
                                        model: tiedTo.rows

                                        delegate: Link {
                                            required property var modelData

                                            objectName: "textsTie"
                                            theme: page.theme
                                            text: modelData.title || ""
                                            name: modelData.title || ""
                                            font.pixelSize: 12
                                            onActivated: page.window.openThing(modelData)
                                        }
                                    }
                                }
                                Button {
                                    id: again

                                    visible: !!message.modelData.said && message.modelData.said.again
                                    Layout.alignment: message.mine ? Qt.AlignRight : Qt.AlignLeft
                                    flat: true
                                    text: page.sioul.text("texts-again")
                                    onClicked: {
                                        const id = page.openId
                                        again.enabled = false
                                        page.actOff("again", { key: message.modelData.key }, answer => {
                                            if (again)
                                                again.enabled = true
                                            if (page.openId === id)
                                                page.said = answer.said || ""
                                            page.heldText = ""
                                            page.reload()
                                            Qt.callLater(() => thread.positionViewAtEnd())
                                        })
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // A long text still on its way to the phone, its last parts not come
            // (docs/texts.md, "Parts still on their way"): said quietly under the thread.
            Repeater {
                model: page.talk !== null ? (page.talk.on_the_way || []) : []

                delegate: Label {
                    id: onTheWay

                    required property var modelData

                    objectName: "textsOnTheWay"
                    Layout.fillWidth: true
                    text: onTheWay.modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: page.theme.muted
                }
            }
            Label {
                visible: page.said !== ""
                Layout.fillWidth: true
                text: page.said
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }
            Label {
                visible: page.talk !== null && !page.talk.can_write
                Layout.fillWidth: true
                text: page.sioul.text("texts-group-read-only")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            Rectangle {
                visible: page.talk !== null && page.talk.can_write
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: page.theme.line
            }
            // What an AI agent drafted here (docs/mcp.md, "Texts"): its words go in the
            // box with Use it, and sending stays yours; Discard takes it away. Never sent by itself.
            Repeater {
                model: page.talk !== null && (page.talk.can_write || (page.onPhone && !page.talk.group)) ? (page.talk.drafts || []) : []

                delegate: ColumnLayout {
                    id: agentDraft

                    required property var modelData
                    required property int index

                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        text: page.sioul.text("texts-agent-draft") + "  ·  " + agentDraft.modelData.when
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.pixelSize: 13
                        color: page.theme.muted
                    }
                    Label {
                        Layout.fillWidth: true
                        text: agentDraft.modelData.body
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 4

                        Button {
                            objectName: "textsUseDraft"
                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                            flat: true
                            text: page.sioul.text(page.onPhone ? "texts-use-in-app" : "texts-agent-draft-use")
                            enabled: page.onPhone || (page.sendingTo === "" && !page.taking)
                            onClicked: page.useDraft(agentDraft.index)
                        }
                        Button {
                            flat: true
                            text: page.sioul.text("texts-agent-draft-discard")
                            onClicked: {
                                page.actOff("draft-discard", { id: agentDraft.modelData.id }, () => page.reload())
                            }
                        }
                    }
                }
            }

            // What you attach, each as it will go: a picture as it was written
            // again, with its size; the others by their kind and size. While they
            // are made, said so.
            Flow {
                objectName: "textsAttached"
                visible: page.talk !== null && page.talk.can_write && (page.attached.length > 0 || page.attaching)
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: page.attached

                    delegate: Rectangle {
                        id: chip

                        required property var modelData
                        required property int index
                        readonly property bool picture: chip.modelData.kind === "picture"

                        width: Math.min(chipColumn.implicitWidth + 16, threadColumn.width)
                        height: chipColumn.implicitHeight + 12
                        radius: page.theme.radius
                        color: page.theme.surface
                        border.color: page.theme.line

                        ColumnLayout {
                            id: chipColumn

                            x: 8
                            y: 6
                            width: chip.width - 16
                            spacing: 2

                            // Read at the size it is drawn at; its box set before it loads.
                            Image {
                                visible: chip.picture
                                Layout.preferredWidth: 120
                                Layout.preferredHeight: chip.picture ? 90 : 0
                                horizontalAlignment: Image.AlignLeft
                                sourceSize.width: Math.ceil(120 * Screen.devicePixelRatio)
                                source: chip.picture ? chip.modelData.url : ""
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                                cache: false
                                Accessible.name: chip.modelData.said
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 4

                                Label {
                                    Layout.fillWidth: true
                                    text: chip.modelData.said
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    font.pixelSize: 12
                                    color: page.theme.muted
                                }
                                RemoveButton {
                                    enabled: !page.attaching && page.sendingTo === ""
                                    what: page.sioul.text("ui-remove")
                                    onClicked: page.unattach(chip.index)
                                }
                            }
                        }
                    }
                }
                Label {
                    visible: page.attaching
                    text: page.sioul.text("texts-attach-making")
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: page.theme.muted
                }
            }
            // Why the others did not go, in words.
            Repeater {
                model: page.talk !== null && page.talk.can_write ? page.attachSaid : []

                delegate: Label {
                    required property string modelData

                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: page.theme.muted
                }
            }

            // On a phone, texts are written in its messages app (Sioul is not the SMS app): Reply opens it there.
            ColumnLayout {
                visible: page.onPhone && !page.talk.group
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: page.sioul.text("texts-phone-writes-there")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: page.theme.muted
                }
                Button {
                    objectName: "textsReplyInApp"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    text: page.sioul.text("texts-reply-in-app")
                    icon.name: "document-send"
                    icon.color: page.theme.text
                    onClicked: page.opener("sms:" + page.openId)
                }
            }
            // Writing: the phone sends it, filed by Android in its own messages.
            RowLayout {
                visible: page.talk !== null && page.talk.can_write
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8

                ScrollView {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    Layout.maximumHeight: 140

                    TextArea {
                        id: draft

                        objectName: "textsDraft"
                        placeholderText: page.sioul.text("texts-write")
                        readOnly: page.sendingTo !== "" && page.sendingTo === page.openId
                        wrapMode: TextEdit.Wrap
                        Accessible.name: page.sioul.text("texts-write")
                        onTextChanged: page.count()
                        // Ctrl+Enter sends it, as Send does, while Send can be pressed; Enter is a new line.
                        Keys.onPressed: event => {
                            if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && (event.modifiers & Qt.ControlModifier)) {
                                event.accepted = true
                                Qt.inputMethod.commit()
                                if (sendButton.enabled && !event.isAutoRepeat)
                                    page.send()
                            }
                        }

                        background: Rectangle {
                            color: page.theme.field
                            radius: page.theme.radius
                            border.color: draft.activeFocus ? page.theme.focusEdge : page.theme.edge
                            border.width: draft.activeFocus ? 2 : 1
                        }
                    }
                }
                ColumnLayout {
                    spacing: 2

                    Button {
                        id: sendButton

                        objectName: "textsSend"
                        enabled: !page.attaching && page.sendingTo === "" && !page.taking && (draft.text.trim() !== "" || page.attached.length > 0) && page.counted.over !== true
                        text: page.sioul.text("texts-send")
                        icon.name: "document-send"
                        icon.color: page.theme.text
                        onClicked: page.send()
                    }
                    // Offered once your phone said what its carrier takes (decision 11).
                    Button {
                        objectName: "textsAttach"
                        visible: page.talk !== null && page.talk.attach === true
                        enabled: !page.attaching && page.sendingTo === ""
                        flat: true
                        text: page.sioul.text("ui-attach")
                        icon.name: "mail-attachment"
                        icon.color: page.theme.text
                        onClicked: choosing.open()
                    }
                    PhraseButton {
                        id: phraseButton

                        sioul: page.sioul
                        theme: page.theme
                        flat: true
                        enabled: page.sendingTo === ""
                        about: ({ name: page.talk !== null ? page.talk.title : "" })
                        onPicked: (text, toFill) => {
                            phraseButton.put(draft, text, toFill)
                            page.said = toFill
                        }
                        onFailed: problem => page.said = problem
                    }
                    Label {
                        Layout.maximumWidth: 160
                        text: page.counted.said || ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: page.theme.muted
                    }
                }
            }
        }
    }

    // Files dropped anywhere on the page are attached to the conversation open;
    // while they are held over it, what letting them go does.
    DropArea {
        id: dropping

        anchors.fill: parent
        enabled: page.talk !== null && page.talk.can_write
        onEntered: drag => drag.accepted = drag.hasUrls
        onDropped: drop => {
            if (drop.hasUrls) {
                drop.accept()
                page.attachFiles(drop.urls)
            }
        }

        Rectangle {
            visible: dropping.containsDrag
            anchors.fill: parent
            anchors.margins: page.theme.gap
            radius: page.theme.radius
            color: page.theme.surface
            opacity: 0.92
            border.color: page.theme.line

            Label {
                anchors.centerIn: parent
                width: Math.min(parent.width - 48, 420)
                horizontalAlignment: Text.AlignHCenter
                text: page.talk !== null && page.talk.attach === true ? page.sioul.text("texts-attach-drop") : (page.talk !== null ? page.talk.attach_said || "" : "")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.text
            }
        }
    }

    // The search through the texts' words: in the title's row, or under it in a narrow window.
    Later {
        id: deleteChoice

        sourceComponent: Component {
            ConfirmDialog {
                sioul: page.sioul
                theme: page.theme
                onConfirmed: {
                    page.actOff("delete", { id: page.openId }, page.settled)
                    page.closeHere()
                }
            }
        }
    }

    // A text's menu: its words copied; something new made from it (AddMenu.qml, the one
    // table of what Add makes from what); a tie to what exists; its card.
    Later {
        id: copyMenu

        sourceComponent: Component {
            SioulMenu {
                id: textMenu

                readonly property var source: page.sourceOf(page.menuText)

                MenuItem {
                    objectName: "textsCopy"
                    text: page.sioul.text("texts-copy")
                    onTriggered: page.window.copy(page.copying)
                }
                AddMenu {
                    id: textAdd

                    objectName: "textsAddMenu"
                    sioul: page.sioul
                    window: page.window
                    kindIcons: page.theme.kindIcons
                    source: textMenu.source
                    enabled: textMenu.source !== null
                    onMade: kind => page.readTies(page.talk)
                }
                MenuItem {
                    objectName: "act:link"
                    enabled: textMenu.source !== null
                    text: page.sioul.text("ui-link-existing")
                    onTriggered: page.window.linkFrom(textMenu.source)
                }
                MenuItem {
                    objectName: "textsDetails"
                    enabled: textMenu.source !== null
                    text: page.sioul.text("texts-details")
                    onTriggered: page.details(page.menuText)
                }
            }
        }
    }

    // Add ▾ over the conversation: from its newest text received.
    Later {
        id: talkAddMenu

        sourceComponent: Component {
            AddMenu {
                objectName: "textsTalkAddMenu"
                sioul: page.sioul
                window: page.window
                kindIcons: page.theme.kindIcons
                source: page.sourceOf(page.newestText)
                onMade: kind => page.readTies(page.talk)
            }
        }
    }
}
