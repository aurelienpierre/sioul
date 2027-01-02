// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one side card of every type that is not a task, an event or a message
// (the side cards' design of 23 December 2026): a project, a paper, a
// budget… on the event card's frame (CardFrame.qml, `pilled`, `light`),
// filled from its type's table (`sioul_core::sheets`), never written by
// hand for one type. The bar says the type, or « Nouveau projet »; the title
// is its one field asked; then its pills (what files it, then its own
// values), « + Détail » last, whose first line, « Tous les détails », shows
// every field it does not have yet, one under the other, for whoever wants
// to fill them all; then the blocks of its body (a text, lines), each under
// its heading; and the links' bar. A card shows what a thing has: a detail
// with no value is a line of « + Détail », never an empty field.
//
// No « Enregistrer »: each change is one field, shown at once, written by
// the forms' own thread (`changeThing`), said in the status line with «
// Annuler ». A new thing opens as this same card (`startNew`): its title a
// field, every pill and detail held on the card, made with them all at Enter
// (or the card left with a title) in one change (`makeThing`); closed with
// nothing typed, nothing is made.
//
// Read whole off the window's thread (`ask("thing-card")`, `ask("new-thing")`).
// No letter is a key of the card: Tab and Shift+Tab go through the title,
// the pills, the fields and the links' bar; Enter or Space on a pill opens
// its editor; Ctrl+Enter makes a new one, the focus staying where it is.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

CardFrame {
    id: card

    required property var window
    // The type and the thing shown ("" while a new one is being made).
    property string kind: ""
    property string thingId: ""
    // What the card read: {kind, id, uri, title, sheet: {kind, new, spots, presets, blocks},
    // record, shown, options, making}; {problem} when it cannot be read; null before.
    property var thing: null
    readonly property bool there: card.thing !== null && card.thing.sheet !== undefined
    readonly property var spots: card.there ? card.thing.sheet.spots : []
    readonly property var askedSpot: card.spots.find(s => s.place === "asked") || { field: "title", word: "", editor: "line", place: "asked" }
    // A new thing, before its title makes it: its title as typed, what its card held, the
    // ties « Lier à… » held ({uri, title, kind}), and once asked, the order's token.
    property string typedTitle: ""
    // The name it was given in its record alone (`tookNew`): a contact's, a person's, a supply's.
    property string titleGiven: ""
    property var held: ({})
    property var heldTies: []
    property string makingToken: ""
    property int makingOpened: -1
    property bool makeAsked: false
    // What it was opened with (« Ajouter », a page): {title, tie, …its fields}.
    property var fill: ({})
    // What may make a new one in place of its asked field (`Sheet::stand_in`: a file's
    // bookmark, its file chosen, no address), and whether it is chosen.
    readonly property var standIn: card.making ? card.spots.find(s => s.only_new === true && s.editor === "file" && s.from === card.askedSpot.field) || null : null
    readonly property bool standInHeld: card.standIn !== null && String(card.held[card.standIn.field] || "") !== ""
    // That stand-in's chooser to open as the new card shows (the Bookmarks page's « Ajouter un
    // fichier »: its chooser first), given by the host (`CardHost.thingFollows`): its field, or "".
    property string chooseAsked: ""
    // The details asked in « + Détail », shown until the card goes to another thing.
    property var added: ({})
    // « Tous les détails »: every field shown, ready (not remembered from one card to the next,
    // but asked by the inventory for a supply's card, the owner's precision of 23 December 2026).
    property bool allDetails: false
    property int tokens: 0
    // The host's opening it was last shown for (CardHost.qml, `thingFollows`).
    property int openedAt: -1
    // Lines added by « Ajouter » with no words yet, by field (kept on the card alone: a line is
    // written once it holds words, review 31 R31-4), and the line the caret is in, given back
    // to it when the card is read again.
    property var pendingLines: ({})
    property var focusLine: null
    // Words being typed in a line or an entry's part, not yet written ({field, index, part,
    // read, begun}: what the field held, and that row's line, when the typing began): the card's
    // reads wait meanwhile (`parked`), so that no row is made again nor refilled under them, and
    // their write is checked against what was read then (`typedEnds`, review 70 R70-1).
    property var typing: null
    // The card's own writes not read back yet, by field ({before, sent, tokens, written, over}:
    // the field as last read, as last sent, the writes not answered yet, the field as the last
    // answer says the file holds it (things.rs `written_as_read`), and whether the card shows a
    // read since that does not say that write). A read is the card's own write only when it says
    // what that answer says: the writer's layout (a number, an address, an id given) is never
    // taken for a change made meanwhile, and a read made before the write, or between two of
    // them, is never taken for it (`sameBut`, reviews 70 R70-N1, 72 R72-N5, 75 R75-2).
    property var ownWrites: ({})
    // The card's own writes taken as written, by field ({sent, written}): a list opened on a line
    // as sent, which then shows that line as the file holds it, has not moved (review 76 R76-5).
    property var laid: ({})
    // The card read again while words were typed: shown once they are written or left.
    property var parked: null
    // That read being shown (`showParked`): the rows it makes again end the editing of a field
    // that had the caret as they go (a field in a Loader: a label box, a place's part), and
    // write nothing then (review 73 R73-1).
    property bool showing: false
    // Words a write refused as changed meanwhile leaves in their row ({field, index, part,
    // words}), for the row made again in its place by the card read again (`takeBack`).
    property var giveBack: null
    // A bookmark's capture to read in its block (the capture bar's « Lire »), given by the host
    // at each opening (`CardHost.thingFollows`): "" then the capture, so that the same one
    // asked again is read again (review 51–53 R5153-4).
    property string readAsked: ""
    // A code read from the Stocks page for a supply's block ({read, lookUp, made}), given by the
    // host at each opening (`CardHost.thingFollows`): null then the code, so that the same one
    // given again is taken again (card-unity step 14).
    property var codeAsked: null
    // The field whose editor is open under its pill, and that pill.
    property var editing: null
    property Item editAnchor: card
    // The fields the thing keeps as they are (a bank's line's amount and day, card-unity step
    // 11), and why: their pills open no editor, a press says why in the status line.
    readonly property var fixed: card.there && card.thing.record && Array.isArray(card.thing.record.fixed) ? card.thing.record.fixed : []
    // What a new thing's line gives as it is typed, for the types whose table reads it
    // (`thingLine`: a movement's « Boulangerie −12,40 hier », its amount and its day):
    // {title, fields, shown}; nothing for the others. Only what the person typed is read: a
    // title the card was given (a letter's sender « CAF 93 », a task's « Payer cantine 45 »)
    // is a title while it is left as it was, never a line (review 51–53 R5153-2).
    readonly property string typedLine: {
        const typed = card.titleTyping.trim() !== "" ? card.titleTyping : card.typedTitle
        const given = [card.fill ? card.fill.title : "", card.titleGiven].filter(t => typeof t === "string" && t.trim() !== "")
        return given.some(t => t.trim() === typed.trim()) ? "" : typed
    }
    // Shown in a page's place rather than the window's card place (a person's page in Contacts,
    // PersonPage.qml): the type's own block is the page's (`PersonBlock`), « Sa page » is not offered.
    readonly property bool inPage: card.host !== null && card.host !== undefined && card.host.inPage === true
    readonly property var lineRead: card.making && card.there && (card.thing.sheet.reads || []).length > 0 && card.typedLine.trim() !== "" && typeof card.sioul.thingLine === "function" ? JSON.parse(card.sioul.thingLine(card.kind, card.typedLine) || "{}") : ({})

    typeKind: card.kind
    typeWord: card.making && card.there ? card.thing.sheet["new"] : ""
    title: card.making ? card.typedTitle : card.there ? card.thing.title : card.thing !== null && card.thing.problem ? card.thing.problem : ""
    pilled: true
    light: true
    // A field kept as it is (a contact of a book you only read, card-unity step 13e): its title too.
    titleWritable: card.there && card.fixed.indexOf(card.askedSpot.field) < 0
    // A contact's first ties under its fields, as the frame draws them (card-unity §3.2).
    tiesUri: card.there && !card.making && card.kind === "contact" ? card.thing.uri || "" : ""
    // A file chosen in place of its address: its name until a title is typed.
    titlePlaceholder: card.making ? (card.standInHeld ? card.wordsOf(card.standIn, card.held[card.standIn.field]) : card.askedSpot.word) : ""
    heldCount: card.heldTies.length
    toolSource: card.there && !card.making && (card.thing.uri || "") !== "" ? { uri: card.thing.uri, kind: card.kind, key: card.thing.id, title: card.thing.title } : null
    // A thing that is never removed (your own card, `record.stays`): Delete greyed.
    deletable: card.there && !card.making && !(card.thing.record && card.thing.record.stays === true)
    onDeleteAsked: card.remove()
    onTitleWritten: title => {
        if (card.making)
            card.typedTitle = title
        else
            card.change(card.askedSpot, title)
    }
    onTitleCleared: {
        if (card.making)
            card.typedTitle = ""
    }
    onTitleAccepted: card.makeNow()
    onLinkAsked: card.tiePicker().show({ uri: "" }, "")

    // ---------------------------------------------------------------- reading

    readonly property Asked cardAsk: Asked {
        sioul: card.sioul
        kind: "thing-card"
        onArrived: text => card.took(text)
    }
    readonly property Asked newAsk: Asked {
        sioul: card.sioul
        kind: "new-thing"
        onArrived: text => card.tookNew(text)
    }

    // A thing's card: `kind` and its id; `details` shows every field at once (the inventory).
    function show(kind, id, details) {
        card.leave()
        card.making = false
        card.kind = kind
        card.thingId = id
        card.thing = null
        card.added = ({})
        card.allDetails = details === true
        card.held = ({})
        card.heldTies = []
        card.makingToken = ""
        card.titleEditing = false
        card.pendingLines = ({})
        card.focusLine = null
        card.typing = null
        card.parked = null
        card.giveBack = null
        card.ownWrites = ({})
        card.laid = ({})
        card.signatureLeft()
        card.cardAsk.args = JSON.stringify({ kind: kind, id: id })
        card.cardAsk.again()
    }

    function took(text) {
        if (card.making)
            return
        const read = JSON.parse(text || "{}")
        if (read.kind !== card.kind || (read.id || "") !== card.thingId)
            return
        // Words being typed: shown once they are written or left (`typedEnds`, review 70 R70-1).
        if (card.typing !== null) {
            card.parked = text
            return
        }
        card.thing = read
        card.ownWrites = card.ownLeft(read)
        if (read.title)
            card.host.named(read.id || "", read.title)
    }

    // The card's own writes a read just shown leaves not read back (review 75 R75-2). A write not
    // answered yet stays, for that read may have been made before it reached the file: the card
    // then shows a read that does not say it (`over`), from which nothing is written (`change`,
    // `typedEnds`) until the read of that write comes. A write answered is read back, whatever
    // the read says: it was asked after that answer (`written`); said as written, its lines as
    // sent and as written are kept for a list open on one of them (`laid`). A read held back that
    // a write of the card's was put into (`change`, its `patched`) keeps it (review 73 R73-N4).
    function ownLeft(read) {
        const patched = Array.isArray(read.patched) ? read.patched : []
        const left = {}
        for (const field in card.ownWrites) {
            const own = card.ownWrites[field]
            const value = card.valueIn(read.record || null, field)
            if (patched.indexOf(field) >= 0)
                left[field] = own
            else if (own.tokens.length > 0)
                left[field] = Object.assign({}, own, { over: card.canonical(value) !== card.canonical(own.sent) })
            else if (own.written !== undefined && card.canonical(value) === card.canonical(own.written))
                card.layOut(field, own)
        }
        return left
    }

    // The card's own write of `field` said as written: its lines as sent and as the file holds
    // them, for a list opened on one of them (`ownLayout`).
    function layOut(field, own) {
        const laid = Object.assign({}, card.laid)
        laid[field] = { sent: own.sent, written: own.written }
        card.laid = laid
    }

    // Whether a list opened on `opened` (its line, `canonical`), whose row now holds `now`, saw
    // the card's own write of that line come back as the file holds it, and nothing else move
    // (review 76 R76-5).
    function ownLayout(field, index, opened, now) {
        const laid = card.laid[field]
        if (!laid || !Array.isArray(laid.sent) || !Array.isArray(laid.written) || index >= laid.sent.length || index >= laid.written.length)
            return false
        return card.canonical(laid.sent[index]) === opened && card.canonical(laid.written[index]) === card.canonical(now)
    }

    // The answer to a write of the card's own (`token`, among its field's `tokens`): the field as
    // the file holds it after that write (`written`), or a refusal. Once every write of that field
    // is answered, the card takes the last answer as its own write: its record says the field as
    // written (`takeWritten`), so that a second change pairs with its lines as the file holds them
    // and a read that says it is its own, never another device's change (reviews 70 R70-N1, 72
    // R72-N5); refused, the card is left to its read again. Words typed in that field meanwhile
    // take it at their end (`typedEnds`); a read shown since that does not say it waits for the
    // read asked now (`over`).
    function ownAnswered(read, token) {
        const field = read.field || ""
        const own = card.ownWrites[field]
        if (!own || token === "" || own.tokens.indexOf(token) < 0)
            return
        const answered = Object.assign({}, own, { tokens: own.tokens.filter(t => t !== token), written: (read.problem || "") === "" && read.written !== undefined ? read.written : undefined })
        const left = Object.assign({}, card.ownWrites)
        if (answered.tokens.length === 0 && answered.written === undefined)
            delete left[field]
        else
            left[field] = answered
        card.ownWrites = left
        if (answered.tokens.length > 0 || answered.written === undefined)
            return
        if (answered.over) {
            if (card.canonical(card.valueOf(field)) === card.canonical(answered.written))
                card.takeWritten(field)
            return
        }
        if (card.typing === null || card.typing.field !== field)
            card.takeWritten(field)
    }

    // The card's own write of `field`, answered, taken as the file holds it: its record says the
    // field as written (each line with what it was read as: a contact's `was`, a person's id), the
    // rows it makes again saying nothing (`showing`), and the write read back.
    function takeWritten(field) {
        const own = card.ownWrites[field]
        if (!own || own.written === undefined)
            return
        card.layOut(field, own)
        const left = Object.assign({}, card.ownWrites)
        delete left[field]
        card.ownWrites = left
        if (JSON.stringify(card.valueOf(field)) === JSON.stringify(own.written))
            return
        const showing = card.showing
        card.showing = true
        try {
            card.thing = Object.assign({}, card.thing, { record: card.withValue(card.thing.record, field, own.written) })
        } finally {
            card.showing = showing
        }
    }

    // The card read while words were typed, shown now.
    function unpark() {
        const parked = card.parked
        card.parked = null
        if (parked !== null)
            card.took(parked)
    }

    // The same, from the end of words typed or a write: while the rows are made again, the end
    // of a field's editing that they cause writes nothing (`showing`). `gone`: the field whose
    // new line was refused, which goes with its words, no longer waiting among the lines added
    // (review 73 R73-N3: « Ajouter » then leaves one empty line, not two).
    function showParked(gone) {
        card.showing = true
        try {
            card.unpark()
            if (gone)
                card.lessPending(gone)
        } finally {
            card.showing = false
        }
    }

    // Words begin to be typed in row `index` of `field` (`part`: an entry's part): the card's
    // reads wait until they are written or left, and what the field holds now is kept to check
    // their write against (`typedEnds`).
    function typingBegins(field, index, part) {
        const typed = card.typing
        if (typed !== null && typed.field === field && typed.index === index && typed.part === (part || ""))
            return
        // The card's own write answered and not read back: the field as written, never as sent
        // (review 72 R72-N5).
        const own = card.ownWrites[field]
        const read = own && own.tokens.length === 0 && own.written !== undefined && !own.over ? own.written : card.valueOf(field)
        card.typing = { field: field, index: index, part: part || "", read: read, begun: card.lineAt(read, index) }
    }

    // Row `index` of a field's value: a list's line (null past its end), else the one entry.
    function lineAt(value, index) {
        if (Array.isArray(value))
            return index < value.length ? value[index] : null
        return value === undefined ? null : value
    }

    // Words typed in row `index` of `field` (`part`: an entry's part, a line's label) written
    // (`changed`) or left as they were: the card's reads wait no more. Their write is refused
    // when the card was read again meanwhile with that field changed (another device's change, a
    // hand's edit): nothing is written, the card shows the field as read, and says so. The words
    // stay in their row only when Enter ended them (`still`: the row keeps the caret) and it
    // still holds the same line (a new line's, while the field keeps its count): typing goes on
    // there. Left (Tab, a click, the card closed), they go and no row takes the caret back, so
    // that the card never waits on a row nobody types in (review 72 R72-1); never given to
    // another line (review 70 R70-1). True: refused, nothing to write.
    function typedEnds(field, index, part, words, changed, still) {
        // A row made again by a read being shown: its editing ends as it goes, nothing written.
        if (card.showing)
            return true
        const typed = card.typing
        if (typed === null || typed.field !== field || typed.index !== index || typed.part !== (part || ""))
            return false
        card.typing = null
        const parked = card.parked === null ? null : JSON.parse(card.parked)
        let fresh = parked !== null && parked.kind === card.kind && (parked.id || "") === card.thingId ? card.valueIn(parked.record || null, field) : undefined
        // No read came, but the card's own write of that field was answered meanwhile: the field
        // as its answer says the file holds it is the read (`ownAnswered`, review 70 R70-N1).
        const own = card.ownWrites[field]
        const answered = fresh === undefined && own !== undefined && own.tokens.length === 0 && own.written !== undefined && !own.over
        if (answered)
            fresh = own.written
        // The card shows a read that does not say its own write of that field (one made before
        // it): nothing goes from it, which would put that write back as it was, until the read
        // that says it comes (review 75 R75-2).
        const waits = fresh === undefined && own !== undefined && own.over === true
        const shown = () => {
            if (answered)
                card.takeWritten(field)
            card.showParked()
        }
        if (!changed || (fresh === undefined && !waits) || (fresh !== undefined && card.sameBut(fresh, typed))) {
            shown()
            return false
        }
        const now = card.lineAt(fresh !== undefined ? fresh : card.valueOf(field), index)
        const count = fresh !== undefined ? fresh : card.valueOf(field)
        const kept = still === true && (typed.begun === null ? Array.isArray(count) && Array.isArray(typed.read) && count.length === typed.read.length : now !== null && card.canonical(now) === card.canonical(typed.begun))
        card.sioul.status = card.sioul.text(kept ? "card-changed-since-kept" : "card-changed-since")
        if (!kept && card.focusLine !== null && card.focusLine.field === field && card.focusLine.index === index)
            card.focusLine = null
        card.giveBack = kept ? { field: field, index: index, part: typed.part, words: words } : null
        if (answered)
            card.takeWritten(field)
        card.showParked(!kept && typed.begun === null ? field : "")
        card.giveBack = null
        // Typing goes on over the field as now shown; the card's own write not read back stays
        // (`ownWrites`): a read that then says it as its answer does is no change.
        if (kept)
            card.typing = { field: field, index: index, part: typed.part, read: card.valueOf(field), begun: now }
        if (waits)
            card.askOwnRead(field)
        return true
    }

    // The read that ends an `over` write of `field` once every write of it is answered: asked
    // again at each refusal it causes, for the one its answer asked (`written`) may never come
    // (asked.rs keeps one ask of a kind, and every card asks « thing-card »: another card's read
    // asked meanwhile replaces it, review 78 R78-2). While a write is not answered, its answer
    // asks it.
    function askOwnRead(field) {
        const own = card.ownWrites[field]
        if (own !== undefined && own.over === true && own.tokens.length === 0)
            card.cardAsk.againSaid()
    }

    // Whether the field as read again (`fresh`) says what the typing began over (`typed.read`).
    // While the card's own write of that field was not read back, the read is that write only when
    // every write of that field was answered and it says what the last answer says the file holds
    // (`written`: the lines laid out the writer's way, a number as a 4.0 card's `tel:`, an address,
    // a new line given its id): a read made before the write, or between two of them, never
    // passes (reviews 70 R70-N1, 73 R73-2, 74 R74-2, 75 R75-2). Then every line the card's writes
    // did not change pairs by place with the one the typing began over, the count kept, and the
    // line typed in, if the card's writes changed it, was typed over as sent (review 72 R72-N5).
    // The write then goes from the field as read again: nothing of what the typing began over is
    // written but the words typed.
    function sameBut(fresh, typed) {
        const own = card.ownWrites[typed.field]
        // The card shows a read that does not say its own write (`over`): the same read again is
        // no base either (review 75 R75-2).
        if (card.canonical(fresh) === card.canonical(typed.read) && (own === undefined || own.over !== true))
            return true
        if (own === undefined || own.tokens.length > 0 || own.written === undefined || card.canonical(fresh) !== card.canonical(own.written))
            return false
        if (!Array.isArray(fresh))
            return card.canonical(typed.read) === card.canonical(own.sent)
        const sent = Array.isArray(own.sent) ? own.sent : []
        const read = Array.isArray(typed.read) ? typed.read : []
        if (read.length !== fresh.length || sent.length !== fresh.length)
            return false
        const before = Array.isArray(own.before) ? own.before : []
        const touched = k => k >= before.length || card.canonical(before[k]) !== card.canonical(sent[k])
        if (typed.index < sent.length && touched(typed.index) && card.canonical(typed.begun) !== card.canonical(sent[typed.index]))
            return false
        return fresh.every((line, k) => touched(k) || card.canonical(line) === card.canonical(read[k]))
    }

    // Whether a read held back while words are typed (`parked`) changed `field` from what the
    // card shows: a write of it from the card would go over that change.
    function changedWhileTyping(field) {
        if (card.parked === null)
            return false
        const parked = JSON.parse(card.parked)
        return card.canonical(card.valueIn(parked.record || null, field)) !== card.canonical(card.valueOf(field))
    }

    // The words a refused write left for row `index` of `field` (`part`), once: null when none.
    function takeBack(field, index, part) {
        const back = card.giveBack
        if (back === null || back.field !== field || back.index !== index || back.part !== (part || ""))
            return null
        card.giveBack = null
        return back.words
    }

    // A field's value as text to compare: its keys in order, those that only pair a contact's
    // lines with its card aside (`asWritten`: `was`, `at`, `of`, `was_label`).
    function canonical(value) {
        if (Array.isArray(value))
            return "[" + value.map(v => card.canonical(v)).join(",") + "]"
        if (value !== null && typeof value === "object")
            return "{" + Object.keys(value).filter(k => ["was", "at", "of", "was_label"].indexOf(k) < 0).sort().map(k => JSON.stringify(k) + ":" + card.canonical(value[k])).join(",") + "}"
        return JSON.stringify(value === undefined ? null : value)
    }

    // A new thing's card where you are: `fill` its title, a tie (`tie`, an address held as «
    // Lier à… »'s) and fields given (« Ajouter », a page's filter); `details`: every field shown.
    function startNew(kind, fill, details) {
        card.leave()
        card.kind = kind
        card.thingId = ""
        card.making = true
        card.makeAsked = false
        card.fill = fill || ({})
        card.typedTitle = card.fill.title || ""
        card.titleGiven = ""
        card.held = ({})
        card.heldTies = card.fill.tie ? [{ uri: card.fill.tie, title: "", kind: "" }] : []
        card.makingToken = ""
        card.makingOpened = -1
        card.added = ({})
        card.allDetails = details === true
        card.pendingLines = ({})
        card.focusLine = null
        card.typing = null
        card.parked = null
        card.giveBack = null
        card.ownWrites = ({})
        card.laid = ({})
        card.signatureLeft()
        card.thing = null
        const given = Object.assign({}, card.fill)
        delete given.tie
        card.newAsk.args = JSON.stringify({ kind: kind, fill: given })
        card.newAsk.again()
    }

    function tookNew(text) {
        if (!card.making)
            return
        const read = JSON.parse(text || "{}")
        if (read.kind !== card.kind)
            return
        if (read.problem) {
            card.said(read.problem)
            card.making = false
            card.host.close()
            return
        }
        card.thing = read
        // A type asked by a field of a new one's own (a bookmark's address): the title it was
        // given is its title (`fill.title`, in its record), never typed into that field: « Impôts »
        // would become https://Impôts (review 51–53 R5153-5).
        if (card.askedSpot.only_new === true && card.askedSpot.field !== "title" && card.typedTitle !== "" && card.typedTitle === (card.fill.title || ""))
            card.typedTitle = ""
        // A type whose title is a field of its own (`name`: a contact's, whose `title` is their
        // work's) was given it there: it is its title, and makes it as a title given does.
        if (card.askedSpot.only_new !== true && card.askedSpot.field !== "title" && card.typedTitle === "" && card.given(card.askedSpot.field) && typeof card.fill[card.askedSpot.field] === "string") {
            card.titleGiven = card.fill[card.askedSpot.field]
            card.typedTitle = card.titleGiven
        }
        card.writeTitle()
        Qt.callLater(() => {
            if (card.making && card.titleEditing)
                card.titleFocus()
        })
        // Its stand-in's chooser first, when asked (a file's bookmark): its pill shown, the
        // system's chooser open; the file chosen is held, and makes it as the card is left.
        if (card.chooseAsked !== "" && card.standIn !== null && card.standIn.field === card.chooseAsked) {
            const added = Object.assign({}, card.added)
            added[card.standIn.field] = true
            card.added = added
            card.chooseFile(card.standIn)
        }
        card.chooseAsked = ""
        if (card.makeAsked) {
            card.makeAsked = false
            Qt.callLater(card.makeNow)
        }
    }

    function said(problem) {
        if (problem !== "")
            card.sioul.status = problem
    }

    // ---------------------------------------------------------------- values

    // A field of the record, by its name or its part ("billing.kind").
    function valueOf(field) {
        return card.valueIn(card.there ? card.thing.record : null, field)
    }

    // A field of `record`, by its name or its part.
    function valueIn(record, field) {
        let at = record
        for (const part of field.split(".")) {
            if (at === null || at === undefined || typeof at !== "object")
                return null
            at = at[part]
        }
        return at === undefined ? null : at
    }

    function withValue(record, field, value) {
        const out = Object.assign({}, record)
        const parts = field.split(".")
        if (parts.length === 1) {
            out[field] = value
        } else {
            out[parts[0]] = card.withValue(out[parts[0]] || {}, parts.slice(1).join("."), value)
        }
        return out
    }

    // What the card holds, as its editor shows it: a flag ticked or not, the domains a list; on
    // a new thing, what its line gave while nothing was set by hand (a contact's address and
    // number, card-unity step 13e).
    function editorValue(spot) {
        const read = card.lineRead.fields
        const value = card.making && read && read[spot.field] !== undefined && card.held[spot.field] === undefined && !card.given(spot.field) ? read[spot.field] : card.valueOf(spot.field)
        if (spot.editor === "flag")
            return value !== null && JSON.stringify(value) === JSON.stringify(spot.on)
        if (spot.editor === "area")
            return String(value || "").split("+").filter(a => a !== "")
        return value
    }

    // Whether a field says something: a detail with nothing waits in « + Détail ».
    function hasValue(spot) {
        const words = card.there && card.thing.shown ? card.thing.shown[spot.field] : ""
        return (typeof words === "string" && words !== "") || card.lineWords(spot) !== ""
    }

    // Whether what the card was made from gives `field` (a letter's amount, a message's day):
    // a line typed never goes over it.
    function given(field) {
        const value = card.fill ? card.fill[field] : undefined
        return value !== undefined && value !== null && value !== ""
    }

    // What a new thing's line gives a field, in its pill's words, while nothing was set by hand
    // nor given by what it is made from.
    function lineWords(spot) {
        if (!card.making || card.held[spot.field] !== undefined || card.given(spot.field) || !card.lineRead.shown)
            return ""
        const words = card.lineRead.shown[spot.field]
        return typeof words === "string" ? words : ""
    }

    // The words of a value as its pill says them, the card's own while the window has not
    // read it again (a new thing's, a change on its way).
    function wordsOf(spot, value) {
        const options = card.there && card.thing.options ? card.thing.options[spot.editor === "area" ? "areas" : spot.from] || [] : []
        const chosen = v => {
            const found = options.find(o => o.value === v)
            return found ? found.word : String(v)
        }
        switch (spot.editor) {
        case "flag":
            return value === true ? spot.word : ""
        case "area":
            return (value || []).map(chosen).join(", ")
        case "choice":
            return value === "" || value === null ? "" : chosen(value)
        case "choices":
        case "category":
            return (Array.isArray(value) ? value : []).map(v => typeof v === "string" ? chosen(v) : "").filter(w => w !== "").join(", ")
        case "lines":
            // A labelled line by its words (an e-mail address), never its label's.
            return (Array.isArray(value) ? value : []).map(v => card.lineWordsOf(v)).filter(w => w !== "").join(", ")
        case "address":
            return card.entryWords(spot, value)
        case "places":
            return (Array.isArray(value) ? value : []).map(e => card.entryWords(spot, e)).filter(w => w !== "").join(" · ")
        case "ids":
            // An identifier by its kind's word and its value (« SIREN 904 123 452 »).
            return (Array.isArray(value) ? value : []).filter(e => e !== null && typeof e === "object" && String(e.value || "").trim() !== "").map(e => (e.kind ? chosen(e.kind) + " " : "") + String(e.value).trim()).join(", ")
        case "day":
            // A day without its year by its day and month (« 12 mai »), until Sioul says it again.
            if (/^--\d{2}-\d{2}$/.test(String(value || "")))
                return new Date(2000, Number(String(value).slice(2, 4)) - 1, Number(String(value).slice(5, 7))).toLocaleDateString(Qt.locale(card.sioul.text("qt-locale")), "d MMMM")
            return value === null || value === undefined ? "" : String(value).trim()
        case "signature":
            // A signature kept is said by the field's name: its picture shows in its block.
            return String(value || "") !== "" ? spot.word : ""
        case "file":
            // By its name, not its whole address.
            return decodeURIComponent(String(value || "").split(/[\/\\]/).pop())
        default:
            return value === null || value === undefined ? "" : String(value).trim()
        }
    }

    // A part of a structured entry in words: a text on its lines or a street's lines, by commas.
    function partWords(entry, part) {
        const v = entry !== null && typeof entry === "object" ? entry[part] : null
        const lines = v !== null && typeof v === "object" && typeof v.length === "number" ? Array.prototype.slice.call(v) : typeof v === "string" ? v.split("\n") : v === null || v === undefined || typeof v === "boolean" ? [] : [String(v)]
        return lines.map(l => String(l).trim()).filter(l => l !== "").join(", ")
    }

    // A structured entry on one line, as Sioul says it once read again (`things::entry_words`):
    // its name, its street, « postcode city », its state, its country as typed.
    function entryWords(spot, entry) {
        const parts = spot.parts || []
        const out = []
        for (const part of parts) {
            if (part === "kind" || part === "printed" || (part === "postcode" && parts.indexOf("city") >= 0))
                continue
            const words = part === "city" ? [card.partWords(entry, "postcode"), card.partWords(entry, "city")].filter(w => w !== "").join(" ") : card.partWords(entry, part)
            if (words !== "")
                out.push(words)
        }
        return out.join(", ")
    }

    // A line's words (`things::line_words`): a line of words as it is; an entry by its value,
    // never its label; an entry with no value (a place, an address in its parts) by its parts,
    // so that it is never taken for an empty one and dropped (review 55–56 R56-6).
    function lineWordsOf(line) {
        if (typeof line === "string")
            return line.trim()
        if (line === null || typeof line !== "object")
            return ""
        if (line.value !== undefined)
            return line.value === null ? "" : String(line.value).trim()
        return card.entryWords({ parts: ["name", "lines", "postcode", "city", "state", "country"] }, line)
    }

    // Whether a structured entry says something: a part that is words (an identifier's kind, its
    // « printed » and a place's label say nothing alone).
    function entrySays(spot, entry) {
        return (spot.parts || []).some(p => p !== "kind" && p !== "printed" && card.partWords(entry, p) !== "")
    }

    // What a pill says: a value's words, a number's or a day's with its name (« Seuil 10 »);
    // nothing said, the field's name, faint.
    function pillWord(spot) {
        const words = card.lineWords(spot) || (card.there && card.thing.shown ? card.thing.shown[spot.field] || "" : "")
        if (words === "")
            return spot.word
        return ["number", "amount", "day", "line", "file"].indexOf(spot.editor) >= 0 ? spot.word + " " + words : words
    }

    // A contact's e-mails, numbers or addresses as the write sent leaves their lines (review 68
    // R68-1): each entry told its value, its place, how many lines say something and its label
    // as written (`was`, `at`, `of`, `was_label`, `contacts::card_fields`), so that a second change
    // made before the card is read again pairs with its line as the first wrote it, and a list
    // read before another device's change is refused (`contacts::with_field`). Others as sent.
    function asWritten(spot, value) {
        if (card.kind !== "contact" || ["emails", "phones", "addresses"].indexOf(spot.field) < 0 || !Array.isArray(value))
            return value
        const saying = value.filter(e => e !== null && typeof e === "object" && String(e.value === undefined || e.value === null ? "" : e.value).trim() !== "")
        return saying.map((e, at) => Object.assign({}, e, { was: String(e.value).trim(), at: at, of: saying.length, was_label: String(e.label || "") }))
    }

    // One field changed (`value` as its editor gives it): shown at once; a new thing's held
    // until it is made, a thing's written off the window's thread (`changeThing`).
    function change(spot, value, confirmed) {
        // Never from a row made again while a read held back is shown: no act of the person's.
        if (!card.there || card.showing)
            return
        // A read held back while words are typed (`parked`) that changed this field: nothing is
        // written from what the card showed before it; said, and the read shown once nothing is
        // typed (review 72 R72-1). Every write of the card goes through here.
        if (!card.making && card.changedWhileTyping(spot.field)) {
            card.sioul.status = card.sioul.text("card-changed-since")
            if (card.typing === null)
                card.showParked()
            return
        }
        // The card shows a read that does not say its own write of this field, not answered yet
        // (one made before it reached the file, `over`): nothing goes from that read, which would
        // put the write back as it was; said, until the read of that write comes (review 75 R75-2).
        if (!card.making && card.ownWrites[spot.field] !== undefined && card.ownWrites[spot.field].over === true) {
            card.sioul.status = card.sioul.text("card-changed-since")
            card.askOwnRead(spot.field)
            return
        }
        // A contact into another book: what that book would lose or change asked first, as the
        // Contacts page's chooser asked it; moved once said yes, or when there is nothing to say.
        if (card.kind === "contact" && spot.field === "book" && !card.making && confirmed !== true && value !== card.valueOf("book")) {
            card.moveAsked = { spot: spot, value: value }
            card.moveAsk.args = JSON.stringify({ key: card.thing.id, book: value })
            card.moveAsk.againSaid()
            return
        }
        let kept = value
        if (spot.editor === "flag")
            kept = value === true ? spot.on : spot.off
        else if (spot.editor === "area")
            kept = (value || []).join("+")
        const shown = Object.assign({}, card.thing.shown)
        shown[spot.field] = card.wordsOf(spot, value)
        const before = card.valueOf(spot.field)
        // The field as the card read it, sent beside the change: a list written whole by value (a
        // contact's web addresses and categories, a person's numbers, e-mail addresses and places)
        // is written only while its file still says it, else refused, said and read again
        // (`things::change`, review 72 R72-N1). After the card's own write: that write as its
        // answer says the file holds it once heard (`takeWritten`), else as sent.
        const asRead = before
        card.thing = Object.assign({}, card.thing, { record: card.withValue(card.thing.record, spot.field, card.making ? kept : card.asWritten(spot, kept)), shown: shown })
        if (card.making) {
            const held = Object.assign({}, card.held)
            held[spot.field] = value
            card.held = held
            return
        }
        // The read held back says this field as the card had it: it says it as written now, so
        // that showing it later never shows the field as it was before this change.
        if (card.parked !== null) {
            const parked = JSON.parse(card.parked)
            if (parked.record)
                card.parked = JSON.stringify(Object.assign({}, parked, { record: card.withValue(parked.record, spot.field, card.valueOf(spot.field)), shown: Object.assign({}, parked.shown, { [spot.field]: shown[spot.field] }), patched: (parked.patched || []).concat([spot.field]) }))
        }
        // Not read back yet: the field as last read (kept over several writes), as sent, the
        // writes not answered yet (`ownAnswered`).
        card.tokens += 1
        const token = "thing-" + card.tokens + "-" + Date.now()
        const was = card.ownWrites[spot.field]
        const own = Object.assign({}, card.ownWrites)
        own[spot.field] = { before: was ? was.before : before, sent: card.valueOf(spot.field), tokens: (was ? was.tokens : []).concat([token]), written: undefined, over: false }
        card.ownWrites = own
        card.sioul.changeThing(token, card.kind, card.thing.id, spot.field, JSON.stringify(value), JSON.stringify(asRead === undefined ? null : asRead))
    }

    // A thing's change written, or put back by its Undo: read again, the window's own words,
    // said even unchanged, so that the read of the card's own write always comes. The card's own
    // write (`token`) taken as written (`ownAnswered`), whatever id its answer names: a write
    // sent before an earlier one moved the card's id (a contact's book, a stretch's start) is
    // answered with the id it was sent with, and its token, the card's own, must still leave
    // `ownWrites`, or its field stays `over` for good (review 78 R78-1). A change that moved its
    // id (`now`: a stretch's key) follows it, even while the card shows that its old id could not
    // be read (a read of the old file made after the move, before its answer). A write sent with
    // the old id is written where the move put it, its answer the id as sent and `now` the card's
    // id now: the card reads that write back too (review 79 R79-1).
    function written(answer, token) {
        const read = JSON.parse(answer || "{}")
        if (card.making)
            return
        card.ownAnswered(read, token || "")
        if (read.kind !== card.kind || (read.id !== card.thingId && read.now !== card.thingId))
            return
        if ((read.now || "") !== "" && read.now !== read.id) {
            card.thingId = read.now
            if (card.there)
                card.thing = Object.assign({}, card.thing, { id: read.now })
            if (card.host.ref !== null && card.host.ref.card === "thing")
                card.host.ref = Object.assign({}, card.host.ref, { itemId: read.now })
            card.cardAsk.args = JSON.stringify({ kind: card.kind, id: read.now })
        }
        card.cardAsk.againSaid()
    }

    // ---------------------------------------------------------------- making

    // Its title given (Enter, Ctrl+Enter, or the card left with words in it): made with
    // everything held, in one order of the forms' thread (`makeThing`). Asked once. Sent:
    // what it was made from (`fill`, its tie apart) and what came from now as it opened
    // (`now`), from which the thing is made as the card showed it, then what was touched.
    // `leaving`: the card is being left; what it needs and lacks is then said, never asked.
    function makeNow(leaving) {
        const typed = card.typedTitle.trim()
        // No title, but what stands in for it chosen (a file's bookmark): made from that.
        if (!card.making || card.makingToken !== "" || (typed === "" && !card.standInHeld))
            return
        if (!card.there) {
            card.makeAsked = true
            return
        }
        const held = Object.assign({}, card.held)
        // What its line gave (a movement's amount and day), unless set by hand or given by what
        // it is made from; its title the rest, or the words whole when a field they gave was not
        // taken (its number then stays part of the title).
        const read = card.lineRead.fields || {}
        let whole = false
        for (const field in read) {
            if (card.given(field))
                whole = true
            else if (held[field] === undefined)
                held[field] = read[field]
        }
        const title = !whole && (card.lineRead.title || "").trim() !== "" ? card.lineRead.title.trim() : typed
        // Once what stands in for the asked field is held (a file's bookmark), the line's words
        // are its title (its placeholder says the file's name until one is typed), unless a
        // title was given in « + Détail » (review 90 R90-1: they went to `address`, dropped).
        const titled = card.standInHeld && held.title === undefined && card.spots.some(s => s.field === "title")
        if (title !== "")
            held[titled ? "title" : card.askedSpot.field] = title
        // A value it cannot be made without (a movement's amount): its editor opens instead.
        const needs = card.thing.sheet.needs || ""
        const said = v => v !== null && v !== undefined && v !== "" && v !== 0
        if (needs !== "" && !said(held[needs]) && !said(card.valueOf(needs))) {
            const spot = card.spots.find(s => s.field === needs)
            if (leaving === true || !spot) {
                if (spot)
                    card.said(card.sioul.textWith("thing-not-made-empty", "field", spot.word))
                return
            }
            const pill = card.pillOf(needs)
            if (pill)
                card.openEditor(spot, pill)
            return
        }
        const given = Object.assign({}, card.fill)
        delete given.tie
        const edit = { fill: given, now: card.thing.now === undefined ? null : card.thing.now, held: held }
        // Begun by what asked it (`fill.asker`: an agenda's « Nouvelle personne… »), which
        // knows the thing made by its token's start (`thingMade`).
        const asker = typeof card.fill.asker === "string" && card.fill.asker !== "" ? card.fill.asker + "-" : ""
        card.makingToken = asker + "new-" + card.kind + "-" + Date.now() + "-" + Math.floor(Math.random() * 1e9)
        card.makingOpened = card.host.opened
        card.sioul.makeThing(card.makingToken, card.kind, JSON.stringify(edit), JSON.stringify(card.heldTies.map(t => t.uri)))
    }

    // The new thing made (`thingMade`): the card goes on as its card, unless it was left
    // meanwhile; made with no card of its own (a recurring payment), the card closes; not
    // made, the status line says why and the card stays, its fields kept.
    function made(token, answer) {
        if (token === "" || token !== card.makingToken)
            return
        card.makingToken = ""
        const read = JSON.parse(answer || "{}")
        if ((read.id || "") === "") {
            const stays = card.makingOpened === card.host.opened
            if (!stays || read.made === true)
                card.making = false
            if (stays && read.made === true)
                card.host.close()
            return
        }
        const stays = card.makingOpened === card.host.opened && card.host.ref !== null && card.host.ref.card === "thing" && card.host.ref.making === true
        // A new web bookmark's page captured at once unless unticked (« La capturer maintenant »):
        // its view on the Bookmarks page, the capture bar under way.
        // A file's bookmark has no page to capture.
        const capture = card.kind === "bookmark" && !card.standInHeld && (card.held.capture !== undefined ? card.held.capture === true : card.valueOf("capture") === true)
        card.making = false
        if (stays) {
            card.host.ref = Object.assign({}, card.host.ref, { itemId: read.id, making: false, title: card.typedTitle })
            card.show(card.kind, read.id, card.allDetails)
            if (capture && typeof card.window.openBookmark === "function")
                card.window.openBookmark(read.id, true)
        }
    }

    // The card left (another card, Back, closed): a new thing with a title typed is made
    // first; a title being typed in is kept.
    function leave() {
        // Words typed in a line, a place or an identifier end first, while the card still shows
        // their thing: written, or refused and said, as « Ajouter » ends them by taking the caret
        // (review 75 R75-N2: the card shown for another thing dropped them unsaid), a field of a
        // block too (a lot's batch in a supply's).
        card.endTyping()
        if (card.typing !== null)
            card.typingEnds.away.forceActiveFocus()
        card.endTitle()
        if (card.making && (card.typedTitle.trim() !== "" || card.standInHeld))
            card.makeNow(true)
        // A contact given a number or an address and left without a name: not made, said.
        else if (card.making && card.there && card.kind === "contact" && ["phones", "emails", "addresses"].some(f => card.given(f))) {
            card.said(card.sioul.textWith("thing-not-made-empty", "field", card.askedSpot.word))
            // Said once: the next card shown leaves this one again.
            card.making = false
        }
    }

    function stepBack() {
        if (card.titleEditing && !card.making) {
            card.endTitle()
            return true
        }
        return false
    }

    // A thing chosen by « Lier à… » on a new thing: held once, tied when it is made.
    function holdTie(item) {
        if (!card.making || !item || !item.uri || card.heldTies.some(t => t.uri === item.uri))
            return
        card.heldTies = card.heldTies.concat([{ uri: item.uri, title: item.title || "", kind: item.kind || "" }])
    }

    // Delete on the links' bar: the thing taken out by the forms' thread (`removeThing`; a
    // project's tasks, notes, mail and time kept), said in the status line with « Annuler »,
    // which puts back the same thing with all it held. The card closes at once.
    // A phone's site asks first, as its menu always did: its sign-in on this device goes with
    // it once « Annuler »'s seconds are past (review 51–53 R5153-7).
    property bool onPhone: Qt.platform.os === "android"
    function remove() {
        if (!card.there || card.making)
            return
        if (card.kind === "site" && card.onPhone) {
            removeAsk.now().ask(card.thing.title || "", card.sioul.text("site-remove-ask-android"), card.sioul.text("site-remove"))
            return
        }
        card.removeNow()
    }

    function removeNow() {
        if (!card.there || card.making)
            return
        card.tokens += 1
        card.sioul.removeThing("thing-" + card.tokens + "-" + Date.now(), card.kind, card.thing.id)
        card.host.close()
    }

    // The title's field given the focus (the card may have been made hidden a moment ago).
    function titleFocus() {
        const field = card.findField(card)
        if (field)
            field.forceActiveFocus()
    }

    // An item under `item` by its objectName (a part's field of a structured entry).
    // A line, place or identifier added by « Ajouter » no longer waits: it was written.
    function lessPending(field) {
        const pending = Object.assign({}, card.pendingLines)
        pending[field] = Math.max(0, (pending[field] || 0) - 1)
        card.pendingLines = pending
    }

    // Tab in a text of several lines goes on to the next field, Shift+Tab back to the one
    // before, never typed into it (review 57 R57-1: a keyboard alone could not leave a street).
    function tabOut(item, forward, event) {
        const next = item.nextItemInFocusChain(forward)
        if (next && next !== item)
            next.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason)
        event.accepted = true
    }

    function findNamed(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (const kid of item.children || []) {
            const found = card.findNamed(kid, name)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? card.findNamed(item.contentItem, name) : null
    }

    function findField(item) {
        if (!item)
            return null
        if (item.objectName === "cardTitleField")
            return item
        for (const kid of item.children || []) {
            const found = card.findField(kid)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? card.findField(item.contentItem) : null
    }

    // « + Détail »: a line chosen shows its detail with the caret in its field; « Tous les
    // détails » shows every one.
    function addDetail(field) {
        if (field === "") {
            card.allDetails = true
            return
        }
        const added = Object.assign({}, card.added)
        added[field] = true
        card.added = added
        const spot = card.spots.find(s => s.field === field)
        if (spot && spot.place === "detail")
            Qt.callLater(() => {
                const pill = card.pillOf(field)
                if (pill)
                    card.openEditor(spot, pill)
            })
    }

    // The details « + Détail » lists: those with nothing said and not shown yet, and that change.
    // Never the field its title writes (a bookmark's title, once its address made it).
    readonly property var missing: card.spots.filter(s => (s.place === "detail" || s.place === "block") && s.field !== card.askedSpot.field && !card.hasValue(s) && card.added[s.field] !== true && card.fixed.indexOf(s.field) < 0)
    // The pills shown: those always there, then the details that say something or were asked.
    // A field the thing keeps as it is and that says nothing (your own card's relation) is no pill.
    // A contact's book shows when there are several to choose from, as the Contacts page always did.
    readonly property var pillSpots: card.spots.filter(s => s.field !== card.askedSpot.field && !(card.fixed.indexOf(s.field) >= 0 && !card.hasValue(s)) && !(card.kind === "contact" && s.field === "book" && card.optionsOf(s).length <= 1) && (s.place === "pill" || (s.place === "detail" && s.editor !== "own" && (card.hasValue(s) || card.added[s.field] === true))))
    // The blocks shown: those that say something or were asked, every one with « Tous les détails ».
    // A supply's own fields asked by « + Détail » show as a block too (their pill would say nothing).
    readonly property var blockSpots: card.spots.filter(s => (s.place === "block" && (card.hasValue(s) || card.added[s.field] === true || card.allDetails)) || (s.editor === "own" && card.added[s.field] === true && !card.allDetails))
    // « Tous les détails »: every detail with nothing said yet, as a field under its name.
    // A supply's own fields among them (`own`): every field ready, the inventory's precision.
    readonly property var allSpots: card.allDetails ? card.spots.filter(s => s.place === "detail" && s.field !== card.askedSpot.field && card.fixed.indexOf(s.field) < 0 && (s.editor === "own" || (!card.hasValue(s) && card.added[s.field] !== true))) : []

    function pillOf(field) {
        for (let i = 0; i < pillRepeater.count; i++) {
            const item = pillRepeater.itemAt(i)
            if (item && item.spot && item.spot.field === field)
                return item
        }
        return null
    }

    // Why the thing keeps `field` as it is: its own words when the record gives some (what was
    // paid in another currency, review 55–56 R56-1), else the thing's (a bank's line).
    function whyKept(field) {
        const record = card.there && card.thing.record ? card.thing.record : {}
        const own = record.says_of && typeof record.says_of[field] === "string" ? record.says_of[field] : ""
        return own !== "" ? own : (record.says || "")
    }

    // A pill's editor under it (a sheet on a phone); a field the thing keeps as it is opens
    // none: the status line says why.
    function openEditor(spot, pill) {
        if (card.fixed.indexOf(spot.field) >= 0) {
            card.said(card.whyKept(spot.field))
            return
        }
        card.editAnchor = pill
        card.editing = spot
        editorPopup.now().open()
    }

    // Ctrl+Enter on a new card: made, the focus staying where it is.
    Keys.onPressed: event => {
        if (card.making && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && (event.modifiers & Qt.ControlModifier)) {
            card.endTitle()
            card.makeNow(false)
            event.accepted = true
        }
    }

    Connections {
        target: card.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            card.written(answer, token)
        }
        function onThingMade(token, answer) {
            card.made(token, answer)
        }
        // A contact written by another program meanwhile (a sync bringing a phone's change, an
        // agent; `items_changed`, `[]` for every item): its card read again by its file or its
        // UID, wherever it is open (the window's card host, the Contacts page), so that a list
        // changed here is never sent as read before that change (review 68 R68-1). While words
        // are typed, the read waits for them (`typedEnds`).
        function onItemsChanged(kind, keys) {
            if (kind !== "contacts" || card.kind !== "contact" || !card.there || card.making)
                return
            const named = JSON.parse(keys || "[]")
            const uid = card.thing.record && card.thing.record.uid ? String(card.thing.record.uid) : ""
            if (named.length > 0 && named.indexOf(card.thingId) < 0 && (uid === "" || named.indexOf(uid) < 0))
                return
            card.cardAsk.againSaid()
        }
    }

    // ---------------------------------------------------------------- the card

    // The pills, in the table's order, « + Détail » last: the cards' one part for pills
    // (CardPills.qml, its first row; a side card has no time's row of its own).
    CardPills {
        theme: card.theme
        kind: "thing"
        visible: card.there

        Repeater {
            id: pillRepeater

            model: card.pillSpots

            delegate: Pill {
                id: pill

                required property var modelData
                readonly property var spot: pill.modelData

                objectName: "thingPill-" + pill.spot.field
                theme: card.theme
                // Reached by Tab (the side cards' keys, §2.7); a click leaves the caret where it is.
                focusPolicy: Qt.TabFocus
                wordsWidth: card.width - 3 * card.pad - 40
                word: card.pillWord(pill.spot)
                faint: !card.hasValue(pill.spot)
                chosen: card.editing !== null && card.editing.field === pill.spot.field && editorPopup.item !== null && editorPopup.item.visible
                Accessible.name: pill.spot.word + (card.hasValue(pill.spot) ? ": " + card.thing.shown[pill.spot.field] : "")
                onClicked: card.openEditor(pill.spot, pill)
                Keys.onReturnPressed: card.openEditor(pill.spot, pill)
                Keys.onEnterPressed: card.openEditor(pill.spot, pill)
                Keys.onDownPressed: card.openEditor(pill.spot, pill)
                Keys.onLeftPressed: pill.nextItemInFocusChain(false).forceActiveFocus()
                Keys.onRightPressed: pill.nextItemInFocusChain(true).forceActiveFocus()
            }
        }
        // « + Détail »: what the thing does not have yet, « Tous les détails » first.
        Pill {
            id: addPill

            objectName: "thingAddDetail"
            visible: card.missing.length > 0 && !card.allDetails
            theme: card.theme
            focusPolicy: Qt.TabFocus
            plain: true
            word: card.sioul.text("thing-add-detail")
            chosen: detailMenu.item !== null && detailMenu.item.visible
            onClicked: detailMenu.now().open()
            Keys.onReturnPressed: detailMenu.now().open()
            Keys.onEnterPressed: detailMenu.now().open()
        }
    }

    // « Tous les détails »: each detail with nothing said, as a field under its name; Tab goes
    // through them. A field filled is a pill from then on; one left empty goes with the card.
    KeptRows {
        id: allRows

        list: card.allSpots
        keyOf: spot => spot.field

        delegate: ColumnLayout {
            id: allRow

            required property int rowKey
            readonly property var modelData: allRows.entry(allRow.rowKey)

            objectName: "thingAll-" + allRow.modelData.field
            Layout.fillWidth: true
            spacing: 2

            Label {
                Layout.fillWidth: true
                text: allRow.modelData.word
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.muted
            }
            FieldEditor {
                Layout.fillWidth: true
                spot: allRow.modelData
                value: card.editorValue(allRow.modelData)
                options: card.optionsOf(allRow.modelData)
                onWritten: value => card.change(allRow.modelData, value)
            }
        }
    }

    // The blocks of its body: a text, lines, each under its heading, written in place.
    KeptRows {
        id: blockRows

        list: card.blockSpots
        keyOf: spot => spot.field

        delegate: ColumnLayout {
            id: blockRow

            required property int rowKey
            readonly property var modelData: blockRows.entry(blockRow.rowKey)

            objectName: "thingBlock-" + blockRow.modelData.field
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 4

            // Its heading; beside a contact's postal addresses, their way there and their copies
            // (ContactBlock's `addressActs`: what AddressLine.qml gave the pane, the owner's word
            // of 6 November 2026), in reach on a card of a book you only read too.
            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: blockRow.modelData.word
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.weight: Font.DemiBold
                    color: card.theme.text
                }
                Loader {
                    active: card.kind === "contact" && blockRow.modelData.field === "addresses" && card.contactPart !== null && card.contactPart.addressValues.length > 0
                    visible: active
                    sourceComponent: Component {
                        Button {
                            id: ways

                            objectName: "thingAddressActs"
                            flat: true
                            icon.name: "mark-location"
                            icon.color: card.theme.text
                            display: AbstractButton.IconOnly
                            text: card.sioul.text("map-directions")
                            Accessible.name: ways.text
                            ToolTip.visible: ways.hovered
                            ToolTip.text: card.sioul.text("map-directions")
                            ToolTip.delay: 400
                            onClicked: card.contactPart.addressActs(ways)
                        }
                    }
                }
            }
            FieldEditor {
                Layout.fillWidth: true
                // Kept as it is (a contact of a book you only read): shown, never changed here.
                enabled: card.fixed.indexOf(blockRow.modelData.field) < 0
                spot: blockRow.modelData
                value: card.editorValue(blockRow.modelData)
                options: card.optionsOf(blockRow.modelData)
                onWritten: value => card.change(blockRow.modelData, value)
            }
        }
    }

    // A bookmark's own block: its page or its file, and its captures (BookmarkBlock.qml), made
    // for a bookmark's card only.
    Loader {
        objectName: "thingBookmarkBlock"
        active: card.there && !card.making && card.kind === "bookmark"
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            BookmarkBlock {
                sioul: card.sioul
                theme: card.theme
                bookmarkId: card.there ? card.thing.id : ""
                record: card.there && card.thing.record ? card.thing.record : ({})
                // A capture asked to be read as the card opens (the capture bar's « Lire »).
                asked: card.readAsked
                onChanged: card.cardAsk.again()
                onFileOpened: url => card.window.openOutside(url)
            }
        }
    }

    // A supply's own block: what a code read says, its stock, its lots, its planned tasks, its
    // history, « Chercher », « Comparer », « Archiver » (SupplyBlock.qml), made for a supply's card
    // only (card-unity step 14). A code's link or note kept is a field of the card, written here
    // with « Annuler »; a field for every supply added has the card read again.
    Loader {
        objectName: "thingSupplyBlock"
        active: card.there && !card.making && card.kind === "supply"
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            SupplyBlock {
                sioul: card.sioul
                theme: card.theme
                window: card.window
                supplyId: card.there ? card.thing.id : ""
                asked: card.codeAsked
                onFieldAsked: (field, value) => {
                    const spot = card.spots.find(s => s.field === field)
                    if (spot)
                        card.change(spot, value)
                }
                onNameWanted: card.writeTitle()
                onChanged: card.cardAsk.again()
            }
        }
    }

    // A contact's book changed: asked first (`ask("contact-move")`, `contactcard::move_check`).
    property var moveAsked: null
    readonly property Asked moveAsk: Asked {
        sioul: card.sioul
        kind: "contact-move"
        onArrived: text => card.moveAnswered(text)
    }
    function moveAnswered(text) {
        const read = JSON.parse(text || "{}")
        const asked = card.moveAsked
        if (!asked || !card.there || read.key !== card.thing.id || read.book !== asked.value)
            return
        const losses = read.losses || []
        const said = (read.reach || []).concat(losses.length > 0 ? [card.sioul.textArgs("contact-book-move-ask", JSON.stringify({ place: read.name || "", list: losses.join(", ") }))] : [])
        if (said.length === 0) {
            card.moveAsked = null
            card.change(asked.spot, asked.value, true)
            return
        }
        moveConfirm.now().ask(read.name || "", said.join(" "), card.sioul.text("move-anyway"))
    }
    Later {
        id: moveConfirm

        objectName: "thingMoveAsk"
        sourceComponent: Component {
            ConfirmDialog {
                sioul: card.sioul
                theme: card.theme
                onConfirmed: {
                    const asked = card.moveAsked
                    card.moveAsked = null
                    if (asked)
                        card.change(asked.spot, asked.value, true)
                }
            }
        }
    }

    // A contact's own block (ContactBlock.qml), on its page and wherever its card opens: its
    // picture, « Écrire » and « Appeler » by each address and number, an office's hours, its
    // agendas, the person of your household it is, how they reach you, its client, its place.
    Loader {
        id: contactBlock

        objectName: "thingContactBlock"
        active: card.there && !card.making && card.kind === "contact"
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            ContactBlock {
                sioul: card.sioul
                theme: card.theme
                window: card.window
                contactKey: card.there ? card.thing.id : ""
                record: card.there && card.thing.record ? card.thing.record : ({})
                onOpenPerson: id => card.window.openPerson(id)
                onChanged: card.cardAsk.again()
            }
        }
    }
    readonly property var contactPart: contactBlock.item

    // A person's own block on their page (PersonBlock.qml): their papers, agendas, letters,
    // budgets, sites and cards, what reaches you from them, the foot's quiet buttons; made for a
    // person's card in a page's place only (card-unity step 13d). What it asks of the page
    // (what Sioul keeps, the relation's end, a card opened) goes to the host's `personAsked`.
    Loader {
        id: personBlock

        objectName: "thingPersonBlock"
        active: card.there && !card.making && card.kind === "person" && card.inPage
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            PersonBlock {
                sioul: card.sioul
                theme: card.theme
                window: card.window
                personId: card.there ? card.thing.id : ""
                onKeepsAsked: person => card.host.personAsked("keeps", person)
                onEndAsked: person => card.host.personAsked("ends", person)
                onOpenContact: key => card.host.personAsked("contact", key)
                onChanged: card.host.personAsked("changed", null)
            }
        }
    }

    // The type's own block read again with the card (a person's page opened again).
    function ownReload() {
        if (personBlock.item)
            personBlock.item.reload(false)
    }

    Later {
        id: removeAsk

        objectName: "thingRemoveAsk"
        sourceComponent: Component {
            ConfirmDialog {
                sioul: card.sioul
                theme: card.theme
                onConfirmed: card.removeNow()
            }
        }
    }

    function optionsOf(spot) {
        if (!card.there || !card.thing.options)
            return []
        return card.thing.options[spot.editor === "area" ? "areas" : spot.editor === "own" ? "own" : spot.from] || []
    }

    // The editor of a pill, under it; a sheet on a phone (LinePopup.qml).
    Later {
        id: editorPopup

        sourceComponent: Component {
            LinePopup {
                objectName: "thingEditor"
                theme: card.theme
                anchor: card.editAnchor
                below: true
                wanted: 340
                onClosed: card.editing = null

                Label {
                    Layout.fillWidth: true
                    text: card.editing ? card.editing.word : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                FieldEditor {
                    Layout.fillWidth: true
                    spot: card.editing
                    value: card.editing ? card.editorValue(card.editing) : null
                    options: card.editing ? card.optionsOf(card.editing) : []
                    // A line kept by Enter closes its editor; a choice closes it as it is made.
                    onWritten: value => card.change(card.editing, value)
                    onDone: editorPopup.close()
                }
            }
        }
    }

    // « + Détail »'s list: « Tous les détails » first, then each detail the thing does not have.
    Later {
        id: detailMenu

        sourceComponent: Component {
            LinePopup {
                id: details

                objectName: "thingDetails"
                theme: card.theme
                anchor: addPill
                below: true
                wanted: 300
                gap: 0

                ItemDelegate {
                    objectName: "thingAllDetails"
                    Layout.fillWidth: true
                    text: card.sioul.text("thing-all-details")
                    onClicked: {
                        details.close()
                        card.addDetail("")
                    }
                }
                Repeater {
                    model: card.missing

                    delegate: ItemDelegate {
                        id: line

                        required property var modelData

                        objectName: "thingDetail-" + line.modelData.field
                        Layout.fillWidth: true
                        text: card.theme.plain(line.modelData.word)
                        onClicked: {
                            details.close()
                            card.addDetail(line.modelData.field)
                        }
                    }
                }
            }
        }
    }

    // A file chosen with the system's own chooser (a paper's): made at its first press; its
    // address sent as the value (a phone's document as its provider names it, `chosen::take`).
    property var filePickerMade: null
    property var fileSpot: null
    function chooseFile(spot) {
        card.fileSpot = spot
        if (card.filePickerMade === null)
            card.filePickerMade = filePickerForm.createObject(card)
        card.filePickerMade.open()
    }

    Component {
        id: filePickerForm

        FileDialog {
            fileMode: FileDialog.OpenFile
            onAccepted: {
                if (card.fileSpot)
                    card.change(card.fileSpot, selectedFile.toString())
            }
        }
    }

    // A signature drawn on the screen or taken from a scan (a person's, `signature` editor): made
    // a picture by the window's PDF forms (main.qml's PdfForms: its ink kept, its paper made
    // transparent), then written as any field (`change`). What went wrong said in the status line.
    readonly property var forms: card.window && card.window.pdfForms ? card.window.pdfForms : null
    property var signatureSpot: null
    // A scan made a signature off the window's thread (pdfforms.rs): its ticket until it answers (0: none).
    property int scanTicket: 0
    property var signaturePadMade: null
    property var scanPickerMade: null

    // The card goes to another thing (`show`, `startNew`): a signature asked for the one it
    // showed (a scan still read off the window's thread, a drawing being made) is no longer
    // taken: its answer would land on whatever the card shows now (review 62 R62-5).
    function signatureLeft() {
        card.scanTicket = 0
        card.signatureSpot = null
        // A file being chosen for the earlier thing too.
        card.fileSpot = null
    }

    function signatureMade(answer) {
        const got = JSON.parse(answer || "{}")
        if (got.error) {
            card.said(got.error)
            return
        }
        if (card.signatureSpot && (got.signature || "") !== "")
            card.change(card.signatureSpot, got.signature)
    }

    function drawSignature(spot) {
        card.signatureSpot = spot
        if (card.signaturePadMade === null)
            card.data.push(card.signaturePadMade = signaturePadForm.createObject(card))
        card.signaturePadMade.begin()
    }

    function scanSignature(spot) {
        card.signatureSpot = spot
        if (card.scanPickerMade === null)
            card.scanPickerMade = scanPickerForm.createObject(card)
        card.scanPickerMade.open()
    }

    Connections {
        target: card.forms
        ignoreUnknownSignals: true

        function onAnswered(ticket, answer) {
            if (ticket !== card.scanTicket)
                return
            card.scanTicket = 0
            card.signatureMade(answer)
        }
    }

    Component {
        id: signaturePadForm

        SignaturePad {
            sioul: card.sioul
            theme: card.theme
            onUsed: picture => card.signatureMade(card.forms.signatureFromDrawing(picture))
        }
    }

    Component {
        id: scanPickerForm

        FileDialog {
            fileMode: FileDialog.OpenFile
            nameFilters: [card.sioul.text("signature-pictures") + " (*.png *.jpg *.jpeg *.webp *.bmp *.tif *.tiff *.gif)"]
            onAccepted: card.scanTicket = card.forms.signatureFromFile(selectedFile.toString())
        }
    }

    // « Lier à… » on a new thing: the thing chosen is held (`heldTies`). Made at its first press.
    property var tiePickerMade: null
    function tiePicker() {
        if (card.tiePickerMade === null)
            card.data.push(card.tiePickerMade = tiePickerForm.createObject(card))
        return card.tiePickerMade
    }

    Component {
        id: tiePickerForm

        LinkPicker {
            objectName: "thingTiePicker"
            sioul: card.sioul
            theme: card.theme
            chooseOnly: true
            onChosen: item => card.holdTie(item)
        }
    }

    // A project's page, for what it gathers (its tasks, its time, its mail); a budget's, for its
    // movements: « Sa page ». A supply's stock, lots and history are its own block, here.
    actions: [
        Button {
            objectName: "thingPage"
            visible: card.there && !card.making && (["project", "budget"].indexOf(card.kind) >= 0 || ((card.kind === "person" || card.kind === "contact") && !card.inPage))
            text: card.sioul.text("thing-own-page")
            onClicked: {
                // A person's page, in Contacts: their papers, agendas, cards and the rest.
                if (card.kind === "person")
                    card.window.openPerson(card.thing.id)
                // A contact's, in Contacts: the same card in the page's place, beside the list.
                else if (card.kind === "contact")
                    card.window.openContact(card.thing.id)
                else if (card.kind === "budget")
                    card.window.openPage("budget", card.thing.id)
                else
                    card.window.openProject(card.thing.id)
            }
        },
        // A paper's file: « Ouvrir », with the desktop's own application (a program never, its folder instead).
        Button {
            objectName: "thingOpenFile"
            readonly property string file: card.there && card.kind === "paper" ? String(card.valueOf("file") || "") : ""
            visible: !card.making && file !== "" && !file.startsWith("content:")
            text: card.sioul.text("ui-open")
            onClicked: card.window.openFile(file.startsWith("file:") ? file : card.theme.fileUrl(file))
        },
        // A web bookmark: « Ouvrir », its page in Sioul's view (card-unity step 12).
        Button {
            objectName: "thingOpenBookmark"
            visible: card.there && !card.making && card.kind === "bookmark" && String(card.valueOf("address") || "") !== ""
            text: card.sioul.text("bookmarks-open")
            onClicked: card.window.openBookmark(card.thing.id, false)
        },
        // A site: « Ouvrir », on the Sites page (card-unity step 12).
        Button {
            objectName: "thingOpenSite"
            visible: card.there && !card.making && card.kind === "site"
            text: card.sioul.text("ui-open")
            onClicked: card.window.openSite(card.thing.id)
        },
        // A contact: « Écrire » and « Appeler », at once with one address or number, else a list
        // of them (its block's, ContactBlock.qml; card-unity step 13e).
        Button {
            id: writeButton

            objectName: "thingContactWrite"
            visible: card.there && !card.making && card.kind === "contact" && card.contactPart !== null && card.contactPart.emails.length > 0
            text: card.sioul.text("ui-write")
            onClicked: card.contactPart.write(writeButton)
        },
        Button {
            id: callButton

            objectName: "thingContactCall"
            visible: card.there && !card.making && card.kind === "contact" && card.contactPart !== null && card.contactPart.phones.length > 0
            text: card.sioul.text("ui-call")
            onClicked: card.contactPart.call(callButton)
        }
    ]

    // What a line or a place is for: its label chosen from the list its table names (`offered`,
    // [{value, word}]), or words typed (the owner's decision of 25 December 2026: a person's own
    // words are first-class); a typed word that is one of the list's (case aside) is that label.
    // The label held shows by its first word (« work,pref »), as itself when the list lacks it,
    // and stays whole until another is chosen or typed. `chosen` says a label other than the one held.
    // A label typed is words typed in its line (`field`, `index`, part « label »): the card's reads
    // wait for it, and its write is refused when the line's field changed meanwhile, the label then
    // shown as read (review 72 R72-S1). A label chosen from the list goes to the line the list was
    // opened on: nothing typed, a read is shown at once under the open list, and may put another
    // line in this row (another device moved them, the count kept); the choice then writes
    // nothing, said, never onto that other line (review 75 R75-1).
    component LabelBox: PlainComboBox {
        id: labelBox

        property var offered: []
        property string label: ""
        property string field: ""
        property int index: -1
        // The line this box labels, as the card shows it (a line's, a place's).
        property var line: null
        // What that line said when the list was opened: "" while the list is closed.
        property string openedOn: ""
        readonly property string labelWord: labelBox.label.split(",")[0].trim()
        readonly property var labels: {
            const out = (labelBox.offered || []).slice()
            if (labelBox.labelWord !== "" && !out.some(o => o.value === labelBox.labelWord))
                out.push({ value: labelBox.labelWord, word: labelBox.labelWord })
            return out
        }

        signal chosen(string value)

        // Words typed as a label: one of the list's by its word or its value, case aside; else
        // the words as typed.
        function labelOf(typed) {
            const words = String(typed || "").trim()
            const found = labelBox.labels.find(o => String(o.word).toLowerCase() === words.toLowerCase() || String(o.value).toLowerCase() === words.toLowerCase())
            return found ? found.value : words
        }
        function take(value) {
            const changed = value !== labelBox.labelWord
            // A box made again by a read being shown says nothing as it goes (review 73 R73-1).
            if (card.showing || (labelBox.field !== "" && card.typedEnds(labelBox.field, labelBox.index, "label", labelBox.editText, changed, false))) {
                labelBox.editText = labelBox.currentText
                return
            }
            // The line moved under the open list: refused whatever was chosen, even the label the
            // line now in this row already has (review 76 R76-1). One opening, one choice.
            // The card's own write of that line come back as the file holds it is no move (review
            // 76 R76-5).
            const moved = labelBox.openedOn !== "" && labelBox.openedOn !== card.canonical(labelBox.line) && !card.ownLayout(labelBox.field, labelBox.index, labelBox.openedOn, labelBox.line)
            labelBox.openedOn = ""
            if (moved) {
                card.sioul.status = card.sioul.text("card-changed-since")
                labelBox.currentIndex = Qt.binding(() => Math.max(0, labelBox.labels.findIndex(o => o.value === labelBox.labelWord)))
                labelBox.editText = labelBox.currentText
                return
            }
            if (changed)
                labelBox.chosen(value)
        }

        editable: true
        model: labelBox.labels.map(o => card.theme.plain(o.word))
        currentIndex: Math.max(0, labelBox.labels.findIndex(o => o.value === labelBox.labelWord))
        Accessible.name: card.sioul.text("person-label")
        onActivated: index => labelBox.take(labelBox.labels[index].value)
        onAccepted: labelBox.take(labelBox.labelOf(labelBox.editText))
        onEditTextChanged: {
            if (labelBox.activeFocus && labelBox.field !== "" && labelBox.editText !== labelBox.currentText)
                card.typingBegins(labelBox.field, labelBox.index, "label")
        }
        // Typed, then left without Enter: kept as well; typed back as it was, nothing waits.
        onActiveFocusChanged: {
            if (labelBox.activeFocus)
                return
            if (labelBox.editText !== labelBox.currentText)
                labelBox.take(labelBox.labelOf(labelBox.editText))
            else if (labelBox.field !== "")
                card.typedEnds(labelBox.field, labelBox.index, "label", labelBox.editText, false, false)
        }

        Connections {
            target: labelBox.popup
            function onAboutToShow() {
                labelBox.openedOn = card.canonical(labelBox.line)
            }
            function onClosed() {
                labelBox.openedOn = ""
            }
        }
    }

    // One field's editor, by what its table says (sheets.rs, `Editor`): one field, a day, a
    // list, boxes to tick, the domain, categories, a file, a text, lines. `written` says its
    // new value; `done` that its pop-up may close.
    component FieldEditor: ColumnLayout {
        id: editor

        property var spot: null
        property var value: null
        property var options: []
        readonly property string kind: editor.spot ? editor.spot.editor : ""
        // A day whose year may be left out (a contact's birthday, card-unity step 13b): its tick
        // « Sans l’année » as the person set it, else as the day held says it (« --05-12 »).
        readonly property bool yearOptional: editor.kind === "day" && editor.spot !== null && editor.spot.from === "year-optional"
        property var yearAsked: null
        readonly property bool noYear: editor.yearOptional && (editor.yearAsked !== null ? editor.yearAsked === true : /^--/.test(String(editor.value || "")))
        // The day shown: the one held, a day without its year only while the year is left out.
        readonly property string dayHeld: editor.kind === "day" && editor.value && (editor.noYear || !/^--/.test(String(editor.value))) ? String(editor.value) : ""

        // The day's editor follows the day held each time it opens and each time it changes (an
        // Undo): the tick as the day says it, the field bound to it again, since the field sets
        // its own date as it is typed or picked (review 57 R57-2).
        function followDay() {
            editor.yearAsked = null
            if (editor.kind === "day")
                editor.showDay()
        }
        function showDay() {
            dayField.date = Qt.binding(() => editor.dayHeld)
            noYearTick.checked = Qt.binding(() => editor.noYear)
        }
        onSpotChanged: editor.followDay()
        onValueChanged: editor.followDay()

        signal written(var value)
        signal done

        spacing: 4

        // One line, a number, an amount: Enter or leaving it keeps it.
        FormField {
            id: lineField

            objectName: "thingField"
            visible: ["line", "number", "amount", "file"].indexOf(editor.kind) >= 0
            Layout.fillWidth: true
            given: [editor.value]
            inputMethodHints: editor.kind === "number" || editor.kind === "amount" ? Qt.ImhFormattedNumbersOnly : Qt.ImhNone
            Accessible.name: editor.spot ? editor.spot.word : ""
            onAccepted: {
                editor.keep()
                editor.done()
            }
            onEditingFinished: editor.keep()
        }
        // A file: the system's chooser (`chooseFile`).
        Button {
            objectName: "thingChooseFile"
            visible: editor.kind === "file"
            text: card.sioul.text("thing-file-choose")
            onClicked: {
                editor.done()
                card.chooseFile(editor.spot)
            }
        }
        // A signature (a person's): its picture, drawn again or taken from a scan, or taken out;
        // made for that editor alone. A picture for forms and letters, never a legal signature.
        Loader {
            objectName: "thingSignature"
            active: editor.kind === "signature"
            visible: active
            Layout.fillWidth: true
            sourceComponent: Component {
                ColumnLayout {
                    spacing: 4

                    Image {
                        objectName: "thingSignaturePicture"
                        visible: String(editor.value || "") !== ""
                        Layout.preferredWidth: Math.min(280, editor.width)
                        Layout.preferredHeight: 56
                        source: String(editor.value || "")
                        fillMode: Image.PreserveAspectFit
                        horizontalAlignment: Image.AlignLeft
                        Accessible.name: editor.spot ? editor.spot.word : ""
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: card.theme.pillGap

                        Button {
                            objectName: "thingSignatureDraw"
                            enabled: card.forms !== null
                            flat: true
                            icon.name: "document-sign"
                            icon.color: card.theme.text
                            text: card.sioul.text("signature-draw")
                            ToolTip.visible: hovered
                            ToolTip.text: card.sioul.text("signature-not-legal")
                            ToolTip.delay: 600
                            onClicked: card.drawSignature(editor.spot)
                        }
                        Button {
                            objectName: "thingSignatureScan"
                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                            enabled: card.forms !== null
                            flat: true
                            icon.name: "document-open"
                            icon.color: card.theme.text
                            text: card.sioul.text("signature-from-scan")
                            onClicked: card.scanSignature(editor.spot)
                        }
                        Button {
                            objectName: "thingSignatureTakeOut"
                            visible: String(editor.value || "") !== ""
                            flat: true
                            icon.name: "edit-delete"
                            icon.color: card.theme.text
                            text: card.sioul.text("signature-take-out")
                            onClicked: editor.written("")
                        }
                    }
                    // What it is, said where nothing hovers (a phone): never a legal signature
                    // (review 62 R62-14). A computer says it as Draw…'s tooltip; the pad says it too.
                    Label {
                        objectName: "thingSignatureNotLegal"
                        visible: card.onPhone
                        Layout.fillWidth: true
                        text: card.sioul.text("signature-not-legal")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.theme.muted
                    }
                }
            }
        }
        DateField {
            id: dayField

            objectName: "thingDay"
            visible: editor.kind === "day"
            Layout.fillWidth: true
            theme: card.theme
            sioul: card.sioul
            locale: Qt.locale(card.sioul.text("qt-locale"))
            pickLabel: editor.spot ? editor.spot.word : ""
            yearless: editor.noYear
            // A day without its year shown only while the year is left out.
            // A day bound again: `showDay`, each time the editor opens and the day held changes.
            date: editor.dayHeld
            onEdited: {
                if (dayField.date === "" || /^\d{4}-\d{2}-\d{2}$/.test(dayField.date) || (dayField.yearless && /^--\d{2}-\d{2}$/.test(dayField.date)))
                    editor.written(dayField.date)
            }
        }
        // « Sans l’année »: the day and the month alone (the owner's decision of 25 December 2026);
        // ticked on a whole day, its year goes; unticked, the year is typed or picked again.
        WrapCheckBox {
            id: noYearTick

            objectName: "thingNoYear"
            visible: editor.yearOptional
            Layout.fillWidth: true
            text: card.sioul.text("date-no-year")
            checked: editor.noYear
            onClicked: {
                const held = String(editor.value || "")
                const asked = checked
                if (asked && /^\d{4}-\d{2}-\d{2}$/.test(held)) {
                    editor.written("--" + held.slice(5))
                    return
                }
                // Nothing written: the field shows what the tick now says, bound to it again.
                editor.yearAsked = asked
                editor.showDay()
            }
        }
        // One choice: the chosen one marked; a press keeps it and closes.
        Repeater {
            model: editor.kind === "choice" ? editor.options : []

            delegate: RadioButton {
                id: one

                required property var modelData

                Layout.fillWidth: true
                text: card.theme.plain(one.modelData.word)
                checked: editor.value === one.modelData.value
                onClicked: {
                    editor.written(one.modelData.value)
                    editor.done()
                }
            }
        }
        // Several choices, the domain, categories: boxes to tick.
        Repeater {
            model: ["choices", "area", "category"].indexOf(editor.kind) >= 0 ? editor.optionsWithValues() : []

            delegate: WrapCheckBox {
                id: tick

                required property var modelData

                Layout.fillWidth: true
                text: tick.modelData.word
                checked: (editor.value || []).indexOf(tick.modelData.value) >= 0
                onClicked: {
                    const now = (editor.value || []).filter(v => v !== tick.modelData.value)
                    editor.written(tick.checked ? now.concat([tick.modelData.value]) : now)
                }
            }
        }
        // A category of your own, typed: added to those ticked.
        TextField {
            objectName: "thingNewCategory"
            visible: editor.kind === "category"
            Layout.fillWidth: true
            placeholderText: card.theme.plain(editor.spot ? editor.spot.word : "")
            onAccepted: {
                const word = text.trim()
                if (word !== "" && (editor.value || []).indexOf(word) < 0)
                    editor.written((editor.value || []).concat([word]))
                text = ""
            }
        }
        // Yes or no.
        WrapCheckBox {
            objectName: "thingFlag"
            visible: editor.kind === "flag"
            Layout.fillWidth: true
            text: editor.spot ? editor.spot.word : ""
            checked: editor.value === true
            onClicked: editor.written(checked)
        }
        // A text, written in place.
        TextArea {
            id: textArea

            // The text held, and as the area first showed it (its own reading of it: a no-break
            // space read as a space): written only once the person changed it, so that a text
            // nobody touched keeps every character it holds (review 57 R57-1).
            readonly property string held: editor.kind === "text" && editor.value ? String(editor.value) : ""
            property string loaded: ""

            function load() {
                textArea.text = textArea.held
                textArea.loaded = textArea.text
            }

            // What is typed, its no-break spaces kept.
            TextSpacing {
                id: areaText
            }

            objectName: "thingText"
            visible: editor.kind === "text"
            Layout.fillWidth: true
            wrapMode: TextEdit.Wrap
            Accessible.name: editor.spot ? editor.spot.word : ""
            Component.onCompleted: textArea.load()
            // Read again: shown, unless words typed here wait to be written.
            onHeldChanged: {
                if (!textArea.activeFocus || textArea.text === textArea.loaded)
                    textArea.load()
            }
            Keys.onTabPressed: event => card.tabOut(textArea, true, event)
            Keys.onBacktabPressed: event => card.tabOut(textArea, false, event)
            // Only the text's own area writes: the hidden ones of the other editors never do (review 59 R59-7).
            onEditingFinished: {
                if (editor.kind === "text" && textArea.text !== textArea.loaded)
                    editor.written(areaText.written(textArea, textArea.held))
            }
        }
        // The fields a person made for every thing of the type (a supply's own): one line each,
        // under its name; the value an object of them by id.
        KeptRows {
            id: ownRows

            list: editor.kind === "own" ? editor.options : []
            keyOf: option => option.id

            delegate: ColumnLayout {
                id: own

                required property int rowKey
                readonly property var modelData: ownRows.entry(own.rowKey)

                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: own.modelData.name
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                FormField {
                    id: ownField

                    objectName: "thingOwn-" + own.modelData.id
                    Layout.fillWidth: true
                    given: [editor.value ? editor.value[own.modelData.id] : null]
                    Accessible.name: own.modelData.name
                    onEditingFinished: {
                        const was = editor.value && editor.value[own.modelData.id] !== undefined && editor.value[own.modelData.id] !== null ? String(editor.value[own.modelData.id]) : ""
                        if (ownField.text !== was) {
                            const all = Object.assign({}, editor.value || {})
                            all[own.modelData.id] = ownField.text
                            editor.written(all)
                        }
                    }
                }
            }
        }
        // Lines, « Ajouter » at the end: a line added stays on the card, empty, the caret in it,
        // and is written once it holds words (review 31 R31-4). Labelled lines (a spot whose
        // table names a list of labels, `Spot::from`: a contact's e-mails, « Travail »,
        // « Domicile »…, card-unity step 13a) are entries {label, value, …}: what each is for
        // chosen before it; its value typed; every other key of the entry, and its label until
        // another is chosen, kept as the entry holds them (« work,pref » stays whole).
        Repeater {
            id: lines

            readonly property var kept: editor.kind === "lines" && Array.isArray(editor.value) ? editor.value : []
            readonly property int waiting: editor.kind === "lines" && editor.spot ? card.pendingLines[editor.spot.field] || 0 : 0
            readonly property bool labelled: editor.kind === "lines" && (editor.options || []).length > 0

            // By count, each row reading its line from `kept`: a write that keeps the count makes
            // no row again, so the focus stays where Tab put it (review 57 R57-3).
            model: lines.kept.length + lines.waiting

            delegate: RowLayout {
                id: row

                required property int index
                readonly property bool fresh: row.index >= lines.kept.length
                readonly property var held: row.fresh ? "" : lines.kept[row.index]
                readonly property bool entry: row.held !== null && typeof row.held === "object"
                // Its label as the entry holds it; a new line's as chosen before its words.
                property string chosen: ""
                readonly property string label: row.entry ? String(row.held.label || "") : row.chosen
                // Written once: the line made again by the write loses the caret, and
                // that loss finishes its editing a second time.
                property bool sent: false
                // Made again (its card read again with another count of lines) or gone: the end of
                // its editing says nothing.
                property bool alive: true

                Component.onDestruction: row.alive = false

                function focusLine() {
                    line.forceActiveFocus()
                }

                // The entry with `change`, every other key kept: a plain line stays words.
                function entryWith(change) {
                    const was = row.entry ? row.held : { label: row.chosen, value: typeof row.held === "string" ? row.held : "" }
                    return Object.assign({}, was, change)
                }

                // A row that is a line again (written, or one before it taken out) may be sent anew.
                onFreshChanged: row.sent = false

                Layout.fillWidth: true
                spacing: 6

                // Made for labelled lines alone: a phone pays for every object (docs/qt-quick.md).
                Loader {
                    active: lines.labelled
                    visible: active
                    Layout.preferredWidth: 110
                    sourceComponent: Component {
                        LabelBox {
                            objectName: "thingLineLabel-" + (editor.spot ? editor.spot.field : "") + "-" + row.index
                            offered: editor.options || []
                            label: row.label
                            line: row.held
                            field: editor.spot ? editor.spot.field : ""
                            index: row.index
                            onChosen: value => {
                                // A row the read just shown made again writes nothing (review 74 R74-1).
                                if (!row.alive || lines.itemAt(row.index) !== row)
                                    return
                                if (row.fresh) {
                                    row.chosen = value
                                    return
                                }
                                const all = lines.kept.slice()
                                all[row.index] = row.entryWith({ label: value })
                                editor.written(all)
                            }
                        }
                    }
                }
                TextField {
                    id: line

                    // Its words as the line holds them; read again (a write, another device's
                    // change, never while words are typed: `typingBegins`), shown unless words
                    // typed here wait to be written (review 68 R68-1).
                    readonly property string held: typeof row.held === "string" ? row.held : row.entry && row.held.value ? String(row.held.value) : ""
                    property string loaded: ""

                    function load() {
                        line.text = line.held
                        line.loaded = line.text
                    }

                    objectName: "thingLine-" + (editor.spot ? editor.spot.field : "") + "-" + row.index
                    Layout.fillWidth: true
                    Component.onCompleted: {
                        line.load()
                        // Words a refused write left for this row, its line still here (`typedEnds`).
                        const back = editor.spot ? card.takeBack(editor.spot.field, row.index, "") : null
                        if (back !== null)
                            line.text = back
                        if (card.focusLine && editor.spot && card.focusLine.field === editor.spot.field && card.focusLine.index === row.index)
                            Qt.callLater(() => line.forceActiveFocus())
                    }
                    // Its line taken as written while its words end (`showing`): the words are the
                    // write's, never set back under it (`takeWritten`).
                    onHeldChanged: {
                        if (card.showing && line.text !== line.loaded)
                            return
                        if (!line.activeFocus || line.text === line.loaded)
                            line.load()
                    }
                    onTextEdited: {
                        if (editor.spot)
                            card.typingBegins(editor.spot.field, row.index, "")
                    }
                    onActiveFocusChanged: {
                        if (line.activeFocus && editor.spot)
                            card.focusLine = { field: editor.spot.field, index: row.index }
                    }
                    onEditingFinished: {
                        // A row made again in its place (the card read again) says nothing.
                        if (!row.alive || !editor.spot || lines.itemAt(row.index) !== row)
                            return
                        const changed = row.fresh ? !row.sent && line.text.trim() !== "" : line.text !== line.held
                        // Refused as changed meanwhile: its words stay while Enter keeps the caret
                        // in it, or the line shows as read (a new line goes, `typedEnds`).
                        if (card.typedEnds(editor.spot.field, row.index, "", line.text, changed, line.activeFocus)) {
                            if (card.typing === null)
                                line.load()
                            return
                        }
                        // A row the read just shown made again (another count of lines) writes
                        // nothing: its index and words are no longer the list's, and would go over
                        // another line (review 74 R74-1).
                        if (!row.alive || lines.itemAt(row.index) !== row)
                            return
                        // Its words sent (or kept): what is read again from now on replaces them.
                        line.loaded = line.text
                        // Words as the line held them write nothing.
                        if (!changed)
                            return
                        // An entry taken out once its words are: a line left empty says nothing.
                        const said = l => card.lineWordsOf(l) !== ""
                        if (row.fresh) {
                            if (row.sent || line.text.trim() === "")
                                return
                            row.sent = true
                            // Written before its wait is counted off: the row stays, now a line.
                            const field = editor.spot.field
                            editor.written(lines.kept.concat([lines.labelled ? row.entryWith({ value: line.text }) : line.text]))
                            card.lessPending(field)
                            return
                        }
                        const all = lines.kept.slice()
                        const was = all[row.index]
                        if (typeof was === "string" && was !== line.text)
                            all[row.index] = line.text
                        else if (was !== null && typeof was === "object" && String(was.value || "") !== line.text)
                            all[row.index] = Object.assign({}, was, { value: line.text })
                        else
                            return
                        editor.written(all.filter(said))
                    }
                }
            }
        }
        // Structured entries (card-unity step 13b): one address (a client's billing address, its
        // delivery), or places (a person's, a contact's postal addresses), each labelled as a
        // line is, its parts one a line (the street on several), the postcode beside the city,
        // the state beside the country. A part changed writes the entry with it, every other key
        // kept as the entry holds it (an id, an order, what a later version wrote); an entry whose
        // parts say nothing goes; one added is written once a part holds words, its label chosen
        // or typed before.
        Repeater {
            id: entries

            readonly property bool one: editor.kind === "address"
            readonly property var kept: entries.one ? (editor.value !== null && typeof editor.value === "object" && !Array.isArray(editor.value) ? [editor.value] : []) : editor.kind === "places" && Array.isArray(editor.value) ? editor.value : []
            // One address with nothing said yet shows its fields at once; places wait for « Ajouter ».
            readonly property int waiting: entries.one ? (entries.kept.length === 0 ? 1 : 0) : editor.kind === "places" && editor.spot ? card.pendingLines[editor.spot.field] || 0 : 0
            readonly property bool labelled: editor.kind === "places" && (editor.options || []).length > 0
            // The parts in rows: the postcode beside the city, the state beside the country.
            readonly property var rows: {
                const parts = editor.spot && (editor.kind === "address" || editor.kind === "places") ? editor.spot.parts || [] : []
                const out = []
                for (let i = 0; i < parts.length; i++) {
                    if ((parts[i] === "postcode" && parts[i + 1] === "city") || (parts[i] === "state" && parts[i + 1] === "country")) {
                        out.push([parts[i], parts[i + 1]])
                        i++
                    } else {
                        out.push([parts[i]])
                    }
                }
                return out
            }

            // By count, as the lines (review 57 R57-3).
            model: editor.kind === "address" || editor.kind === "places" ? entries.kept.length + entries.waiting : 0

            delegate: RowLayout {
                id: entryRow

                required property int index
                readonly property bool fresh: entryRow.index >= entries.kept.length
                // A new entry's label as chosen before its words.
                property string chosen: ""
                // The entry as the card read it (not `modelData`, which a model gives as Qt's own
                // lists, never the record's arrays).
                readonly property var held: entryRow.fresh ? (entries.labelled ? { label: entryRow.chosen } : {}) : entries.kept[entryRow.index]
                property bool sent: false

                onFreshChanged: entryRow.sent = false

                function focusLine() {
                    const first = card.findNamed(entryRow, "thingPart-" + editor.spot.field + "-" + entryRow.index + "-" + (editor.spot.parts || [])[0])
                    if (first)
                        first.forceActiveFocus()
                }

                // The entry with `change`, every other key kept; written as its spot keeps it.
                function write(change) {
                    // A row the read just shown made again writes nothing: its index is no
                    // longer the entry's (review 74 R74-1).
                    if (entries.itemAt(entryRow.index) !== entryRow)
                        return
                    const now = Object.assign({}, entryRow.held, change)
                    if (entries.one) {
                        editor.written(card.entrySays(editor.spot, now) ? now : null)
                        return
                    }
                    const all = entries.kept.slice()
                    const added = entryRow.fresh
                    if (added) {
                        if (entryRow.sent || !card.entrySays(editor.spot, now)) {
                            if (change.label !== undefined)
                                entryRow.chosen = change.label
                            return
                        }
                        entryRow.sent = true
                        all.push(now)
                    } else {
                        all[entryRow.index] = now
                    }
                    const field = editor.spot.field
                    editor.written(all.filter(e => card.entrySays(editor.spot, e)))
                    // Its wait counted off once written: the row stays, now an entry.
                    if (added)
                        card.lessPending(field)
                }

                Layout.fillWidth: true
                spacing: 6

                Loader {
                    active: entries.labelled
                    visible: active
                    Layout.preferredWidth: 110
                    Layout.alignment: Qt.AlignTop
                    sourceComponent: Component {
                        LabelBox {
                            objectName: "thingEntryLabel-" + (editor.spot ? editor.spot.field : "") + "-" + entryRow.index
                            offered: editor.options || []
                            label: String(entryRow.held.label || "")
                            line: entryRow.held
                            field: editor.spot ? editor.spot.field : ""
                            index: entryRow.index
                            onChosen: value => entryRow.write({ label: value })
                        }
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    Repeater {
                        // Rows that stay: an address's parts come from its field's description, never from what is typed.
                        model: entries.rows

                        delegate: RowLayout {
                            id: partRow

                            required property var modelData

                            Layout.fillWidth: true
                            spacing: 6

                            Repeater {
                                // Rows that stay: the names of the one or two parts of a line.
                                model: partRow.modelData

                                delegate: Loader {
                                    id: part

                                    required property string modelData
                                    required property int index
                                    readonly property string name: part.modelData
                                    // The street and a contact's address hold several lines.
                                    readonly property bool several: part.name === "lines" || part.name === "value"
                                    readonly property string shown: {
                                        const v = entryRow.held[part.name]
                                        return v !== null && typeof v === "object" && typeof v.length === "number" ? Array.prototype.slice.call(v).join("\n") : v === null || v === undefined ? "" : String(v)
                                    }
                                    readonly property string hint: part.name === "value" ? (editor.spot ? editor.spot.word : "") : card.sioul.text(part.name === "lines" ? "person-place-street" : "person-place-" + part.name)

                                    // The first of two (the postcode, the state) is narrow.
                                    Layout.preferredWidth: partRow.modelData.length > 1 && part.index === 0 ? 90 : -1
                                    Layout.fillWidth: !(partRow.modelData.length > 1 && part.index === 0)
                                    sourceComponent: part.several ? severalLines : oneLine

                                    // Kept: its words, when they changed; a street's lines as a list, one a line.
                                    function keep(text) {
                                        if (text === part.shown)
                                            return
                                        entryRow.write({ [part.name]: part.name === "lines" ? text.split("\n").map(l => l.trim()).filter(l => l !== "") : text })
                                    }
                                    function placed(item) {
                                        if (card.focusLine && editor.spot && card.focusLine.field === editor.spot.field && card.focusLine.index === entryRow.index && card.focusLine.part === part.name)
                                            Qt.callLater(() => item.forceActiveFocus())
                                    }
                                    function focused() {
                                        card.focusLine = { field: editor.spot.field, index: entryRow.index, part: part.name }
                                    }
                                    // Words typed: the card's reads wait for them (`typingBegins`).
                                    function typing() {
                                        card.typingBegins(editor.spot.field, entryRow.index, part.name)
                                    }
                                    // Its editing ended (`item`, its field): kept when its words
                                    // changed; a write refused as changed meanwhile writes nothing,
                                    // its words staying or the part shown as read (`typedEnds`).
                                    function ended(item) {
                                        // A row made again in its place (the card read again) says nothing.
                                        if (!editor.spot || entries.itemAt(entryRow.index) !== entryRow)
                                            return
                                        const changed = item.text !== item.loaded
                                        if (card.typedEnds(editor.spot.field, entryRow.index, part.name, item.text, changed, item.activeFocus)) {
                                            if (card.typing === null)
                                                item.load()
                                            return
                                        }
                                        // A row the read just shown made again writes nothing (review 74 R74-1).
                                        if (entries.itemAt(entryRow.index) !== entryRow)
                                            return
                                        if (changed)
                                            part.keep(item.text)
                                        item.loaded = item.text
                                    }

                                    Component {
                                        id: oneLine

                                        TextField {
                                            id: partField

                                            // Its words as the entry holds them; read again, shown
                                            // unless words typed here wait to be written.
                                            readonly property string held: part.shown
                                            property string loaded: ""

                                            function load() {
                                                partField.text = partField.held
                                                partField.loaded = partField.text
                                            }

                                            objectName: "thingPart-" + (editor.spot ? editor.spot.field : "") + "-" + entryRow.index + "-" + part.name
                                            placeholderText: card.theme.plain(part.hint)
                                            Accessible.name: part.hint
                                            Component.onCompleted: {
                                                partField.load()
                                                const back = card.takeBack(editor.spot.field, entryRow.index, part.name)
                                                if (back !== null)
                                                    partField.text = back
                                                part.placed(partField)
                                            }
                                            // Its line taken as written while its words end (`showing`): the words are the
                                            // write's, never set back under it (`takeWritten`).
                                            onHeldChanged: {
                                                if (card.showing && partField.text !== partField.loaded)
                                                    return
                                                if (!partField.activeFocus || partField.text === partField.loaded)
                                                    partField.load()
                                            }
                                            onTextEdited: part.typing()
                                            onActiveFocusChanged: {
                                                if (partField.activeFocus)
                                                    part.focused()
                                            }
                                            onEditingFinished: part.ended(partField)
                                        }
                                    }
                                    Component {
                                        id: severalLines

                                        TextArea {
                                            id: partArea

                                            // As the area first showed it: written only once
                                            // changed, a street nobody touched kept to the
                                            // character (review 57 R57-1, as the text's).
                                            readonly property string held: part.shown
                                            property string loaded: ""

                                            function load() {
                                                partArea.text = partArea.held
                                                partArea.loaded = partArea.text
                                            }

                                            objectName: "thingPart-" + (editor.spot ? editor.spot.field : "") + "-" + entryRow.index + "-" + part.name
                                            wrapMode: TextEdit.Wrap
                                            placeholderText: card.theme.plain(part.hint)
                                            Accessible.name: part.hint
                                            Component.onCompleted: {
                                                partArea.load()
                                                const back = card.takeBack(editor.spot.field, entryRow.index, part.name)
                                                if (back !== null)
                                                    partArea.text = back
                                                part.placed(partArea)
                                            }
                                            // Its line taken as written while its words end (`showing`): the words are the
                                            // write's, never set back under it (`takeWritten`).
                                            onHeldChanged: {
                                                if (card.showing && partArea.text !== partArea.loaded)
                                                    return
                                                if (!partArea.activeFocus || partArea.text === partArea.loaded)
                                                    partArea.load()
                                            }
                                            onTextChanged: {
                                                if (partArea.activeFocus && partArea.text !== partArea.loaded && partArea.text !== partArea.held)
                                                    part.typing()
                                            }
                                            Keys.onTabPressed: event => card.tabOut(partArea, true, event)
                                            Keys.onBacktabPressed: event => card.tabOut(partArea, false, event)
                                            onActiveFocusChanged: {
                                                if (partArea.activeFocus)
                                                    part.focused()
                                            }
                                            onEditingFinished: part.ended(partArea)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // Identifiers (a client's, card-unity step 13b): each its kind chosen (one it holds that
        // the list does not name shown as itself), its value typed, printed on invoices or not;
        // every other key kept. One emptied goes; one added is written once its value is typed,
        // with the kind and the tick chosen before.
        Repeater {
            id: idRows

            readonly property var kept: editor.kind === "ids" && Array.isArray(editor.value) ? editor.value : []
            readonly property int waiting: editor.kind === "ids" && editor.spot ? card.pendingLines[editor.spot.field] || 0 : 0

            // By count, as the lines (review 57 R57-3).
            model: editor.kind === "ids" ? idRows.kept.length + idRows.waiting : 0

            delegate: RowLayout {
                id: idRow

                required property int index
                readonly property bool fresh: idRow.index >= idRows.kept.length
                // A new one's kind and tick as chosen before its value: the list's first, printed.
                property var chosen: ({ kind: (editor.options || []).length > 0 ? editor.options[0].value : "other", value: "", printed: true })
                readonly property var held: idRow.fresh ? idRow.chosen : idRows.kept[idRow.index]
                readonly property var kinds: {
                    const out = (editor.options || []).slice()
                    const kind = String(idRow.held.kind || "")
                    if (kind !== "" && !out.some(o => o.value === kind))
                        out.push({ value: kind, word: kind })
                    return out
                }
                property bool sent: false

                onFreshChanged: idRow.sent = false

                function focusLine() {
                    idValue.forceActiveFocus()
                }

                function write(change) {
                    // A row the read just shown made again writes nothing (review 74 R74-1).
                    if (idRows.itemAt(idRow.index) !== idRow)
                        return
                    const now = Object.assign({}, idRow.held, change)
                    const all = idRows.kept.slice()
                    if (idRow.fresh) {
                        if (idRow.sent || String(now.value || "").trim() === "") {
                            idRow.chosen = now
                            return
                        }
                        idRow.sent = true
                        all.push(now)
                    } else {
                        all[idRow.index] = now
                    }
                    const field = editor.spot.field
                    const added = idRow.fresh
                    editor.written(all.filter(e => e !== null && typeof e === "object" && String(e.value || "").trim() !== ""))
                    // Its wait counted off once written: the row stays, now an identifier.
                    if (added)
                        card.lessPending(field)
                }

                Layout.fillWidth: true
                spacing: 6

                // Its kind chosen from the list goes to the identifier the list was opened on: a read
                // shown under the open list that put another one in this row writes nothing, said
                // (review 75 R75-1, as a line's label).
                PlainComboBox {
                    id: kindBox

                    // What the identifier said when the list was opened: "" while it is closed.
                    property string openedOn: ""

                    objectName: "thingIdKind-" + (editor.spot ? editor.spot.field : "") + "-" + idRow.index
                    Layout.preferredWidth: 110
                    model: idRow.kinds.map(o => card.theme.plain(o.word))
                    currentIndex: Math.max(0, idRow.kinds.findIndex(o => o.value === idRow.held.kind))
                    Accessible.name: editor.spot ? editor.spot.word : ""
                    onActivated: index => {
                        // Moved under the open list: refused, even the kind the identifier now in
                        // this row already has (review 76 R76-1).
                        const moved = kindBox.openedOn !== "" && kindBox.openedOn !== card.canonical(idRow.held) && !card.ownLayout(editor.spot ? editor.spot.field : "", idRow.index, kindBox.openedOn, idRow.held)
                        kindBox.openedOn = ""
                        if (moved) {
                            card.sioul.status = card.sioul.text("card-changed-since")
                            kindBox.currentIndex = Qt.binding(() => Math.max(0, idRow.kinds.findIndex(o => o.value === idRow.held.kind)))
                            return
                        }
                        if (idRow.kinds[index].value === idRow.held.kind)
                            return
                        idRow.write({ kind: idRow.kinds[index].value })
                    }

                    Connections {
                        target: kindBox.popup
                        function onAboutToShow() {
                            kindBox.openedOn = card.canonical(idRow.held)
                        }
                        function onClosed() {
                            kindBox.openedOn = ""
                        }
                    }
                }
                TextField {
                    id: idValue

                    // Its value as the identifier holds it; read again, shown unless words typed
                    // here wait to be written: the card's reads wait for them, and their write is
                    // refused when the identifiers changed meanwhile (`typedEnds`, review 72 R72-S1).
                    readonly property string held: String(idRow.held.value || "")
                    property string loaded: ""

                    function load() {
                        idValue.text = idValue.held
                        idValue.loaded = idValue.text
                    }

                    objectName: "thingIdValue-" + (editor.spot ? editor.spot.field : "") + "-" + idRow.index
                    Layout.fillWidth: true
                    Accessible.name: editor.spot ? editor.spot.word : ""
                    Component.onCompleted: {
                        idValue.load()
                        // Words a refused write left for this row, its identifier still here.
                        const back = editor.spot ? card.takeBack(editor.spot.field, idRow.index, "value") : null
                        if (back !== null)
                            idValue.text = back
                        if (card.focusLine && editor.spot && card.focusLine.field === editor.spot.field && card.focusLine.index === idRow.index)
                            Qt.callLater(() => idValue.forceActiveFocus())
                    }
                    // Its line taken as written while its words end (`showing`): the words are the
                    // write's, never set back under it (`takeWritten`).
                    onHeldChanged: {
                        if (card.showing && idValue.text !== idValue.loaded)
                            return
                        if (!idValue.activeFocus || idValue.text === idValue.loaded)
                            idValue.load()
                    }
                    onTextEdited: {
                        if (editor.spot)
                            card.typingBegins(editor.spot.field, idRow.index, "value")
                    }
                    onActiveFocusChanged: {
                        if (idValue.activeFocus && editor.spot)
                            card.focusLine = { field: editor.spot.field, index: idRow.index }
                    }
                    onEditingFinished: {
                        // A row made again in its place (the card read again) says nothing.
                        if (!editor.spot || idRows.itemAt(idRow.index) !== idRow)
                            return
                        if (card.typedEnds(editor.spot.field, idRow.index, "value", idValue.text, idValue.text !== idValue.held, idValue.activeFocus)) {
                            if (card.typing === null)
                                idValue.load()
                            return
                        }
                        // A row the read just shown made again writes nothing (review 74 R74-1).
                        if (idRows.itemAt(idRow.index) !== idRow)
                            return
                        idValue.loaded = idValue.text
                        if (idValue.text !== String(idRow.held.value || ""))
                            idRow.write({ value: idValue.text })
                    }
                }
                // Printed on invoices (« Imprimé »); held by the identifier as it is, true unless said.
                CheckBox {
                    objectName: "thingIdPrinted-" + (editor.spot ? editor.spot.field : "") + "-" + idRow.index
                    text: card.sioul.text("clients-id-printed")
                    checked: idRow.held.printed !== false
                    onClicked: idRow.write({ printed: checked })
                }
            }
        }
        Button {
            id: addLine

            objectName: "thingAddLine"
            visible: editor.kind === "lines" || editor.kind === "places" || editor.kind === "ids"
            text: card.sioul.text("thing-add-line")
            onClicked: {
                // The caret taken first, as a click gives it on most systems (not on macOS): words
                // typed in a line end, written or refused, before the rows are made again with
                // one more (review 72 R72-1: never a row made again under words typed).
                addLine.forceActiveFocus()
                const list = editor.kind === "places" ? entries : editor.kind === "ids" ? idRows : lines
                const pending = Object.assign({}, card.pendingLines)
                pending[editor.spot.field] = (pending[editor.spot.field] || 0) + 1
                card.focusLine = { field: editor.spot.field, index: list.kept.length + pending[editor.spot.field] - 1 }
                card.pendingLines = pending
                Qt.callLater(() => {
                    const added = list.itemAt(card.focusLine ? card.focusLine.index : -1)
                    if (added)
                        added.focusLine()
                })
            }
        }

        // The choices, with what it holds that no list names (a category of its own).
        function optionsWithValues() {
            const out = (editor.options || []).slice()
            for (const v of editor.value || []) {
                if (typeof v === "string" && !out.some(o => o.value === v))
                    out.push({ value: v, word: v })
            }
            return out
        }

        // A line kept: its words, when they changed.
        function keep() {
            const was = editor.value === null || editor.value === undefined ? "" : String(editor.value)
            if (lineField.text !== was)
                editor.written(lineField.text)
        }
    }
}
