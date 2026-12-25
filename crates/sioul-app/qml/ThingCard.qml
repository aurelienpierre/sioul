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
    property var held: ({})
    property var heldTies: []
    property string makingToken: ""
    property int makingOpened: -1
    property bool makeAsked: false
    // What it was opened with (« Ajouter », a page): {title, tie, …its fields}.
    property var fill: ({})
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
    // A bookmark's capture to read in its block (the capture bar's « Lire »), given by the host
    // at each opening (`CardHost.thingFollows`): "" then the capture, so that the same one
    // asked again is read again (review 51–53 R5153-4).
    property string readAsked: ""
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
        const given = card.fill && typeof card.fill.title === "string" ? card.fill.title.trim() : ""
        return given !== "" && typed.trim() === given ? "" : typed
    }
    readonly property var lineRead: card.making && card.there && (card.thing.sheet.reads || []).length > 0 && card.typedLine.trim() !== "" && typeof card.sioul.thingLine === "function" ? JSON.parse(card.sioul.thingLine(card.kind, card.typedLine) || "{}") : ({})

    typeKind: card.kind
    typeWord: card.making && card.there ? card.thing.sheet["new"] : ""
    title: card.making ? card.typedTitle : card.there ? card.thing.title : card.thing !== null && card.thing.problem ? card.thing.problem : ""
    pilled: true
    light: true
    titleWritable: card.there
    titlePlaceholder: card.making ? card.askedSpot.word : ""
    heldCount: card.heldTies.length
    toolSource: card.there && !card.making && (card.thing.uri || "") !== "" ? { uri: card.thing.uri, kind: card.kind, key: card.thing.id, title: card.thing.title } : null
    deletable: card.there && !card.making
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
        card.cardAsk.args = JSON.stringify({ kind: kind, id: id })
        card.cardAsk.again()
    }

    function took(text) {
        if (card.making)
            return
        const read = JSON.parse(text || "{}")
        if (read.kind !== card.kind || (read.id || "") !== card.thingId)
            return
        card.thing = read
        if (read.title)
            card.host.named(read.id || "", read.title)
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
        card.held = ({})
        card.heldTies = card.fill.tie ? [{ uri: card.fill.tie, title: "", kind: "" }] : []
        card.makingToken = ""
        card.makingOpened = -1
        card.added = ({})
        card.allDetails = details === true
        card.pendingLines = ({})
        card.focusLine = null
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
        card.writeTitle()
        Qt.callLater(() => {
            if (card.making && card.titleEditing)
                card.titleFocus()
        })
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
        let at = card.there ? card.thing.record : null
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

    // What the card holds, as its editor shows it: a flag ticked or not, the domains a list.
    function editorValue(spot) {
        const value = card.valueOf(spot.field)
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
            return (Array.isArray(value) ? value : []).map(v => typeof v === "string" ? v : v !== null && typeof v === "object" ? String(v.value || "").trim() : "").filter(w => w !== "").join(", ")
        case "file":
            // By its name, not its whole address.
            return decodeURIComponent(String(value || "").split(/[\/\\]/).pop())
        default:
            return value === null || value === undefined ? "" : String(value).trim()
        }
    }

    // What a pill says: a value's words, a number's or a day's with its name (« Seuil 10 »);
    // nothing said, the field's name, faint.
    function pillWord(spot) {
        const words = card.lineWords(spot) || (card.there && card.thing.shown ? card.thing.shown[spot.field] || "" : "")
        if (words === "")
            return spot.word
        return ["number", "amount", "day", "line", "file"].indexOf(spot.editor) >= 0 ? spot.word + " " + words : words
    }

    // One field changed (`value` as its editor gives it): shown at once; a new thing's held
    // until it is made, a thing's written off the window's thread (`changeThing`).
    function change(spot, value) {
        if (!card.there)
            return
        let kept = value
        if (spot.editor === "flag")
            kept = value === true ? spot.on : spot.off
        else if (spot.editor === "area")
            kept = (value || []).join("+")
        const shown = Object.assign({}, card.thing.shown)
        shown[spot.field] = card.wordsOf(spot, value)
        card.thing = Object.assign({}, card.thing, { record: card.withValue(card.thing.record, spot.field, kept), shown: shown })
        if (card.making) {
            const held = Object.assign({}, card.held)
            held[spot.field] = value
            card.held = held
            return
        }
        card.tokens += 1
        card.sioul.changeThing("thing-" + card.tokens + "-" + Date.now(), card.kind, card.thing.id, spot.field, JSON.stringify(value))
    }

    // A thing's change written, or put back by its Undo: read again, the window's own words.
    // A change that moved its id (`now`: a stretch's key) follows it.
    function written(answer) {
        const read = JSON.parse(answer || "{}")
        if (card.making || !card.there || read.kind !== card.kind || read.id !== card.thing.id)
            return
        if ((read.now || "") !== "" && read.now !== read.id) {
            card.thingId = read.now
            card.thing = Object.assign({}, card.thing, { id: read.now })
            if (card.host.ref !== null && card.host.ref.card === "thing")
                card.host.ref = Object.assign({}, card.host.ref, { itemId: read.now })
            card.cardAsk.args = JSON.stringify({ kind: card.kind, id: read.now })
        }
        card.cardAsk.again()
    }

    // ---------------------------------------------------------------- making

    // Its title given (Enter, Ctrl+Enter, or the card left with words in it): made with
    // everything held, in one order of the forms' thread (`makeThing`). Asked once. Sent:
    // what it was made from (`fill`, its tie apart) and what came from now as it opened
    // (`now`), from which the thing is made as the card showed it, then what was touched.
    // `leaving`: the card is being left; what it needs and lacks is then said, never asked.
    function makeNow(leaving) {
        const typed = card.typedTitle.trim()
        if (!card.making || card.makingToken !== "" || typed === "")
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
        held[card.askedSpot.field] = title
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
        card.makingToken = "new-" + card.kind + "-" + Date.now() + "-" + Math.floor(Math.random() * 1e9)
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
        const capture = card.kind === "bookmark" && (card.held.capture !== undefined ? card.held.capture === true : card.valueOf("capture") === true)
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
        card.endTitle()
        if (card.making && card.typedTitle.trim() !== "")
            card.makeNow(true)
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
    readonly property var pillSpots: card.spots.filter(s => s.field !== card.askedSpot.field && (s.place === "pill" || (s.place === "detail" && s.editor !== "own" && (card.hasValue(s) || card.added[s.field] === true))))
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

    // A pill's editor under it (a sheet on a phone); a field the thing keeps as it is opens
    // none: the status line says why.
    function openEditor(spot, pill) {
        if (card.fixed.indexOf(spot.field) >= 0) {
            card.said(card.thing.record.says || "")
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
            card.written(answer)
        }
        function onThingMade(token, answer) {
            card.made(token, answer)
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
    Repeater {
        model: card.allSpots

        delegate: ColumnLayout {
            id: allRow

            required property var modelData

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
    Repeater {
        model: card.blockSpots

        delegate: ColumnLayout {
            id: blockRow

            required property var modelData

            objectName: "thingBlock-" + blockRow.modelData.field
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: blockRow.modelData.word
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.weight: Font.DemiBold
                color: card.theme.text
            }
            FieldEditor {
                Layout.fillWidth: true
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
            }
        }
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
                        text: line.modelData.word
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

    // « Lier à… » on a new thing: the thing chosen is held (`heldTies`). Made at its first press.
    property var tiePickerMade: null
    function tiePicker() {
        if (card.tiePickerMade === null)
            card.tiePickerMade = tiePickerForm.createObject(card)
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

    // A project's page, for what it gathers (its tasks, its time, its mail); a supply's, for
    // its stock, its lots and its history; a budget's, for its movements: « Sa page ».
    actions: [
        Button {
            objectName: "thingPage"
            visible: card.there && !card.making && ["project", "supply", "budget"].indexOf(card.kind) >= 0
            text: card.sioul.text("thing-own-page")
            onClicked: {
                if (card.kind === "supply")
                    card.window.openSupply(card.thing.id)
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
        }
    ]

    // One field's editor, by what its table says (sheets.rs, `Editor`): one field, a day, a
    // list, boxes to tick, the domain, categories, a file, a text, lines. `written` says its
    // new value; `done` that its pop-up may close.
    component FieldEditor: ColumnLayout {
        id: editor

        property var spot: null
        property var value: null
        property var options: []
        readonly property string kind: editor.spot ? editor.spot.editor : ""

        signal written(var value)
        signal done

        spacing: 4

        // One line, a number, an amount: Enter or leaving it keeps it.
        TextField {
            id: lineField

            objectName: "thingField"
            visible: ["line", "number", "amount", "file"].indexOf(editor.kind) >= 0
            Layout.fillWidth: true
            text: editor.value === null || editor.value === undefined ? "" : String(editor.value)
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
        DateField {
            id: dayField

            objectName: "thingDay"
            visible: editor.kind === "day"
            Layout.fillWidth: true
            theme: card.theme
            sioul: card.sioul
            locale: Qt.locale(card.sioul.text("qt-locale"))
            pickLabel: editor.spot ? editor.spot.word : ""
            date: editor.kind === "day" && editor.value ? String(editor.value) : ""
            onEdited: {
                if (dayField.date === "" || /^\d{4}-\d{2}-\d{2}$/.test(dayField.date))
                    editor.written(dayField.date)
            }
        }
        // One choice: the chosen one marked; a press keeps it and closes.
        Repeater {
            model: editor.kind === "choice" ? editor.options : []

            delegate: RadioButton {
                id: one

                required property var modelData

                Layout.fillWidth: true
                text: one.modelData.word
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
            placeholderText: editor.spot ? editor.spot.word : ""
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

            objectName: "thingText"
            visible: editor.kind === "text"
            Layout.fillWidth: true
            wrapMode: TextEdit.Wrap
            text: editor.kind === "text" && editor.value ? String(editor.value) : ""
            Accessible.name: editor.spot ? editor.spot.word : ""
            onEditingFinished: {
                if (textArea.text !== String(editor.value || ""))
                    editor.written(textArea.text)
            }
        }
        // The fields a person made for every thing of the type (a supply's own): one line each,
        // under its name; the value an object of them by id.
        Repeater {
            model: editor.kind === "own" ? editor.options : []

            delegate: ColumnLayout {
                id: own

                required property var modelData

                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: own.modelData.name
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                TextField {
                    id: ownField

                    objectName: "thingOwn-" + own.modelData.id
                    Layout.fillWidth: true
                    text: editor.value && editor.value[own.modelData.id] !== undefined && editor.value[own.modelData.id] !== null ? String(editor.value[own.modelData.id]) : ""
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

            model: lines.kept.concat(Array(lines.waiting).fill(""))

            delegate: RowLayout {
                id: row

                required property var modelData
                required property int index
                readonly property bool fresh: row.index >= lines.kept.length
                readonly property bool entry: row.modelData !== null && typeof row.modelData === "object"
                // Its label as the entry holds it; a new line's as chosen before its words.
                property string chosen: ""
                readonly property string label: row.entry ? String(row.modelData.label || "") : row.chosen
                // The labels offered: the list, then the one it holds that the list does not name.
                readonly property string labelWord: row.label.split(",")[0].trim()
                readonly property var labels: {
                    const out = (editor.options || []).slice()
                    if (row.labelWord !== "" && !out.some(o => o.value === row.labelWord))
                        out.push({ value: row.labelWord, word: row.labelWord })
                    return out
                }
                // Written once: the line made again by the write loses the caret, and
                // that loss finishes its editing a second time.
                property bool sent: false

                function focusLine() {
                    line.forceActiveFocus()
                }

                // The entry with `change`, every other key kept: a plain line stays words.
                function entryWith(change) {
                    const was = row.entry ? row.modelData : { label: row.chosen, value: typeof row.modelData === "string" ? row.modelData : "" }
                    return Object.assign({}, was, change)
                }

                Layout.fillWidth: true
                spacing: 6

                // Made for labelled lines alone: a phone pays for every object (docs/qt-quick.md).
                Loader {
                    active: lines.labelled
                    visible: active
                    Layout.preferredWidth: 110
                    sourceComponent: Component {
                        PlainComboBox {
                            objectName: "thingLineLabel-" + (editor.spot ? editor.spot.field : "") + "-" + row.index
                            model: row.labels.map(o => card.theme.plain(o.word))
                            currentIndex: Math.max(0, row.labels.findIndex(o => o.value === row.labelWord))
                            Accessible.name: card.sioul.text("person-label")
                            onActivated: index => {
                                const value = row.labels[index].value
                                if (value === row.labelWord)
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

                    objectName: "thingLine-" + (editor.spot ? editor.spot.field : "") + "-" + row.index
                    Layout.fillWidth: true
                    text: typeof row.modelData === "string" ? row.modelData : row.entry && row.modelData.value ? String(row.modelData.value) : ""
                    Component.onCompleted: {
                        if (card.focusLine && editor.spot && card.focusLine.field === editor.spot.field && card.focusLine.index === row.index)
                            Qt.callLater(() => line.forceActiveFocus())
                    }
                    onActiveFocusChanged: {
                        if (line.activeFocus && editor.spot)
                            card.focusLine = { field: editor.spot.field, index: row.index }
                    }
                    onEditingFinished: {
                        // An entry taken out once its words are: a line left empty says nothing.
                        const said = l => typeof l === "string" ? l.trim() !== "" : l !== null && typeof l === "object" && String(l.value || "").trim() !== ""
                        if (row.fresh) {
                            if (row.sent || line.text.trim() === "")
                                return
                            row.sent = true
                            const pending = Object.assign({}, card.pendingLines)
                            pending[editor.spot.field] = Math.max(0, (pending[editor.spot.field] || 0) - 1)
                            card.pendingLines = pending
                            editor.written(lines.kept.concat([lines.labelled ? row.entryWith({ value: line.text }) : line.text]))
                            return
                        }
                        const all = lines.kept.slice()
                        const was = all[row.index]
                        if (typeof was === "string" && was !== line.text)
                            all[row.index] = line.text
                        else if (row.entry && String(was.value || "") !== line.text)
                            all[row.index] = row.entryWith({ value: line.text })
                        else
                            return
                        editor.written(all.filter(said))
                    }
                }
            }
        }
        Button {
            objectName: "thingAddLine"
            visible: editor.kind === "lines"
            text: card.sioul.text("thing-add-line")
            onClicked: {
                const pending = Object.assign({}, card.pendingLines)
                pending[editor.spot.field] = (pending[editor.spot.field] || 0) + 1
                card.focusLine = { field: editor.spot.field, index: lines.kept.length + pending[editor.spot.field] - 1 }
                card.pendingLines = pending
                Qt.callLater(() => {
                    const added = lines.itemAt(card.focusLine ? card.focusLine.index : -1)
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
