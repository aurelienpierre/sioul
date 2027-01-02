// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Notes: your folder of Markdown files, read as Obsidian reads a vault.
// Three columns, as Mail's: the folders (FolderTree.qml: every note, what
// changed lately, the notes in no folder, then the folders), the notes of the
// line chosen, the note. Where three columns do not fit, and on a phone, the
// folders are behind one drop-down (TreeDrop.qml). The search finds a note by
// its title, path and tags at once, and by its text after a pause in typing
// (notesview.rs). The views' one head (ViewHead.qml) chooses the order (by
// title, last changed, created) and the type, kept on this device; while a
// voice memo records, its line takes the tools' place. A note
// opens read, its links followed with a click, wherever they lead (another
// note, a task, a message), its checklist's boxes ticked with a tap; editing
// is one switch away. On the side: its
// outline, what is tied to it, and its unticked lines, each one click from
// becoming a task; on a narrow screen, the outline folds at the top of the note.
//
// A note is read as a list of its blocks (Rust cuts them: compose::markdown_blocks),
// only those in sight laid out, so that a long note shows at once; the editor
// takes the note's text only when Edit is pressed; a change elsewhere in the
// notes folder leaves the note open as it is (docs/tasks.md, "Notes: a long note opens at once").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // A narrow screen (a phone): what is tied to a note goes under it.
    // So too where the folders and the list leave the note less than 680: its text keeps its room.
    readonly property bool narrow: page.width < 640 || page.noteWidth < 680
    // Read while shown: a page out of sight keeps what it showed, and reads
    // again when it comes back; results landing meanwhile cost nothing.
    property string notesText: ""
    readonly property var shown: page.notesText ? JSON.parse(page.notesText) : ({ missing: false, notes: [], recent: [], folders: [], groups: [], show: "folder", type: "all", query: "", looking: false, namesOnly: false })
    // What the list shows and of which type, as Rust keeps them on this device; whether it shows what a search found.
    readonly property string showing: page.shown.show || "folder"
    readonly property string typed: page.shown.type || "all"
    readonly property bool searching: (page.shown.query || "") !== ""
    // A phone's notes in Documents (docs/notes-folder.md, "On a phone"): `offer`, the one
    // card of a blank phone until answered; `limited`, the notes folder on the shared
    // storage while Android no longer gives Sioul access to all files. Read again when
    // the page shows and when Sioul comes back from Android's settings.
    property var documents: ({ offer: false, limited: false })
    // Android's switch for "All files access" opened from the card: its answer read on return.
    property bool askingDocuments: false
    // The card's or the switch's sentence when it could not be done.
    property string documentsProblem: ""
    // The folder read and holding no note of any type, its path known: said under the list
    // (never while Android hides the notes other apps put there: `limited` says that instead).
    readonly property bool folderEmpty: page.notesText !== "" && !page.shown.missing && !page.searching && page.typed === "all" && page.shown.notes.length === 0 && page.shown.recent.length === 0 && (page.shown.groups || []).length === 0 && (folderNeeded.folder.path || "") !== "" && !page.documents.limited

    function readDocuments() {
        page.documents = typeof page.sioul.notesDocuments === "function" ? JSON.parse(page.sioul.notesDocuments()) : ({ offer: false, limited: false })
    }

    // The notes' place written by the settings' writer: read again once it is, or its problem said.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            if (key !== "notes_documents" && key !== "notes_documents.declined")
                return
            if (problem !== "")
                page.documentsProblem = problem
            page.readDocuments()
        }
    }

    // The card's yes: with Android's access, the notes to Documents/Notes; else Android asked first.
    function keepInDocuments() {
        page.documentsProblem = ""
        if (page.sioul.filesAccess()) {
            page.documentsProblem = page.sioul.setSetting("notes_documents", "true")
            page.readDocuments()
        } else {
            page.askingDocuments = true
            page.sioul.askFilesAccess()
        }
    }

    // The card's no, or Android's access refused: never offered again (Notes ▸ ⚙ keeps the choice).
    function keepInSioul() {
        page.documentsProblem = page.sioul.setSetting("notes_documents.declined", "true")
        page.readDocuments()
    }

    Connections {
        target: Qt.application

        function onStateChanged() {
            if (Application.state !== Qt.ApplicationActive)
                return
            if (page.askingDocuments) {
                page.askingDocuments = false
                if (page.sioul.filesAccess()) {
                    page.documentsProblem = page.sioul.setSetting("notes_documents", "true")
                } else {
                    page.keepInSioul()
                }
            }
            page.readDocuments()
        }
    }

    // The order and the type asked, before Rust's answer: two chosen in a row both count.
    property string askedShow: ""
    property string askedType: ""
    function setView(show, kind) {
        page.askedShow = show
        page.askedType = kind
        page.sioul.setNotesView(show, kind)
    }
    onNotesTextChanged: {
        if (page.showing === page.askedShow && page.typed === page.askedType) {
            page.askedShow = ""
            page.askedType = ""
        }
    }

    function takeShown() {
        if (page.visible)
            page.notesText = page.sioul.notes
    }

    Connections {
        target: page.sioul

        function onNotesChanged() {
            page.takeShown()
        }
    }
    onVisibleChanged: page.takeShown()
    Component.onCompleted: {
        page.takeShown()
        page.readDocuments()
    }
    property string path: ""
    property var note: null
    // A note being made on its card (card-unity step 10; creation design §2): its title a field,
    // made at Enter or when the card is left with a title, nothing made when it is left empty.
    property bool making: false
    property string typedTitle: ""
    // What « Lier à… » chose for it meanwhile: tied once it is made.
    property var heldTies: []
    // A note shows in the card's place: one open, or one being made.
    readonly property bool noteShown: page.note !== null || page.making
    // The note as read: its blocks, each { html, kind, end, picture, key } (`notesview::blocks_json`),
    // and the stamp of the text they were made from. Its file unchanged, the note is not read again.
    property var blocks: []
    property string shownStamp: ""
    // The whole note selected in the reading view (Ctrl+A): copying takes its Markdown text.
    property bool wholeSelected: false
    // The note open, as what new things are tied to.
    readonly property var source: page.note && page.path !== "" ? { uri: page.sioul.uriOf("note", page.path), kind: "note", key: page.path, title: page.note.title } : null
    property bool editing: false
    property bool dirty: false
    // A newer version of the note open came through the sharing while you typed in it: said, never put over your text.
    property bool newer: false
    // On a phone, the note open takes the page; Back keeps it (saved) and
    // closes it (main.qml).
    readonly property bool canGoBack: page.noteShown
    // The guide's section about what is open, for the window's bar's « ? » on a phone; the page's own while empty.
    readonly property string barManual: page.noteShown ? "notes#reading-and-writing" : ""
    // On a phone, the ⚙ in the window's bar (main.qml) while the folder is asked for in the
    // page's place (FolderNeeded.qml): the page's head, which holds it otherwise, is hidden then.
    readonly property bool barSettings: page.window.compact === true && folderNeeded.shown
    // The page's ⚙, open at one of its settings ("case_store", the notes folder, from a
    // link by key: SettingDoor.qml, the sharing's line), or closed; with no folder too
    // (its panel floats over the window, the head hidden or not).
    function openSettings(open, key) {
        notesSettings.show(open)
        if (open && key)
            Qt.callLater(() => notesSettings.scrollTo(key))
    }

    function back() {
        // Left while being made: made when a title was typed, else nothing; the card closes.
        if (page.making) {
            page.leaveMaking()
            return
        }
        page.open("")
    }
    // A picture, a PDF, a sound: read or played, never edited here; an office document ("document"): named, opened elsewhere.
    readonly property string kind: page.note ? page.note.kind : "text"
    // The folders (FolderTree.qml) and their one dialog.
    readonly property alias tree: notesTree
    readonly property alias folderAsk: folderAsk
    property string query: ""
    // A memo just recorded, opened once the notes are read again.
    property string pending: ""
    // A path of the open note once the folder or the note moves (`moveInNotes`, on its own thread).
    property string movedTo: ""
    // Whether a note shows under the tree's line chosen: in the folder or below it.
    function underChosen(note) {
        const at = notesTree.selected
        return at === "" || (at === "/none" ? note.folder === "" : note.folder === at || note.folder.startsWith(at + "/"))
    }
    // What the list shows, of the tree's line chosen: what was found (by name, then
    // by text), the notes by title, or one list under quiet headings (last changed or
    // created). « Changed lately » is its own short list; a search from it looks everywhere.
    readonly property var rows: {
        const at = notesTree.selected
        const lately = at === "/recent"
        const note = n => ({ type: "note", note: n, showPath: n.folder !== at })
        if (page.searching)
            return page.shown.notes.filter(n => lately || page.underChosen(n)).map(note)
        if (lately)
            return page.shown.recent.map(note)
        if (page.showing === "folder")
            return page.shown.notes.filter(page.underChosen).map(note)
        let dated = []
        for (const group of page.shown.groups || []) {
            const notes = group.notes.filter(page.underChosen)
            if (notes.length > 0)
                dated = dated.concat([{ type: "heading", title: page.whenWords(group.when), path: group.when }], notes.map(note))
        }
        return dated
    }

    // A dated list's heading: "today", "week"… in words; a year as it is.
    function whenWords(when) {
        switch (when) {
        case "after":
            return page.sioul.text("note-when-after")
        case "today":
            return page.sioul.text("note-when-today")
        case "week":
            return page.sioul.text("note-when-week")
        case "month":
            return page.sioul.text("note-when-month")
        case "year":
            return page.sioul.text("note-when-year")
        case "unknown":
            return page.sioul.text("note-when-unknown")
        default:
            return when
        }
    }

    // An act of the tree (FolderTree.qml): a new folder, a rename or a move asked in the
    // one dialog; an empty folder deleted at once, one that holds something said.
    function folderAct(act, path) {
        if (act === "make")
            folderAsk.ask("make", "", path)
        else if (act === "delete")
            page.askDelete(path)
        else
            folderAsk.ask(act, path, act === "move" && path.indexOf("/") > 0 ? path.slice(0, path.lastIndexOf("/")) : "")
    }
    // A folder or a note put into another folder ("" for the first level); the note open
    // and the folder chosen follow it to its new place.
    function moveInto(path, into, folder) {
        const to = (into === "" ? "" : into + "/") + path.split("/").pop()
        if (to === path || !page.savedUnder(path))
            return
        page.follows(path, to)
        page.sioul.moveInNotes(path, into, folder)
    }
    // What is open or chosen, its path beginning as `from`, found at `to` once the list is read again.
    function follows(from, to) {
        const there = path => path === from || path.startsWith(from + "/") ? to + path.slice(from.length) : ""
        page.movedTo = there(page.path)
        notesTree.goWith(from, to)
    }

    // Whether it is open: a note whose words could not be saved stays open, the line under the page
    // says why.
    function open(path): bool {
        if (!page.saved()) {
            page.stuckFor = { path: path }
            return false
        }
        page.stuckFor = null
        // Opened now: not once more at the next reading.
        if (path === page.pending)
            page.pending = ""
        // Another note opened while one is being made: that one made first if it has a title.
        if (page.making)
            page.leaveMaking()
        page.path = path
        page.editing = false
        page.wholeSelected = false
        page.reload()
        return true
    }

    // What was to open ({path}) when the words of this note were refused: « Leave without saving »
    // shows, else a folder that is full or sealed would lock the note in. Null once they are saved.
    property var stuckFor: null
    onDirtyChanged: {
        if (!page.dirty)
            page.stuckFor = null
    }
    // The words typed given up, asked by its button alone.
    function leaveUnsaved() {
        const path = page.stuckFor !== null ? page.stuckFor.path : ""
        // Read again, even where its own file did not change.
        page.shownStamp = ""
        page.dirty = false
        page.pending = ""
        page.open(path)
    }

    // A note opened at one of its headings ("#Money" in a link): its words,
    // case aside, or as a web page writes them ("#money-first"); none found,
    // the note opens at its top.
    function openAt(path, anchor) {
        const same = page.note !== null && path === page.path
        if (!page.open(path) || anchor === "")
            return
        // At a line of its file (":12", from 0), to write there: a list card's double tap
        // on the phone's home screen (homecard.rs). No heading is named so.
        const line = /^:(\d+)$/.exec(anchor)
        if (line !== null) {
            if (page.note !== null && page.kind === "text") {
                page.editing = true
                page.wanted = { heading: { line: Number(line[1]) + 1 } }
            }
            return
        }
        // Its text drawn already, else once the window has laid it out.
        if (same)
            page.goToAnchor(anchor)
        else
            page.wanted = { anchor: anchor }
    }

    // A heading asked for while its note opens ({ anchor }), or chosen in the
    // fold that closes ({ heading }): gone to once the window has laid the
    // note out anew, after Qt's polish and before the frame is drawn.
    property var wanted: null

    Connections {
        target: page.wanted !== null ? page.Window.window : null
        ignoreUnknownSignals: true

        function onAfterAnimating() {
            const wanted = page.wanted
            page.wanted = null
            if (wanted.heading)
                page.goToHeading(wanted.heading)
            else
                page.goToAnchor(wanted.anchor)
        }
    }

    function goToAnchor(anchor) {
        const slug = words => words.toLowerCase().trim().replace(/\s+/g, "-").replace(/[^\p{L}\p{N}_-]/gu, "")
        const found = page.outline.find(h => h.text.toLowerCase() === anchor.toLowerCase()) || page.outline.find(h => slug(h.text) === slug(anchor))
        if (found)
            page.goToHeading(found)
    }

    // The note's headings: as read, from Rust with the note; while it is
    // edited, from its text after a pause in typing (`outlinePause`).
    property var editedOutline: []
    readonly property var outline: page.note === null || page.kind !== "text" ? [] : page.editing ? page.editedOutline : (page.note.outline || [])
    // Shown only for two headings or more.
    readonly property bool outlined: page.outline.length >= 2
    // The editor holds the note's text only while it is edited: read, no item holds the whole text.
    onEditingChanged: {
        page.wholeSelected = false
        page.editedOutline = page.editing && page.note ? page.note.outline || [] : []
        editor.show(page.editing && page.note ? page.note.text : "")
    }

    // The block at the top of the reading view, and the heading of the
    // outline it is under (its line marked there): -1 before the first.
    readonly property int topBlock: readList.count > 0 ? readList.indexAt(1, readList.contentY + 1) : -1
    readonly property int readHeading: {
        if (page.editing || page.topBlock < 0)
            return -1
        let found = -1
        page.outline.forEach((h, i) => {
            if (h.block !== undefined && h.block <= page.topBlock)
                found = i
        })
        return found
    }

    // A heading of the outline pressed: its place in the note brought to the
    // top of the view. Read, its block (Rust says which: `notesview::place_headings`);
    // edited, the cursor goes to its line.
    function goToHeading(heading) {
        if (page.editing) {
            const text = editor.text
            let at = 0
            for (let line = 1; line < heading.line; ++line) {
                const next = text.indexOf("\n", at)
                if (next < 0)
                    break
                at = next + 1
            }
            editor.cursorPosition = at
            // A phone's keyboard opens only on a tap in the text.
            if (!page.window.compact)
                editor.forceActiveFocus()
            page.scrollTo(editView, editor.positionToRectangle(at).y)
            return
        }
        // The note just read: its blocks given to the list first.
        if (readPlace.rows !== page.blocks)
            readPlace.apply()
        // Moved on purpose: the place noted before is not put back over it.
        readPlace.leave()
        if (!heading.drawn || heading.block === undefined || heading.block < 0 || heading.block >= readList.count)
            readList.positionViewAtBeginning()
        else
            readList.positionViewAtIndex(heading.block, ListView.Beginning)
    }

    // A note's view scrolled so that `y` of its text is at its top, as far as it goes.
    function scrollTo(view, y) {
        const flick = view.contentItem
        flick.contentY = Math.max(0, Math.min(y, flick.contentHeight - flick.height))
    }

    // The space under block `index` of the note as read: the one Qt's rich
    // text leaves between two blocks of one document, the larger of the
    // margins that meet, as `Theme.spaced` sets them (docs/looks.md, "Long
    // text"). Above: a heading's own (Qt's: 18, 16, 14, 12, 12 pixels for h1
    // to h5), none for anything else: a paragraph, a list, a quote, code, a
    // rule, h6; none at all before a table, which takes no margin above it.
    // Under: for a list's end, none when its next item follows, else a
    // paragraph's; none for a rule, h6 or a table; a heading's own (12; h5,
    // 4); else a paragraph's
    // (`Theme.paragraphGap`). None under the last. `kind` and `end`: the
    // elements a block's first and last lines are drawn in
    // (`compose::Block`). Measured with Qt 6.11 on 11 December 2026;
    // tst_notesblocks.qml holds it to the whole note's layout.
    function gapBelow(index) {
        const next = readPlace.rows[index + 1]
        if (next === undefined || next.kind === "table")
            return 0
        const above = ({ "h1": 18, "h2": 16, "h3": 14, "h4": 12, "h5": 12 })[next.kind] || 0
        const end = readPlace.rows[index].end
        // A list's end: none when its next item follows (`blockText` takes its margin
        // away), a paragraph's when the list ends there.
        const listEnd = ["li", "ul", "ol"].indexOf(end) >= 0
        const under = listEnd ? (next.kind.indexOf("li") === 0 ? 0 : page.theme.paragraphGap) : ["hr", "h6", "table"].indexOf(end) >= 0 ? 0 : ({ "h1": 12, "h2": 12, "h3": 12, "h4": 12, "h5": 4 })[end] || page.theme.paragraphGap
        return Math.max(above, under)
    }

    // A block's rich text as drawn: links in the theme's colour (rich text
    // would draw them pure blue), lines spaced, pictures no wider than `room`
    // (only a block holding one reads the width). An item with another of its
    // list after it (`more`) has no space under its list: Qt gives that space
    // to a list's last item, before a list nested in it.
    function blockText(block, more, room) {
        // The checklist's boxes in the words' colour, without a line under them; links in the theme's.
        const html = (block.picture ? page.fitted(block.html, room) : block.html).replace(/<a href="sioul-check:/g, '<a style="text-decoration:none; color:' + page.theme.text + '" href="sioul-check:').replace(/<a href=/g, '<a style="color:' + page.theme.accent + '" href=')
        return page.theme.spaced(more ? "<style>ul, ol { margin-bottom: 0px; }</style>" + html : html)
    }

    // Whether block `index` is an item of a list, another item of it under it.
    function itemFollowed(index) {
        const next = readPlace.rows[index + 1]
        return next !== undefined && next.kind.startsWith("li")
    }

    // A key pressed in the reading view: Ctrl+A selects the whole note, then
    // copying puts its Markdown text on the clipboard; anything else leaves
    // the selection to the block (a selection made with the mouse stays in one).
    function readingKey(event) {
        if (event.matches(StandardKey.SelectAll)) {
            page.wholeSelected = true
            // The keys go to the list itself: the block clicked may be scrolled far away, and leave.
            readList.forceActiveFocus()
            event.accepted = true
        } else if (page.wholeSelected && event.matches(StandardKey.Copy)) {
            if (page.note)
                page.sioul.copyText(page.note.text)
            event.accepted = true
        } else if (page.wholeSelected && event.key !== Qt.Key_Control && event.key !== Qt.Key_Shift && event.key !== Qt.Key_Meta && event.key !== Qt.Key_Alt)
            page.wholeSelected = false
    }

    // Pictures in a note: never wider than the column, their line not spaced.
    function fitted(html, room) {
        return html.replace(/<img src="([^"]*)" width="(\d+)"(?: height="(\d+)")?>/g, (all, src, width, height) => {
            const shown = Math.max(40, Math.min(Number(width), Math.floor(room)))
            const tall = height ? ' height="' + Math.round(Number(height) * shown / Number(width)) + '"' : ""
            return '<p style="line-height: 100%"><img src="' + src + '" width="' + shown + '"' + tall + '></p>'
        })
    }

    // A folder of the tree chosen, for the window's images.
    function unfold(path) {
        notesTree.choose(path)
    }

    // The list scrolled down by `pixels` (for the window's images).
    function scrollList(pixels) {
        list.contentY = list.contentY + pixels
    }

    // Words searched, as if typed and left a moment, for the window's images.
    function grabSearch(words) {
        notesHead.searchText = words
        page.query = words
        page.sioul.searchNotes(words)
        page.sioul.searchNoteTexts()
    }

    // The outline's fold opened, where the note shows it (a phone), for the window's images.
    function grabOutline() {
        if (page.narrow)
            outlineFold.open = true
    }

    // Words typed at the end of the note being edited, for the window's images.
    function typeAtEnd(words) {
        editor.insert(editor.length, words)
    }

    // A new note on its card, where a note shows (no popup, as every data object: card-unity
    // step 10): its title a field with the caret in it, « Lier à… » holding ties, made at Enter.
    function startNew() {
        // A note being made already: made first when it has a title, as every way of leaving it (R97-9).
        if (!page.saved())
            return
        if (page.making)
            page.leaveMaking()
        page.path = ""
        page.note = null
        page.blocks = []
        page.shownStamp = ""
        page.editing = false
        page.typedTitle = ""
        page.heldTies = []
        page.making = true
        Qt.callLater(() => {
            if (page.making)
                noteFrame.writeTitle()
        })
    }

    function stopMaking() {
        page.making = false
        page.typedTitle = ""
        page.heldTies = []
    }

    // The card being made left (✕, Back, another note): made when a title was typed, not opened.
    function leaveMaking() {
        // Its make asked already (Enter), its answer awaited: the card goes, the note is not opened.
        if (page.makingAsked !== "") {
            const asked = Object.assign({}, page.noteAsked)
            if (asked[page.makingAsked])
                asked[page.makingAsked] = Object.assign({}, asked[page.makingAsked], { openIt: false })
            page.noteAsked = asked
            page.makingAsked = ""
            page.stopMaking()
            return
        }
        const typed = noteFrame.titleEditing ? noteFrame.titleTyping : page.typedTitle
        page.typedTitle = typed.trim()
        if (page.typedTitle !== "")
            page.makeNote(false)
        else
            page.stopMaking()
    }

    // The note made from its card: in the folder chosen, else where new notes go (the page's ⚙),
    // tied to what « Lier à… » held; at Enter (`openIt`) opened to be written in. Made off the
    // window's thread (`makeNote`), answered by `noteMade` with its token: opened then, never
    // before; a stand-in without it, through the old doors at once.
    property int noteAsks: 0
    // By token: what each make asked, {openIt, title, held}: kept to give the card back when it fails.
    property var noteAsked: ({})
    // A make asked by Enter, the card kept open until its answer (""): pressed once.
    property string makingAsked: ""

    function makeNote(openIt) {
        const title = page.typedTitle.trim()
        if (!page.making || title === "" || page.makingAsked !== "")
            return
        const at = notesTree.selected
        const held = page.heldTies.slice()
        const ties = held.map(t => t.uri)
        const inFolder = !(at === "" || at.startsWith("/"))
        const asking = { openIt: openIt === true, title: title, held: held }
        // Left (✕, Back, another note): the card goes at once. At Enter it stays until the note
        // is made, so that a make that fails keeps its title and its ties (review 97 R97-9).
        if (!asking.openIt)
            page.stopMaking()
        if (typeof page.sioul.makeNote === "function") {
            page.noteAsks += 1
            const token = "note-" + page.noteAsks
            const asked = Object.assign({}, page.noteAsked)
            asked[token] = asking
            page.noteAsked = asked
            if (asking.openIt)
                page.makingAsked = token
            page.sioul.makeNote(token, inFolder ? at : "", title, JSON.stringify(ties))
            return
        }
        const made = inFolder ? page.sioul.createNoteIn(at, title) : page.sioul.createNote(title, JSON.stringify(ties))
        if (made !== "" && inFolder)
            for (const uri of ties)
                page.sioul.linkThings(page.sioul.uriOf("note", made), uri)
        page.noteIsMade(made, asking)
    }

    // A note made: opened to be written in when it was asked so. Not made (Rust says why): the
    // card asked at Enter is still there with its title and ties; one left is given back, with
    // them, when nothing else shows in its place.
    function noteIsMade(path, asking) {
        if (path === "") {
            if (!asking.openIt && !page.noteShown) {
                page.making = true
                page.typedTitle = asking.title
                page.heldTies = asking.held
                Qt.callLater(() => {
                    if (page.making)
                        noteFrame.writeTitle()
                })
            }
            return
        }
        if (!asking.openIt)
            return
        page.stopMaking()
        if (page.open(path))
            page.editing = true
    }

    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onNoteMade(token, path) {
            if (!(token in page.noteAsked))
                return
            const asking = page.noteAsked[token]
            const asked = Object.assign({}, page.noteAsked)
            delete asked[token]
            page.noteAsked = asked
            if (page.makingAsked === token)
                page.makingAsked = ""
            page.noteIsMade(path, asking)
        }
    }

    // A thing chosen by « Lier à… » on a note not made yet: held once, tied when it is made.
    function holdTie(item) {
        if (!page.making || !item || !item.uri || page.heldTies.some(t => t.uri === item.uri))
            return
        page.heldTies = page.heldTies.concat([{ uri: item.uri, title: item.title || "", kind: item.kind || "" }])
    }

    // « Un mémo vocal » (NewMenu.qml), from any page: the recording starts at once.
    function startMemo() {
        if (!memo.item)
            memo.active = true
    }

    // The memo recording, stopped: kept, and opened as a note (as its line's Stop does).
    function stopMemo() {
        if (memo.item && memo.item.started)
            memo.item.stop()
        else if (memo.item)
            memo.active = false
    }

    // A memo records (the rail's Notes line carries a warm dot while it does, on every page).
    readonly property bool recording: memo.item !== null
    readonly property int recordingSeconds: memo.item ? memo.item.seconds : 0

    // Let go after a while unseen (PageKeeper.qml): never while a memo records, a note is being
    // made or its text holds words not yet saved, a note asked made waits for its answer (one
    // that fails is given back with its title), or a folder to delete waits to learn what it
    // holds, or a sound note is playing. Made again, it gives back what it showed, held in the
    // keeper's memory (never written): its search words, the note that was open, at its place
    // and in the editor if it was, and the place in the list of notes.
    readonly property bool keepMade: page.recording || page.dirty || page.making || Object.keys(page.noteAsked).length > 0 || page.deleteAsked !== null || page.soundPlaying
    readonly property bool soundPlaying: soundLoader.item !== null && soundLoader.item.playing === true
    // Its typed words are its own to keep (PageKeeper.qml's `typedKept`): a note's text is saved
    // or keeps the page (`dirty`), a note being made keeps it (`making`), its search words are
    // given back (`keptState`); only a note's title being changed in its card, not yet written,
    // holds the page by its words. So Notes is let go after an edit once the edit is saved.
    function typedKept() {
        return !(noteFrame.titleEditing && noteFrame.titleTyping.trim() !== noteFrame.title)
    }
    function keptState() {
        const open = page.note !== null && page.path !== ""
        return { path: open ? page.path : "", editing: open && page.editing, reading: open ? readScroll.place() : 0, query: page.query, list: listScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        if ((state.query || "") !== page.query)
            page.searchFor(state.query || "")
        if (state.path) {
            if (!page.open(state.path))
                return
            if (state.editing)
                page.editing = true
            else
                readScroll.restore(state.reading)
        }
        listScroll.restore(state.list)
    }
    // The places in the list of notes and in the note read, given back as above.
    KeptScroll {
        id: listScroll

        sioul: page.sioul
        writes: false
        view: list
    }
    KeptScroll {
        id: readScroll

        sioul: page.sioul
        writes: false
        view: readList
    }
    // Words searched, as typed and left a moment: the notes' names at once, their texts next.
    function searchFor(words) {
        notesHead.searchText = words
        page.query = words
        page.sioul.searchNotes(words)
        textPause.restart()
    }

    function openFirst() {
        const groups = page.shown.groups || []
        const first = page.shown.recent.length > 0 ? page.shown.recent[0] : groups.length > 0 ? groups[0].notes[0] : null
        if (first)
            page.open(first.path)
    }

    // The note open read again, only when its own file changed (its stamp): a
    // change elsewhere in the folder, a tie made, the plan made again set
    // nothing, and the view stays where it is. Changed, its blocks go to the
    // list, which keeps the block at its top (`readPlace`); the editor, while
    // nothing is typed in it, takes the new text.
    function reload() {
        page.dirty = false
        page.newer = false
        if (page.path !== "" && page.note !== null && page.note.path === page.path && page.shownStamp !== "" && page.sioul.noteStamp(page.path) === page.shownStamp)
            return
        let text = page.path === "" ? "" : page.sioul.note(page.path)
        // Moved with its folder, or by itself: read where it is now.
        if (text === "" && page.movedTo !== "") {
            page.path = page.movedTo
            text = page.sioul.note(page.path)
        }
        if (page.path === page.movedTo)
            page.movedTo = ""
        const note = text === "" ? null : JSON.parse(text)
        page.wholeSelected = false
        page.note = note
        page.shownStamp = note !== null && note.stamp ? note.stamp : ""
        page.blocks = note !== null && note.blocks ? note.blocks : []
        if (page.editing && note !== null && editor.written() !== note.text)
            editor.show(note.text)
    }

    // The writing finished (« Lire », Ctrl+Enter in the editor): saved, then read again where the
    // reading view was; a text that could not be saved stays in the editor.
    function finishWriting() {
        if (!page.saved())
            return
        page.editing = false
        page.reload()
    }

    // What is typed in the note open, saved before anything else takes its place, trashes, renames or
    // moves it; false when it could not be: the words stay in the editor.
    function saved(): bool {
        if (page.editing)
            Qt.inputMethod.commit()
        if (page.dirty)
            page.save()
        return !page.dirty
    }

    // The same for the note or the folder at `path`, when the note open is it or is in it.
    function savedUnder(path): bool {
        return page.path === "" || !(page.path === path || page.path.startsWith(path + "/")) || page.saved()
    }

    function save() {
        if (!page.note || !page.dirty)
            return
        const saved = JSON.parse(page.sioul.saveNote(page.path, editor.written(), page.note.stamp || ""))
        if (saved.problem !== "") {
            page.sioul.status = saved.problem
            return
        }
        page.dirty = false
        page.newer = false
        page.note.stamp = saved.stamp
        // Changed elsewhere meanwhile: this version went beside it, and is the one open.
        if (saved.path !== page.path) {
            page.path = saved.path
            page.sioul.status = saved.kept
        }
    }

    // A box of the note's checklist, tapped while it is read (`sioul-check:<line>`,
    // compose::note_blocks): ticked or unticked in its file, one character
    // (work::tick_note), said with Undo. The file changed since it was shown
    // (another app, another device): nothing written, said, the note read again.
    function tick(line, state) {
        if (!page.note || page.editing)
            return
        const answer = JSON.parse(page.sioul.tickNote(page.path, line, state, page.note.stamp || ""))
        if (answer.problem !== "") {
            page.sioul.status = answer.problem
            page.shownStamp = ""
        }
        page.reload()
    }

    // "../plan.md#october" from "admin/letters.md" → "plan.md".
    function resolve(href) {
        let target = href.split("#")[0]
        // "100%.md" is no percent-encoding: kept as written rather than thrown on.
        try {
            target = decodeURIComponent(target)
        } catch (malformed) {}
        const parts = page.path.split("/").slice(0, -1).concat(target.split("/"))
        const out = []
        for (const part of parts) {
            if (part === "" || part === ".")
                continue
            if (part === "..")
                out.pop()
            else
                out.push(part)
        }
        return out.join("/")
    }

    // The note open kept for Back, before a link leaves it (LinkTrail.qml).
    function linkLeaves() {
        if (typeof page.window.linkLeaves === "function")
            page.window.linkLeaves("")
    }
    // A link of the note: another note, something of Sioul, a file of the notes
    // folder by its place from this note, or a page elsewhere. Elsewhere is web
    // pages, addresses, numbers and this computer's own files only: a link in a
    // note made from a mail must not reach a shared folder (file://server/…,
    // smb:) nor start a program through one of the system's protocols.
    function follow(href) {
        const decoded = words => {
            try {
                return decodeURIComponent(words)
            } catch (malformed) {
                return words
            }
        }
        // A box of its checklist: ticked at once, nothing opened.
        if (/^sioul-check:\d+$/.test(href)) {
            page.tick(Number(href.slice("sioul-check:".length)), "toggle")
            return
        }
        // A heading of this note, or of another (`[[plan#Money]]`): the note opens there.
        if (href.startsWith("#")) {
            page.goToAnchor(decoded(href.slice(1)))
            return
        }
        if (href.startsWith("sioul:note/")) {
            const [path, anchor] = href.slice(11).split("#")
            page.linkLeaves()
            page.openAt(decoded(path), decoded(anchor || ""))
            return
        }
        if (href.startsWith("sioul:") || href.startsWith("mid:")) {
            // However it is spelled ("mid:<…>", bare, encoded): one of the note's ties, or the thing itself, as Rust finds it.
            const found = JSON.parse(page.sioul.linkTarget(page.source ? page.source.uri : "", href) || "null")
            page.window.openThing(found || { uri: href, kind: href.startsWith("mid:") ? "mail" : href.split(":")[1].split("/")[0], key: "" })
            return
        }
        const scheme = /^([a-z][a-z0-9+.-]*):/i.exec(href)
        if (scheme === null && /^www\./i.test(href)) {
            page.window.openOutside(href)
            return
        }
        if (scheme === null) {
            // Another note, a picture, a PDF, a sound: shown here when the notes folder has it.
            const path = page.resolve(href)
            const mark = href.indexOf("#")
            if (path !== "" && page.sioul.note(path) !== "") {
                page.linkLeaves()
                page.openAt(path, mark < 0 ? "" : decoded(href.slice(mark + 1)))
            } else
                page.sioul.status = page.sioul.textWith("note-link-not-found", "path", path)
            return
        }
        const kind = scheme[1].toLowerCase()
        // A program, a script or an installer is not started from a note: its folder opens instead.
        if (kind === "file" && href.toLowerCase().startsWith("file:///") && page.sioul.isProgram(href)) {
            Qt.openUrlExternally(href.slice(0, href.lastIndexOf("/") + 1))
            page.sioul.status = page.sioul.text("link-program")
        } else if (["http", "https", "mailto", "tel", "sms", "geo"].indexOf(kind) >= 0 || (kind === "file" && href.toLowerCase().startsWith("file:///")))
            page.window.openOutside(href)
        else
            page.sioul.status = page.sioul.textWith("note-link-kept", "url", href)
    }

    Shortcut {
        sequence: "Ctrl+S"
        enabled: page.visible && page.editing
        onActivated: page.save()
    }

    Connections {
        target: page.sioul
        function onNotesChanged() {
            if (page.pending !== "") {
                const pending = page.pending
                // Refused (the words of the note open could not be saved): kept for the next reading.
                if (page.open(pending))
                    page.pending = ""
            } else if (!page.dirty && page.path !== "")
                page.reload()
        }
        // A note changed on another device, come through the sharing: the list
        // and the note open read again, as Health, Papers and Time do; never
        // over what you are typing: that note stays as you have it, and a
        // line says a newer version came (saving then puts yours beside it).
        function onSharedIn(stores) {
            if (stores.indexOf("files/notes/") < 0)
                return
            page.takeShown()
            if (page.path === "" || page.note === null)
                return
            if (!page.dirty) {
                page.reload()
                return
            }
            const stamp = page.sioul.noteStamp(page.path)
            if (stamp === "" || stamp !== page.note.stamp)
                page.newer = true
        }
    }

    // The note open written by another program or another of Sioul's writers
    // (an agent, an editor, a rule): read again, whatever the list shows
    // (`items_changed`; `[]` for every note); never over what you are typing:
    // a line says a newer version came.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onItemsChanged(kind, keys) {
            if (kind !== "notes" || page.path === "" || page.note === null)
                return
            const named = JSON.parse(keys || "[]")
            if (named.length > 0 && named.indexOf(page.path) < 0)
                return
            if (!page.dirty) {
                page.reload()
                return
            }
            const stamp = page.sioul.noteStamp(page.path)
            if (stamp === "" || stamp !== page.note.stamp)
                page.newer = true
        }
    }

    // An audio memo: recorded while this is loaded, the microphone closed otherwise.
    Loader {
        id: memo

        active: false
        sourceComponent: MemoRecorder {
            location: page.sioul.memoUrl()
            onFinished: url => {
                page.pending = page.sioul.memoRecorded(url)
                memo.active = false
            }
            // Qt's own words, in English, after a sentence in yours; no notes folder said as such.
            onFailed: problem => {
                page.sioul.status = problem === "" ? page.sioul.text("note-no-store") : page.sioul.textWith("note-memo-failed", "why", problem)
                memo.active = false
            }
            // The system keeps the microphone closed to Sioul: said, with where it opens.
            onRefused: {
                page.sioul.status = page.sioul.text("note-memo-no-microphone")
                memo.active = false
            }
        }
    }

    // No notes folder on this device, or one that does not read: asked for in
    // the page's place (FolderNeeded.qml), never an empty list; the page's ⚙
    // beside its title on a computer, in the window's bar on a phone (`barSettings`).
    FolderNeeded {
        id: folderNeeded

        objectName: "folderNeeded"
        anchors.fill: parent
        sioul: page.sioul
        theme: page.theme
        title: page.sioul.text("ui-notes")
        settingsHere: page.window.compact !== true
        onChosen: page.sioul.searchNotes(page.query)
        onSettingsWanted: page.openSettings(true, "")
    }

    // The room of the columns, and whether the three fit: 160 points for the folders, 280 for the
    // list and 480 for the note (question 19); else the folders are in the head's drop-down.
    readonly property real room: page.width - 2 * page.theme.gap
    // On a phone the window's bar says where you are and opens the folders as a sheet
    // (main.qml; gui-redesign mockup 18): the tree's drop-down, its own button not drawn.
    readonly property var barTree: page.window.compact === true ? treeDrop : null
    readonly property var barWhere: ({ title: notesTree.chosenRow.title, icon: notesTree.chosenRow.icon || "folder-symbolic", colour: "" })
    function openTreeSheet() {
        treeDrop.unfold()
    }
    readonly property bool treeFits: page.window.compact !== true && page.room - 2 * page.theme.gap >= 160 + 280 + 480
    readonly property real treeWidth: !page.treeFits ? 0 : Math.min(notesTreeEdge.columnWidth, page.room - 2 * page.theme.gap - 280 - 480)
    readonly property real listWidth: Math.max(280, Math.min(notesListEdge.columnWidth, page.room - page.treeWidth - (page.treeFits ? 2 : 1) * page.theme.gap - 480))

    readonly property real noteWidth: page.window.compact === true ? page.room : page.room - page.listWidth - page.theme.gap - (page.treeFits ? page.treeWidth + page.theme.gap : 0)

    // The folders: in their column, or in the head's drop-down.
    FolderTree {
        id: notesTree

        objectName: "notesTree"
        parent: page.treeFits ? treeSlot : treeDrop.room
        anchors.fill: parent
        sioul: page.sioul
        theme: page.theme
        all: page.sioul.text("note-all")
        allIcon: "view-pim-notes"
        // « Sans dossier » once a folder exists: before, it would repeat « Toutes les notes ».
        virtuals: [{ path: "/recent", label: page.sioul.text("note-recent"), icon: "document-open-recent" }].concat((page.shown.folders || []).length > 0 ? [{ path: "/none", label: page.sioul.text("tree-no-folder"), icon: "view-list-text", takes: true }] : [])
        folders: page.shown.folders || []
        keptAs: "notes-folder"
        ready: page.notesText !== "" && !page.shown.missing
        makes: page.notesText !== "" && !page.shown.missing
        onAsked: (act, path) => page.folderAct(act, path)
        onMoved: (path, into) => page.moveInto(path, into, true)
        takes: ["sioul-note"]
        onTook: (into, source) => page.moveInto(source.path, into === "/none" ? "" : into, false)
    }

    // The borders of the folders and of the list, which drag (CardEdge.qml), kept on this
    // device per size of the window.
    CardEdge {
        id: notesTreeEdge

        objectName: "treeEdge"
        visible: columns.visible && page.treeFits
        x: columns.x + page.treeWidth + columns.spacing / 2 - width / 2
        y: columns.y
        height: columns.height
        sioul: page.sioul
        theme: page.theme
        side: "right"
        lined: true
        keyBase: "pane-width.notes.tree"
        least: 160
        most: 400
        naturalWidth: 240
        areaWidth: page.width
        windowWidth: page.Window.window ? page.Window.window.width : page.width
        name: page.sioul.text("column-width")
        help: page.sioul.text("column-width-help")
    }
    CardEdge {
        id: notesListEdge

        objectName: "listEdge"
        visible: columns.visible && page.window.compact !== true
        x: columns.x + listColumn.x + listColumn.width + columns.spacing / 2 - width / 2
        y: columns.y
        height: columns.height
        sioul: page.sioul
        theme: page.theme
        side: "right"
        keyBase: "pane-width.notes.list"
        least: 280
        most: 640
        naturalWidth: 360
        areaWidth: page.width
        windowWidth: page.Window.window ? page.Window.window.width : page.width
        name: page.sioul.text("column-width")
        help: page.sioul.text("column-width-help")
    }

    // A note dragged onto a folder: its title at the pointer, let go once on the line under it.
    function followDrag(at) {
        noteGhost.x = at.x
        noteGhost.y = at.y
    }
    function dropNote() {
        if (!noteGhost.Drag.active)
            return
        // Tree lines made anew under a still pointer (a folded folder opened) learn of the drag first.
        noteGhost.x += 1
        noteGhost.x -= 1
        noteGhost.Drag.drop()
        noteGhost.Drag.active = false
    }
    Label {
        id: noteGhost

        property string path: ""

        objectName: "noteDragGhost"
        visible: noteGhost.Drag.active
        z: 10
        padding: 4
        textFormat: Text.PlainText
        elide: Text.ElideRight
        width: Math.min(implicitWidth, 240)
        color: page.theme.text
        background: Rectangle {
            radius: page.theme.radius
            color: page.theme.surface
            border.width: 1
            border.color: page.theme.accent
        }
        Drag.keys: ["sioul-note"]
        Drag.hotSpot.x: 8
        Drag.hotSpot.y: 8
    }

    RowLayout {
        id: columns

        visible: !folderNeeded.shown
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        Item {
            id: treeSlot

            visible: page.treeFits
            Layout.preferredWidth: page.treeWidth
            Layout.fillHeight: true
        }

        // The notes of the line chosen, under the one head.
        ColumnLayout {
            id: listColumn

            visible: !(page.window.compact && page.noteShown)
            Layout.fillHeight: true
            Layout.fillWidth: page.window.compact === true
            Layout.preferredWidth: page.window.compact === true ? -1 : page.listWidth
            Layout.minimumWidth: 0
            Layout.maximumWidth: page.window.compact === true ? Number.POSITIVE_INFINITY : page.listWidth
            spacing: 8

            // A blank phone's one offer: its notes in Documents, readable by other apps, once
            // Android gives Sioul access to all files. Answered once: never shown again.
            Pane {
                objectName: "notesDocumentsCard"
                visible: page.documents.offer === true
                Layout.fillWidth: true
                padding: 12
                background: Rectangle {
                    radius: 8
                    color: page.theme.surface
                    border.color: page.theme.line
                }

                ColumnLayout {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    spacing: 8

                    Label {
                        Layout.fillWidth: true
                        text: page.sioul.text("notes-documents-title")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.bold: true
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        Label {
                            Layout.fillWidth: true
                            text: page.sioul.text("notes-documents-what-short")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        ManualButton {
                            sioul: page.sioul
                            theme: page.theme
                            about: page.sioul.text("notes-documents-title")
                            notes: [{ text: page.sioul.text("notes-documents-what") }]
                        }
                    }
                    Label {
                        objectName: "notesDocumentsProblem"
                        visible: page.documentsProblem !== ""
                        Layout.fillWidth: true
                        text: page.documentsProblem
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.warm
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 8

                        Button {
                            objectName: "notesDocumentsYes"
                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                            text: page.sioul.text("notes-documents-yes")
                            onClicked: page.keepInDocuments()
                        }
                        Button {
                            objectName: "notesDocumentsNo"
                            flat: true
                            text: page.sioul.text("notes-documents-no")
                            onClicked: page.keepInSioul()
                        }
                    }
                }
            }

            // The one head (ViewHead.qml): Chercher, Type, the order, then ⋮ and ⚙. No « new »
            // button (« Nouveau » makes a written note or a voice memo); while a memo records,
            // the recording takes the tools' line's place, Stop holding the focus. The names
            // answer as you type; the texts after a pause (`textPause`). Narrow beside an open
            // note, or on a phone, the line folds to Chercher and « Filtres ».
            ViewHead {
                id: notesHead

                objectName: "notesHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "notes#in-short"
                manualAbout: page.sioul.text("ui-notes")
                tools: !page.shown.missing
                searchText: page.query
                filtersSet: page.typed !== "all" ? 1 : 0
                offersShowAll: page.typed !== "all"
                recording: page.recording
                recordingSeconds: page.recordingSeconds
                onSearched: words => {
                    page.query = words
                    page.sioul.searchNotes(words)
                    textPause.restart()
                }
                onShowAll: page.setView(page.askedShow || page.showing, "all")
                onNewAsked: page.window.showNewMenu(notesHead.toolsLine)
                onStopRecording: page.stopMemo()
                navigation: TreeDrop {
                    id: treeDrop

                    objectName: "notesTreeDrop"
                    sioul: page.sioul
                    theme: page.theme
                    tree: notesTree
                    folded: !page.treeFits
                    // On a phone the window's bar draws its button (`barTree`).
                    ownButton: page.window.compact !== true
                    // What Chercher, « Filtres » and ⋮ leave on the folded line.
                    most: Math.max(96, notesHead.width - 270)
                }
                settings: SettingsButton {
                    id: notesSettings

                    objectName: "notesSettings"
                    sioul: page.sioul
                    theme: page.theme
                    view: "notes"
                }
                sort: SortDrop {
                    objectName: "noteShow"
                    sioul: page.sioul
                    theme: page.theme
                    offersReverse: false
                    options: [{ id: "folder", text: page.sioul.text("note-show-title") }, { id: "changed", text: page.sioul.text("note-show-changed") }, { id: "created", text: page.sioul.text("note-show-created") }]
                    chosen: page.showing
                    onPicked: id => page.setView(id, page.askedType || page.typed)
                }

                FilterDrop {
                    objectName: "noteType"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "type"
                    name: page.sioul.text("view-filter-type")
                    // Checkboxes: several types ticked show the notes of any of them (22 December 2026);
                    // none, or every one, all of them ("all").
                    multi: true
                    options: [{ id: "text", text: page.sioul.text("note-type-text") }, { id: "sound", text: page.sioul.text("note-type-sound") }, { id: "pdf", text: page.sioul.text("note-type-pdf") }, { id: "other", text: page.sioul.text("note-type-other") }]
                    chosen: page.typed === "all" ? [] : page.typed.split(",")
                    usual: []
                    onPicked: ids => page.setView(page.askedShow || page.showing, ids.length === 0 || ids.length === 4 ? "all" : ids.join(","))
                }
            }
            Timer {
                id: textPause

                interval: 300
                onTriggered: page.sioul.searchNoteTexts()
            }
            // A note added, renamed, moved or deleted, the texts' answer
            // after the names': the list keeps its place (ListPlace.qml); a search, another
            // folder, order or type, from its top.
            ListPlace {
                id: listPlace

                view: list
                source: page.rows
                key: r => r.type === "note" ? "note|" + r.note.path : r.type + "|" + (r.path || "")
                scope: [page.shown.query, page.showing, page.typed, notesTree.selected]
            }
            ListView {
                id: list

                Layout.fillWidth: true
                Layout.fillHeight: true
                objectName: "noteList"
                clip: true
                spacing: 2
                ScrollBar.vertical: ScrollBar {}
                model: listPlace.rows

                // Under what was found: still looking in the texts, nothing found, and
                // that PDFs and sounds are found by their names; under a list of one
                // type, that it holds nothing; the folder not read yet (its first
                // reading, long for a large folder on a phone), or read and holding no
                // note, said with its path: never a bare empty list.
                footer: ColumnLayout {
                    width: list.width - 10
                    spacing: 4

                    Item {
                        implicitHeight: 4
                    }
                    Repeater {
                        model: [
                            { name: "noteLooking", shown: page.searching && page.shown.looking, words: page.sioul.text("note-search-looking") },
                            { name: "noteNoneFound", shown: page.searching && !page.shown.looking && page.shown.notes.length === 0, words: page.sioul.text("note-search-none") },
                            { name: "noteNamesOnly", shown: page.searching && page.shown.namesOnly, words: page.sioul.text("note-search-names-only") },
                            { name: "noteNoneOfType", shown: !page.searching && page.typed !== "all" && !page.rows.some(r => r.type === "note"), words: page.sioul.text("note-type-none") },
                            { name: "noteReading", shown: page.notesText === "", words: page.sioul.text("note-reading") },
                            { name: "noteFolderEmpty", shown: page.folderEmpty, words: page.sioul.textWith("note-folder-empty", "path", folderNeeded.folder.path || "") },
                            { name: "noteFolderLimited", shown: page.documents.limited === true, words: page.sioul.textWith("note-folder-limited", "path", folderNeeded.folder.path || "") }
                        ]

                        delegate: Label {
                            required property var modelData

                            objectName: modelData.name
                            visible: modelData.shown
                            Layout.fillWidth: true
                            leftPadding: 8
                            text: modelData.words
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 12
                            color: page.theme.muted
                        }
                    }
                    // Android's access taken back: one press to ask it again.
                    Button {
                        objectName: "noteFolderAllow"
                        visible: page.documents.limited === true
                        Layout.leftMargin: 8
                        text: page.sioul.text("note-folder-allow")
                        onClicked: page.sioul.askFilesAccess()
                    }
                }

                delegate: ItemDelegate {
                    id: row

                    required property var modelData
                    readonly property bool heading: row.modelData.type === "heading"

                    width: list.width - 10
                    enabled: !row.heading
                    // Its words for a screen reader, drawn as labels of their own (accessibility pass 1):
                    // a heading's title; a note's title, then its folder where the row shows it.
                    Accessible.name: row.heading ? row.modelData.title || ""
                        : [row.modelData.note.title || "", row.modelData.showPath ? row.modelData.note.folder || "" : ""].filter(t => t !== "").join(", ")
                    leftPadding: 8
                    highlighted: !row.heading && page.path === row.modelData.note.path
                    // A day's page of « La journée » opens there, among that day's lines (bullet journal phase 2).
                    onClicked: {
                        if (row.modelData.note.day && typeof page.window.showDayPage === "function")
                            page.window.showDayPage(row.modelData.note.day)
                        else
                            page.open(row.modelData.note.path)
                    }

                    // The Menu key: its menu, by the row.
                    Keys.onPressed: event => {
                        if (!row.heading && page.theme.menuKey(event, row))
                            noteMenu.now().show(row.modelData.note)
                    }
                    // On a touch screen, the menu comes at a long press; letting go then opens nothing.
                    onPressAndHold: {
                        if (row.heading || noteDrag.active)
                            return
                        row.Window.window.menuAt = row.mapToItem(null, row.pressX, row.pressY)
                        noteMenu.now().show(row.modelData.note)
                    }
                    TapHandler {
                        enabled: !row.heading
                        acceptedButtons: Qt.RightButton
                        // A touch has no buttons: on a touch screen, the row's long press.
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: noteMenu.now().show(row.modelData.note)
                    }
                    // Dragged onto a folder of the tree (FolderTree.qml's `takes`).
                    DragHandler {
                        id: noteDrag

                        objectName: "noteRowDrag"
                        enabled: !row.heading && page.treeFits
                        target: null
                        onActiveChanged: {
                            if (noteDrag.active) {
                                noteGhost.path = row.modelData.note.path
                                noteGhost.text = row.modelData.note.title
                                page.followDrag(row.mapToItem(page, noteDrag.centroid.position.x, noteDrag.centroid.position.y))
                                noteGhost.Drag.active = true
                            } else {
                                page.dropNote()
                            }
                        }
                        onCentroidChanged: {
                            if (noteDrag.active)
                                page.followDrag(row.mapToItem(page, noteDrag.centroid.position.x, noteDrag.centroid.position.y))
                        }
                    }

                    background: Rectangle {
                        color: !row.heading && (row.highlighted || row.hovered) ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                        border.color: row.visualFocus ? page.theme.focus : "transparent"
                    }
                    contentItem: RowLayout {
                        spacing: 6

                        Icon {
                            visible: !row.heading
                            iconName: ({ "image": "image-x-generic", "pdf": "application-pdf", "audio": "audio-x-generic", "document": "x-office-document" })[row.heading ? "" : row.modelData.note.kind] || "text-x-generic"
                            size: 16
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                Layout.fillWidth: true
                                text: row.heading ? row.modelData.title : row.modelData.note.title
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.weight: row.heading ? Font.DemiBold : Font.Normal
                                color: row.heading ? page.theme.muted : page.theme.text
                            }
                            // Where it is, in the list and in what was found.
                            Label {
                                visible: !row.heading && row.modelData.showPath && row.modelData.note.folder !== ""
                                Layout.fillWidth: true
                                text: row.heading ? "" : row.modelData.note.folder
                                textFormat: Text.PlainText
                                elide: Text.ElideMiddle
                                font.pixelSize: 11
                                color: page.theme.muted
                            }
                            // Found by its text: the line that holds the words, as written.
                            Label {
                                objectName: "noteFoundLine"
                                visible: text !== ""
                                Layout.fillWidth: true
                                // It wraps in the row's width: its own, unwrapped, asks for none.
                                Layout.preferredWidth: 0
                                text: row.heading ? "" : row.modelData.note.line || ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                                elide: Text.ElideRight
                                font.pixelSize: 12
                                color: page.theme.text
                            }
                        }
                    }
                }
            }
        }

        // The note; on a phone, only once one is open. The cards' one geometry (card-unity, 24 December
        // 2026): no box and no margin around it, as every card: it leaves the page's margin on its top,
        // right and bottom, and a phone's on its left too, where it stands alone; beside the list, the
        // row's gap stays between them, its line marking its edge. Its head and its text `pad` from each
        // side, its ✕ where every card's is, its links' bar edge to edge at its very bottom.
        // The note; on a phone, only once one is open. It stands on the cards' one frame (CardFrame.qml,
        // card-unity step 10): the bar with the type's mark « Note », what is done with it at its right
        // and ✕ last (none on a phone, where the window's « ‹ » closes it, saved, as Back does), the
        // line, its title at 19 points, whole and selectable, its path and tags under it; its text and
        // what is tied to it beside it or under it, each scrolling on its own (`scrolls: false`); the
        // links' bar edge to edge at its very bottom. No box and no margin around it, as every card:
        // it leaves the page's margin on its top, right and bottom, and a phone's on its left too,
        // where it stands alone; beside the list, the row's gap stays between them, its line marking
        // its edge.
        Item {
            id: notePanel

            readonly property int pad: page.theme.cardPadding

            objectName: "notePanel"
            visible: !page.window.compact || page.noteShown
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: 0
            Layout.topMargin: -page.theme.gap
            Layout.bottomMargin: -page.theme.gap
            Layout.rightMargin: -page.theme.gap
            Layout.leftMargin: page.window.compact ? -page.theme.gap : 0

            Rectangle {
                anchors.fill: parent
                color: page.theme.background
            }
            Rectangle {
                objectName: "cardLine"
                visible: !page.window.compact
                width: 1
                height: parent.height
                color: page.theme.line
            }
            Label {
                visible: !page.noteShown
                anchors.centerIn: parent
                text: page.sioul.text("note-none-open")
                color: page.theme.muted
            }

            // What the frame asks of the window's card place: the window, and its way back.
            QtObject {
                id: noteHost

                readonly property var window: page.window
                readonly property var previous: null

                function back() {
                    page.back()
                }
                function close() {
                    page.back()
                }
            }

            CardFrame {
                id: noteFrame

                objectName: "noteFrame"
                visible: page.noteShown
                // Its ground and its line on the left are the page's (above), as the window's card
                // place draws them; the frame draws none.
                anchors.fill: parent
                sioul: page.sioul
                theme: page.theme
                host: noteHost
                typeKind: "note"
                light: true
                pilled: true
                scrolls: false
                closeName: "noteClose"
                titleName: "noteTitle"
                lineName: "noteBarLine"
                title: page.making ? page.typedTitle : page.note ? page.note.title : ""
                toolSource: page.making ? null : page.source
                deletable: page.note !== null && !page.making
                onDeleteAsked: page.trashShown()
                // Being made: « Nouvelle note » on the bar, its title a field, « Lier à… » holding.
                making: page.making
                typeWord: page.making ? page.sioul.text("note-new") : ""
                titleWritable: page.making
                titlePlaceholder: page.making ? page.sioul.text("note-title") : ""
                heldCount: page.heldTies.length
                onTitleWritten: title => {
                    if (page.making)
                        page.typedTitle = title
                }
                onTitleCleared: {
                    if (page.making)
                        page.typedTitle = ""
                }
                onTitleAccepted: page.makeNote(true)
                onLinkAsked: notePicker.now().show({ uri: "" }, "")

                // Its actions at the bar's right, the last first: Save, Edit or Read, Open elsewhere.
                actions: [
                    Button {
                        visible: page.editing && !page.making
                        enabled: page.dirty
                        text: page.sioul.text("note-save")
                        highlighted: true
                        onClicked: page.save()
                    },
                    Button {
                        objectName: "noteEdit"
                        visible: page.kind === "text" && !page.making
                        text: page.editing ? page.sioul.text("note-read") : page.sioul.text("ui-edit")
                        icon.name: page.editing ? "view-hidden" : "document-edit"
                        icon.color: page.theme.text
                        // Back to reading once saved, where the reading view was; a text that
                        // could not be saved stays in the editor, the line under the page says why.
                        onClicked: {
                            if (!page.editing) {
                                page.editing = true
                                return
                            }
                            page.finishWriting()
                        }
                    },
                    // A picture, a PDF, a sound, an office document: also with the desktop's own application.
                    Button {
                        objectName: "noteOpenElsewhere"
                        visible: page.kind !== "text" && !page.making
                        flat: true
                        text: page.sioul.text("note-open-elsewhere")
                        icon.name: "document-open"
                        icon.color: page.theme.text
                        onClicked: Qt.openUrlExternally(page.note.url)
                    }
                ]

                // Its path: a long path loses its middle, never its file's name,
                // and never widens the panel.
                Label {
                    objectName: "notePath"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: page.note ? page.note.path : ""
                    textFormat: Text.PlainText
                    elide: Text.ElideMiddle
                    font.pixelSize: 12
                    color: page.theme.muted
                }
                // Its tags, each with its icon and colour if given (TagChip.qml,
                // docs/looks.md), wrapping rather than widening the panel.
                Loader {
                    active: page.note !== null && (page.note.tags || []).length > 0
                    visible: active
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0

                    sourceComponent: Component {
                        Flow {
                            objectName: "noteTags"
                            spacing: 6

                            Repeater {
                                model: page.note ? page.note.tags || [] : []

                                delegate: TagChip {
                                    required property string modelData

                                    theme: page.theme
                                    kind: "note"
                                    name: modelData
                                    prefix: "#"
                                    quiet: true
                                    pixelSize: 12
                                }
                            }
                        }
                    }
                }

                GridLayout {
                    objectName: "noteBody"
                    // Being made, the card is its title alone until the note exists.
                    visible: !page.making
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    columns: page.narrow ? 1 : 2
                    columnSpacing: page.theme.gap
                    rowSpacing: page.theme.gap

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 8

                        // On a phone and in a narrow window, the outline folds at the top of
                        // the note, closed until opened; a long one scrolls in a third of the
                        // page. A heading chosen there, it closes, as a menu does, and the
                        // note's text, given back its room, shows that heading.
                        Fold {
                            id: outlineFold

                            objectName: "outlineFold"
                            visible: page.outlined && page.narrow
                            Layout.fillWidth: true
                            theme: page.theme
                            title: page.sioul.text("note-outline")
                            titleSize: 14
                            framed: false

                            ScrollView {
                                Layout.fillWidth: true
                                Layout.maximumHeight: Math.round(page.height / 3)
                                implicitHeight: foldOutline.implicitHeight
                                contentWidth: availableWidth
                                clip: true

                                NoteOutline {
                                    id: foldOutline

                                    width: parent.width
                                    theme: page.theme
                                    note: page.path
                                    headings: page.narrow ? page.outline : []
                                    current: page.readHeading
                                    onChosen: heading => {
                                        outlineFold.open = false
                                        page.wanted = { heading: heading }
                                    }
                                }
                            }
                        }

                        // An office document: what Sioul does with it, in one line.
                        Label {
                            objectName: "noteFileSaid"
                            visible: page.kind === "document"
                            Layout.fillWidth: true
                            text: page.sioul.text("note-file-elsewhere")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        Item {
                            visible: page.kind === "document"
                            Layout.fillHeight: true
                        }

                        // A newer version came while you typed: said calmly, your text left as it is.
                        Label {
                            visible: page.newer && page.dirty
                            Layout.fillWidth: true
                            text: page.sioul.text("note-newer-came")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: page.theme.muted
                        }

                        // The words could not be saved, and another note was asked for.
                        RowLayout {
                            objectName: "noteStuck"
                            visible: page.stuckFor !== null && page.dirty
                            Layout.fillWidth: true
                            spacing: 8

                            Label {
                                Layout.fillWidth: true
                                text: page.sioul.text("note-not-saved")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 13
                                color: page.theme.text
                            }
                            Button {
                                objectName: "noteLeaveUnsaved"
                                text: page.sioul.text("note-leave-unsaved")
                                onClicked: page.leaveUnsaved()
                            }
                        }

                        // A picture, fitted to the page, at most its own size; read at
                        // the screen's width at most (a photo of 12 megapixels read
                        // whole held 48 MB), not again as the window is resized.
                        Flickable {
                            visible: page.kind === "image"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            contentWidth: picture.width
                            contentHeight: picture.height
                            ScrollBar.vertical: ScrollBar {}

                            Image {
                                id: picture

                                width: Math.min(parent.parent.width, picture.implicitWidth > 0 ? picture.implicitWidth : parent.parent.width)
                                sourceSize.width: Math.ceil(Screen.width * Screen.devicePixelRatio)
                                source: page.kind === "image" ? page.note.url : ""
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                            }
                        }
                        // A PDF form: filled in its own card, its copy saved beside it (docs/pdf-forms.md).
                        Button {
                            objectName: "noteFillForm"
                            visible: page.kind === "pdf" && !!page.window && typeof page.window.hasForm === "function" && page.window.hasForm(page.note.url || "")
                            flat: true
                            icon.name: "document-edit"
                            icon.color: page.theme.text
                            text: page.sioul.text("pdf-form-fill")
                            onClicked: page.window.fillForm(page.note.url)
                        }
                        Loader {
                            active: page.kind === "pdf"
                            visible: active
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            sourceComponent: PdfView {
                                source: page.note.url
                                sioul: page.sioul
                                theme: page.theme
                                window: page.window
                            }
                        }
                        Loader {
                            id: soundLoader

                            active: page.kind === "audio"
                            visible: active
                            Layout.fillWidth: true
                            sourceComponent: AudioPlayer {
                                source: page.note.url
                                sioul: page.sioul
                                theme: page.theme
                            }
                        }
                        Item {
                            visible: page.kind === "audio"
                            Layout.fillHeight: true
                        }

                        // The note's blocks given to the list: read again (its file changed),
                        // the block at the top stays where it was; another note, from its top.
                        ListPlace {
                            id: readPlace

                            view: readList
                            source: page.blocks
                            key: "key"
                            scope: page.path
                        }
                        // The note as read: a list of its blocks, only those in sight (and a
                        // little around) laid out, each delegate used again for the next
                        // block scrolled to. The whole note selected (Ctrl+A): its ground in
                        // the selection's colour.
                        ScrollView {
                            id: readView

                            objectName: "noteReadView"
                            visible: !page.editing && page.kind === "text"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            background: Rectangle {
                                color: page.wholeSelected ? Qt.alpha(page.theme.selection, 0.3) : "transparent"
                                radius: page.theme.radius
                            }

                            ListView {
                                id: readList

                                objectName: "noteReadList"
                                model: readPlace.rows
                                reuseItems: true
                                cacheBuffer: 600
                                // Reached by Tab too: Ctrl+A then needs no click in the note.
                                activeFocusOnTab: true
                                Accessible.role: Accessible.List
                                Accessible.name: page.note && page.note.title ? page.note.title : page.sioul.text("note-title")
                                Keys.onPressed: event => page.readingKey(event)

                                // A block: one text item, nothing else at work in it. Its text
                                // depends on the width only when it holds a picture.
                                delegate: TextEdit {
                                    id: block

                                    required property var modelData
                                    required property int index

                                    objectName: "noteBlock"
                                    width: readList.width
                                    // The space before the next block under it: a block brought to
                                    // the top shows its first line there.
                                    bottomPadding: page.gapBelow(block.index)
                                    readOnly: true
                                    selectByMouse: true
                                    // Pictures written the usual Markdown way, relative to the note.
                                    baseUrl: page.note && page.note.base ? page.note.base : ""
                                    textFormat: TextEdit.RichText
                                    wrapMode: TextEdit.Wrap
                                    // rich on purpose: Markdown made HTML in Rust (compose::note_blocks): HTML written in it shows as words, a picture from elsewhere as a link, a box of the checklist as a link that ticks it.
                                    text: page.blockText(block.modelData, page.itemFollowed(block.index), block.modelData.picture ? block.width - 8 : 0)
                                    color: page.theme.text
                                    font.family: page.theme.readingFamily || page.theme.windowFamily || Application.font.family
                                    font.pixelSize: page.theme.readingSize
                                    onLinkActivated: link => page.follow(link)
                                    Keys.onPressed: event => page.readingKey(event)
                                    // A click in a block ends the whole note's selection.
                                    onActiveFocusChanged: {
                                        if (block.activeFocus)
                                            page.wholeSelected = false
                                    }
                                    onCursorPositionChanged: {
                                        if (block.activeFocus)
                                            page.wholeSelected = false
                                    }

                                    HoverHandler {
                                        cursorShape: parent.hoveredLink !== "" ? Qt.PointingHandCursor : Qt.IBeamCursor
                                    }
                                    // A tap on an item's words, away from its box and any link, ticks its box (TODO 16af).
                                    BoxTap {
                                        enabled: !page.editing
                                        onBox: link => page.follow(link)
                                    }
                                }
                            }
                        }
                        // Above the text, which scrolls under it.
                        MarkdownBar {
                            visible: page.editing
                            Layout.fillWidth: true
                            sioul: page.sioul
                            theme: page.theme
                            field: editor
                        }
                        ScrollView {
                            id: editView

                            objectName: "noteEditView"
                            visible: page.editing
                            Layout.fillWidth: true
                            Layout.fillHeight: true

                            MarkdownField {
                                id: editor

                                objectName: "noteEditor"
                                theme: page.theme
                                // Its text given when Edit is pressed, taken back after (`onEditingChanged`).
                                // "monospace" is a family on Linux only: the theme names each system's own.
                                family: page.theme.mono
                                // Ctrl+Enter: saved and read again, as « Lire ».
                                onFinished: page.finishWriting()
                                onTextChanged: {
                                    if (page.editing && page.note && editor.written() !== page.note.text)
                                        page.dirty = true
                                    // The outline follows the text after a pause, never at each key.
                                    if (page.editing)
                                        outlinePause.restart()
                                }

                                Timer {
                                    id: outlinePause

                                    interval: 600
                                    onTriggered: page.editedOutline = JSON.parse(page.sioul.noteOutline(page.path, editor.text) || "[]")
                                }
                            }
                        }
                    }

                    // What is tied to it, and its unticked lines: beside the note, or under
                    // it on a narrow screen, a third of the height at most.
                    ScrollView {
                        objectName: "noteSide"
                        // Nothing to show there: the note takes the whole card.
                        visible: page.note !== null && ((page.outlined && !page.narrow) || relatedList.items.length > 0 || page.note.checkboxes.some(c => !c.done))
                        Layout.fillHeight: !page.narrow
                        Layout.fillWidth: page.narrow
                        Layout.maximumHeight: page.narrow ? Math.round(page.height / 3) : Number.POSITIVE_INFINITY
                        Layout.preferredWidth: page.narrow ? -1 : 260
                        contentWidth: availableWidth
                        clip: true

                        ColumnLayout {
                            width: parent.width
                            spacing: 10

                            // The note's outline first, where the column shows beside it.
                            ColumnLayout {
                                objectName: "outlineSide"
                                visible: page.outlined && !page.narrow
                                Layout.fillWidth: true
                                spacing: 2

                                Label {
                                    Layout.fillWidth: true
                                    text: page.sioul.text("note-outline")
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.weight: Font.DemiBold
                                    color: page.theme.text
                                    Accessible.role: Accessible.Heading
                                }
                                NoteOutline {
                                    Layout.fillWidth: true
                                    theme: page.theme
                                    note: page.path
                                    headings: page.narrow ? [] : page.outline
                                    current: page.readHeading
                                    onChosen: heading => page.goToHeading(heading)
                                }
                            }
                            Button {
                                // Tied to an event: what is tied follows the ties as they change, the note's text unchanged.
                                visible: page.note !== null && relatedList.items.some(r => r.kind === "event")
                                Layout.fillWidth: true
                                text: page.sioul.text("note-send-guests")
                                icon.name: "mail-message-new"
                                icon.color: page.theme.text
                                onClicked: {
                                    const id = page.sioul.mailNote(page.path)
                                    if (id !== "")
                                        page.window.openDraft(id)
                                }
                            }
                            RelatedList {
                                id: relatedList

                                Layout.fillWidth: true
                                sioul: page.sioul
                                theme: page.theme
                                title: page.sioul.text("related-title")
                                uri: page.source ? page.source.uri : ""
                                onOpenThing: item => page.window.openThing(item)
                            }
                            Label {
                                visible: page.note !== null && page.note.checkboxes.some(c => !c.done)
                                text: page.sioul.text("note-open-lines")
                                font.weight: Font.DemiBold
                                color: page.theme.text
                            }
                            Repeater {
                                model: page.note ? page.note.checkboxes.filter(c => !c.done) : []

                                delegate: RowLayout {
                                    id: line

                                    required property var modelData

                                    Layout.fillWidth: true
                                    spacing: 6

                                    Label {
                                        Layout.fillWidth: true
                                        text: line.modelData.text
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.text
                                    }
                                    ToolButton {
                                        objectName: "noteLineTask"
                                        icon.name: "task-new"
                                        icon.color: page.theme.text
                                        Accessible.name: page.sioul.text("note-make-task")
                                        ToolTip.visible: hovered
                                        ToolTip.text: page.sioul.text("note-make-task")
                                        onClicked: {
                                            const answer = JSON.parse(page.sioul.taskFromLine(page.path, line.modelData.line))
                                            if (answer.uid)
                                                page.window.openTask(answer.uid)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // The note shown, to the vault's trash ("Undo" offered on the status line).
    function trashShown() {
        if (!page.saved())
            return
        const path = page.path
        const problem = page.sioul.trashNote(path)
        if (problem !== "") {
            page.sioul.status = problem
            return
        }
        page.path = ""
        page.note = null
        page.blocks = []
        page.shownStamp = ""
        page.dirty = false
        page.editing = false
    }

    // « Lier à… » on a note being made: what is chosen held, tied once it is made.
    Later {
        id: notePicker

        sourceComponent: Component {
            LinkPicker {
                objectName: "noteTiePicker"
                sioul: page.sioul
                theme: page.theme
                chooseOnly: true
                onChosen: item => page.holdTie(item)
            }
        }
    }

    // Right click on a note: open it, or tie it to something new or something that exists.
    Later {
        id: noteMenu

        sourceComponent: Component {
            SioulMenu {
                id: noteMenuForm

                property var target: null
                property var source: null
                property bool canPin: false

                function show(note) {
                    noteMenuForm.target = note
                    noteMenuForm.canPin = (note.kind || "text") === "text" && page.sioul.pinList("")
                    noteMenuForm.source = { uri: page.sioul.uriOf("note", note.path), kind: "note", key: note.path, title: note.title }
                    noteMenuForm.popup()
                }

                MenuItem {
                    text: page.sioul.text("ui-open")
                    onTriggered: page.open(noteMenuForm.target.path)
                }
                MenuSeparator {}
                AddMenu {
                    sioul: page.sioul
                    window: page.window
                    source: noteMenuForm.source
                }
                MenuItem {
                    text: page.sioul.text("ui-link-existing")
                    onTriggered: page.window.linkFrom(noteMenuForm.source)
                }
                MenuSeparator {}
                MenuItem {
                    text: page.sioul.text("note-rename")
                    onTriggered: renameNote.now().begin(noteMenuForm.target)
                }
                MenuItem {
                    objectName: "noteMove"
                    text: page.sioul.text("tree-move")
                    onTriggered: page.askMove(noteMenuForm.target)
                }
                // A phone whose launcher takes it: a card that shows this note, its boxes ticked there.
                MenuItem {
                    objectName: "notePin"
                    text: page.sioul.text("list-card-put")
                    visible: noteMenuForm.canPin
                    height: visible ? implicitHeight : 0
                    onTriggered: {
                        if (page.sioul.pinList("note/" + noteMenuForm.target.path))
                            page.sioul.status = page.sioul.text("list-card-asked")
                    }
                }
                // To the vault's trash, out of sight, "Undo" offered.
                MenuItem {
                    text: page.sioul.text("note-trash")
                    onTriggered: {
                        if (page.path === noteMenuForm.target.path) {
                            page.trashShown()
                            return
                        }
                        const problem = page.sioul.trashNote(noteMenuForm.target.path)
                        if (problem !== "")
                            page.sioul.status = problem
                    }
                }
            }
        }
    }

    // Deleting a folder (question 22 of the views' redesign, 22 December 2026): what it holds is
    // asked of Rust off the window's thread; empty, it goes at once, with Undo; else one question
    // says what goes with it, and all of it goes to the notes' trash, with Undo.
    property var deleteAsked: null
    property int deletesAsked: 0
    readonly property alias folderDeleteAsk: deleteAsk
    function askDelete(path) {
        page.deletesAsked += 1
        const args = JSON.stringify({ path: path, n: page.deletesAsked })
        page.deleteAsked = { key: "note-folder-holds " + args, path: path }
        const now = typeof page.sioul.ask === "function" ? page.sioul.ask("note-folder-holds", args) : ""
        if (now !== "")
            page.holdsKnown(now)
    }
    function holdsKnown(answer) {
        const asked = page.deleteAsked
        page.deleteAsked = null
        if (asked === null)
            return
        const holds = JSON.parse(answer || "{}")
        if (holds.error) {
            page.sioul.status = holds.error
            return
        }
        if ((holds.notes || 0) + (holds.files || 0) + (holds.folders || 0) === 0) {
            page.removeFolder(asked.path)
            return
        }
        const what = [["notes", holds.notes], ["files", holds.files], ["folders", holds.folders]].filter(p => p[1] > 0).map(p => page.sioul.textCounted("tree-holds-" + p[0], p[1])).join(", ")
        const name = asked.path.split("/").pop()
        deleteAsk.path = asked.path
        deleteAsk.ask(name, page.sioul.textArgs("tree-delete-ask", JSON.stringify({ name: name, what: what })), page.sioul.text("ui-delete"))
    }
    function removeFolder(path) {
        if (!page.savedUnder(path))
            return
        page.sioul.removeFolder(path)
        if (notesTree.selected === path || notesTree.selected.startsWith(path + "/"))
            notesTree.choose("")
    }
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (page.deleteAsked !== null && key === page.deleteAsked.key)
                page.holdsKnown(answer)
        }
    }
    ConfirmDialog {
        id: deleteAsk

        property string path: ""

        objectName: "notesFolderDeleteAsk"
        sioul: page.sioul
        theme: page.theme
        onConfirmed: page.removeFolder(deleteAsk.path)
    }

    // « Déplacer vers… » on a note: the tree's own dialog.
    function askMove(note) {
        folderAsk.note = note.path
        folderAsk.ask("move", note.path, note.folder)
    }

    // The tree's one dialog (TreeDialog.qml): a folder made, renamed or moved, a note moved.
    TreeDialog {
        id: folderAsk

        // The note moved; "" for a folder.
        property string note: ""

        objectName: "notesFolderAsk"
        sioul: page.sioul
        theme: page.theme
        places: notesTree.places
        onClosed: folderAsk.note = ""
        onActed: (mode, path, name, into) => {
            if (mode === "move")
                page.moveInto(path, into, folderAsk.note === "")
            else if (mode === "rename") {
                if (!page.savedUnder(path))
                    return
                const answer = JSON.parse(page.sioul.renameFolder(path, name))
                folderAsk.problem = answer.error || ""
                if (answer.path)
                    page.follows(path, answer.path)
            } else {
                folderAsk.problem = page.sioul.makeFolder(into, name)
            }
            if (mode === "move" || folderAsk.problem === "")
                folderAsk.close()
        }
    }

    // A new name: the notes, tasks and ties naming it follow.
    Later {
        id: renameNote

        sourceComponent: Component {
            SafeDialog {
                id: renameNoteForm

                property string path: ""

                function begin(note) {
                    renameNoteForm.path = note.path
                    const name = note.path.split("/").pop()
                    newName.text = note.kind === "text" || /\.(md|txt)$/i.test(name) ? name.replace(/\.(md|txt)$/i, "") : name.replace(/\.[^.]*$/, "")
                    renameNoteForm.open()
                    newName.selectAll()
                    newName.forceActiveFocus()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(440, Math.min(page.width, renameNoteForm.roomWidth) - 2 * page.theme.gap)
                title: page.sioul.text("note-rename")

                header: DialogHead {
                    sioul: page.sioul
                    theme: page.theme
                    title: renameNoteForm.title
                    closes: false
                }

                footer: DialogFoot {
                    sioul: page.sioul
                    theme: page.theme
                    mainText: page.sioul.text("ui-rename")
                    onAccepted: renameNoteForm.accept()
                    onRejected: renameNoteForm.reject()
                }
                onAccepted: {
                    if (!page.savedUnder(renameNoteForm.path))
                        return
                    const answer = JSON.parse(page.sioul.renameNote(renameNoteForm.path, newName.text))
                    if (answer.error)
                        page.sioul.status = answer.error
                    else if (page.path === renameNoteForm.path)
                        page.pending = answer.path
                }

                contentItem: ScrollView {
                    id: renameNoteFormScroll

                    contentWidth: availableWidth
                    clip: true

                    TextField {
                        id: newName

                        width: renameNoteFormScroll.availableWidth
                        onAccepted: renameNoteForm.accept()
                    }
                }
            }
        }
    }
}
