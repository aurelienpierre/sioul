// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Notes page (NotesPage.qml) with a note open, in a window 1600 points
// wide and 860 high (the guide's pictures: the page beside the places and
// their names, 216 points), and in a whole 1600: a long title, a line of
// tags, its outline of seven headings (one too long for a line), three
// ties, the card's three buttons (Add, Link to…, Ties) and three lines not
// ticked with their task buttons. Nothing of the column beside the note
// goes past its right edge, the title's row keeps its buttons in the panel,
// and the long title is cut, not the column. A heading of the outline
// pressed brings its place to the top of the note, read or being edited;
// on a phone, 412 points wide, the outline is a fold at the top of the
// note, closed until opened. A box of its checklist ticks while the note
// is read, by its line and the stamp shown; refused when the file changed
// underneath, the note read again. On a stand-in for Sioul, its English words.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck
import "cardunity.js" as CardUnity

Item {
    id: root

    width: 1600
    height: 860

    Theme {
        id: testTheme
    }

    // The main window's part the page calls.
    QtObject {
        id: fakeWindow

        property bool compact: false
        property var thingShown: null

        function openThing(item) {}
        function openChain(uri) {}
        function linkFrom(source) {}
        function openTask(uid) {}
        function openDraft(id) {}
    }

    QtObject {
        id: mock

        signal sharedIn(var stores)
        signal linksChanged
        signal tasksChanged

        // Made up: no real place nor person.
        readonly property string longTitle: "Fernhill Library: the new website, its pages, its opening hours and the children's corner"
        property string notes: JSON.stringify({
            missing: false,
            show: "folder",
            type: "all",
            query: "",
            question: 1,
            looking: false,
            namesOnly: false,
            folders: ["Projects"],
            recent: [],
            groups: [],
            notes: [{ path: "Projects/Fernhill Library.md", title: mock.longTitle, folder: "Projects", kind: "text", tags: [], modified: 1, created: null }]
        })
        property string status: ""

        // The note: its title's heading, then six parts, each a heading and a long paragraph.
        readonly property var parts: ["Where it stands", "The mock-up", "The pages", "Opening hours", "A menu entry for the children's corner of the library, below the photo of the reading room", "Launch"]
        readonly property string paragraph: "Two layouts were sketched, the calm one with the reading room's photo preferred by everyone at the first meeting. Each stage is invoiced at its end, and the site reads well on a phone, where most visitors look for when the library is open. The words stay short, the photos large, and nothing moves by itself on the page."
        // Its last line, a box of its checklist: ticked through `tickNote`, which a test answers.
        property bool ticked: false
        property string stamp: "1"
        // What `tickNote` was asked, and the problem it answers with ("" writes).
        property var ticks: []
        property string tickProblem: ""
        readonly property string noteText: "# Fernhill Library\n\nFor Iris Calloway and Oskar.\n\n" + mock.parts.map(p => "## " + p + "\n\n" + mock.paragraph + "\n").join("\n") + "\n- [" + (mock.ticked ? "x" : " ") + "] Opening hours right under the photo\n"
        // That box's line in the file, from 0, as `compose::note_blocks` names it in its link.
        readonly property int boxLine: mock.noteText.split("\n").findIndex(l => l.indexOf("Opening hours right") >= 0)
        // The headings as Rust gives them (`notesview::shown`): the first line of each part, from 5 on,
        // each with its block (the title's heading, its paragraph, then a heading and a paragraph a part).
        readonly property var outline: [{ level: 1, text: "Fernhill Library", line: 1, drawn: true, block: 0 }].concat(mock.parts.map((p, i) => ({ level: 2, text: p, line: 5 + 4 * i, drawn: true, block: 2 + 2 * i })))
        // The note's blocks, as `compose::markdown_blocks` cuts it.
        readonly property var blocks: [{ html: "<h1>Fernhill Library</h1>\n", kind: "h1" }, { html: "<p>For Iris Calloway and Oskar.</p>\n", kind: "p" }]
            .concat(...mock.parts.map(p => [{ html: "<h2>" + p + "</h2>\n", kind: "h2" }, { html: "<p>" + mock.paragraph + "</p>\n", kind: "p" }]))
            .concat([{ html: "<ul>\n<li><a href=\"sioul-check:" + mock.boxLine + "\">" + (mock.ticked ? "\u2611" : "\u2610") + "</a>\u00a0Opening hours right under the <a href=\"#launch\">photo</a></li>\n</ul>\n", kind: "ul" }])
            .map((b, i) => ({ html: b.html, kind: b.kind, picture: false, key: "b" + i + (mock.ticked ? "x" : "") }))
        function noteStamp(path) {
            return path === "Projects/Fernhill Library.md" ? mock.stamp : ""
        }
        // A box ticked while the note is read (`work::tick_note`): written unless a problem is set,
        // which stands for the file changed by another app since it was shown.
        function tickNote(path, line, state, stamp) {
            mock.ticks = mock.ticks.concat([{ path: path, line: line, state: state, stamp: stamp }])
            if (mock.tickProblem !== "") {
                mock.stamp = "3"
                return JSON.stringify({ problem: mock.tickProblem, stamp: "" })
            }
            mock.ticked = !mock.ticked
            mock.stamp = mock.ticked ? "2" : "1"
            return JSON.stringify({ problem: "", stamp: mock.stamp })
        }
        function copyText(text) {
            return true
        }
        // Whether this phone's launcher takes a card (`listcard::pin`, an empty key), and what was put there.
        property bool pins: false
        property var pinned: []
        function pinList(key) {
            if (key !== "" && mock.pins)
                mock.pinned = mock.pinned.concat([key])
            return mock.pins
        }

        // The outline of a text being written, as `notesview::outline_json`: its "#" lines.
        function noteOutline(path, text) {
            const out = []
            text.split("\n").forEach((line, i) => {
                const found = /^(#{1,6})\s+(.+)$/.exec(line)
                if (found)
                    out.push({ level: found[1].length, text: found[2].trim(), line: i + 1, drawn: true })
            })
            return JSON.stringify(out)
        }
        property var savedNotes: []
        // Why a save fails ("" none), and what was done in order.
        property string saveProblem: ""
        property var acts: []

        function saveNote(path, text, stamp) {
            if (mock.saveProblem !== "")
                return JSON.stringify({ problem: mock.saveProblem, stamp: "", path: path, kept: "" })
            mock.savedNotes.push(text)
            mock.acts.push("save")
            return JSON.stringify({ problem: "", stamp: "2", path: path, kept: "" })
        }
        function trashNote(path) {
            mock.acts.push("trash " + path)
            return ""
        }
        function removeFolder(path) { mock.acts.push("remove " + path) }
        function moveInNotes(path, into, folder) { mock.acts.push("move " + path) }
        // A note made from its card (`makeNote`, answered by `noteMade` once made off the
        // window's thread), and the ties made after it; the old doors counted, never called.
        property var made: []
        property var linked: []
        property var noteTokens: []
        property int oldDoors: 0
        signal noteMade(string token, string path)
        function makeNote(token, folder, title, links) {
            mock.made = mock.made.concat([{ title: title, links: JSON.parse(links), folder: folder }])
            mock.noteTokens = mock.noteTokens.concat([token])
        }
        // Each make asked answered: made at `path`, or not made ("", Rust saying why).
        function answerNotes(path) {
            const tokens = mock.noteTokens
            mock.noteTokens = []
            for (const token of tokens)
                mock.noteMade(token, path === undefined ? "Projects/Fernhill Library.md" : path)
        }
        function createNote(title, links) {
            mock.oldDoors += 1
            return "Projects/Fernhill Library.md"
        }
        function createNoteIn(folder, title) {
            mock.oldDoors += 1
            return "Projects/Fernhill Library.md"
        }
        function linkThings(from, to) {
            mock.linked = mock.linked.concat([[from, to]])
        }

        // The English words of what the page shows, the rest by their keys.
        readonly property var words: ({
            "ui-add-new": "Add",
            "ui-link-existing": "Link to…",
            "ui-ties": "Ties",
            "related-title": "Tied to it",
            "note-open-lines": "Lines not ticked",
            "note-make-task": "Make it a task",
            "note-send-guests": "Send to the guests",
            "ui-edit": "Edit",
            "note-read": "Read",
            "chain-see-all": "See them all",
            "note-search": "Search the notes",
            "note-new": "New note",
            "note-all": "Every note",
            "note-outline": "Outline",
            "note-show": "Show",
            "note-show-title": "By title",
            "note-show-changed": "Last changed",
            "note-show-created": "Created",
            "note-type": "Type",
            "note-type-all": "Every type",
            "note-type-text": "Text",
            "note-type-sound": "Sound",
            "note-type-pdf": "PDF",
            "note-type-other": "Other"
        })
        function text(key) {
            return mock.words[key] || key
        }
        function textCounted(key, n) {
            return mock.text(key) + (n > 0 ? " (" + n + ")" : "")
        }
        function textArgs(key, args) {
            return mock.text(key)
        }
        function textWith(key, name, value) {
            return mock.text(key) + ": " + value
        }
        function viewFlag(name) {
            return false
        }
        function setViewFlag(name, on) {}
        // The names searched last (`searchNotes`), "" none.
        property string searched: ""
        function searchNotes(query) {
            mock.searched = query
        }
        function searchNoteTexts() {}
        function setNotesView(show, kind) {}
        function uriOf(kind, key) {
            return "sioul:" + kind + "/" + encodeURIComponent(key)
        }
        function note(path) {
            if (path !== "Projects/Fernhill Library.md")
                return ""
            return JSON.stringify({
                path: path,
                title: mock.longTitle,
                kind: "text",
                text: mock.noteText,
                blocks: mock.blocks,
                outline: mock.outline,
                tags: ["client", "website", "library", "children"],
                checkboxes: [
                    { text: "Opening hours right under the photo", done: false, line: 14 },
                    { text: "A menu entry for the children's corner of the library, below the opening hours", done: false, line: 15 },
                    { text: "Check the contrast of the footer", done: false, line: 16 },
                    { text: "Gather the library's photos", done: true, line: 13 }
                ],
                related: [],
                base: "",
                stamp: mock.stamp
            })
        }
        function related(uri) {
            return JSON.stringify([
                { uri: "sioul:project/fernhill", kind: "project", how: "Project", title: "Fernhill Library: the new website and its opening hours", detail: "", when: "", found: true },
                { uri: "sioul:contact/iris", kind: "contact", how: "Person", title: "Iris Calloway, head librarian of the Fernhill Library", detail: "iris@example.org", when: "", found: true },
                { uri: "mid:quote@example.org", kind: "mail", how: "Message", title: "Re: the signed quote for the website, with the three stages", detail: "Iris Calloway", when: "Monday 9 November", found: true }
            ])
        }
    }

    Item {
        id: room

        height: root.height
        width: root.width

        NotesPage {
            id: page

            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    TestCase {
        name: "NotesPage"
        when: windowShown

        function named(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = named(kids[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && kids.indexOf(item.contentItem) < 0)
                return named(item.contentItem, name)
            return null
        }
        function all(item, name, found) {
            if (!item)
                return found
            if (item.objectName === name)
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], name, found)
            return found
        }
        // The ties' list of the note.
        function side(item) {
            if (item instanceof RelatedList)
                return item
            for (const kid of item.children || []) {
                const found = side(kid)
                if (found)
                    return found
            }
            return null
        }
        function rightOf(item) {
            return item.mapToItem(page, item.width, 0).x
        }

        // The note open at this width, laid out.
        function openAt(width) {
            room.width = width
            page.open("")
            page.open("Projects/Fernhill Library.md")
            tryVerify(() => named(page, "noteSide") !== null && named(page, "thingTies") !== null)
            waitForRendering(page)
            wait(50)
        }

        function cleanup() {
            mock.ticked = false
            mock.stamp = "1"
            mock.ticks = []
            mock.tickProblem = ""
            mock.status = ""
            fakeWindow.compact = false
            page.editing = false
            page.dirty = false
        }

        // The outline's lines shown inside `item`.
        function headings(item) {
            return all(item, "outlineHeading", []).filter(h => h.visible)
        }

        // How far the note's text is from showing `words` at its top: 0 when it does,
        // or as far down as it goes. The first block made that draws them; none, as far as can be.
        function offTop(words) {
            const list = named(page, "noteReadList")
            list.forceLayout()
            const made = all(list.contentItem, "noteBlock", []).filter(b => b.visible).sort((a, b) => a.index - b.index)
            const block = made.find(b => b.getText(0, b.length).indexOf(words) >= 0)
            if (block === undefined)
                return Infinity
            const at = block.getText(0, block.length).indexOf(words)
            return list.atYEnd ? 0 : Math.abs(block.y + block.positionToRectangle(at).y - list.contentY)
        }

        function check(width) {
            openAt(width)
            const side = named(page, "noteSide")
            const edge = rightOf(side)
            verify(side.visible && side.width > 100, "the column beside the note is shown, " + side.width + " wide")
            verify(edge <= rightOf(named(page, "notePanel")) + 0.5, "the column stays in the note's panel")
            // The card's toolbar, fixed at its bottom (the light cards), its four buttons each whole.
            const panel = named(page, "notePanel")
            for (const name of ["thingAdd", "thingLink", "thingTies", "thingDelete"]) {
                const button = named(panel, name)
                verify(button !== null && button.visible, name + " shown")
                verify(rightOf(button) <= rightOf(panel) + 0.5, name + " ends at " + rightOf(button) + ", past the card's edge (page " + width + ")")
                verify(button.width >= button.implicitWidth - 0.5, name + " drawn whole")
            }
            // The ties: each row, its title cut at the column's edge, not past it.
            const ties = all(side, "relatedRow", [])
            compare(ties.length, 3)
            for (const tie of ties)
                verify(rightOf(tie) <= edge + 0.5, "a tie ends at " + rightOf(tie) + ", past " + edge)
            // The outline first, every heading in the column, the long one on two lines, cut.
            const outline = named(side, "outlineSide")
            verify(outline.visible && outline.mapToItem(side, 0, 0).y < named(side, "relatedRow").mapToItem(side, 0, 0).y, "the outline above what is tied to the note")
            const lines = headings(outline)
            compare(lines.length, 7)
            for (const line of lines)
                verify(rightOf(line) <= edge + 0.5, "a heading ends at " + rightOf(line) + ", past " + edge + " (page " + width + ")")
            verify(lines[5].contentItem.lineCount === 2 && lines[5].contentItem.truncated, "a long heading wraps on two lines, then is cut")
            verify(lines[1].contentItem.x > lines[0].contentItem.x, "a part's heading is indented under the title's")
            verify(!named(page, "outlineFold").visible, "no fold beside the column")
            // The lines not ticked, each with its task button in the column.
            const tasks = all(side, "noteLineTask", [])
            compare(tasks.length, 3)
            for (const task of tasks)
                verify(rightOf(task) <= edge + 0.5, "a line's task button ends at " + rightOf(task) + ", past " + edge + " (page " + width + ")")
            // The cards' bar and title (card-unity step 10): Edit in the bar, in the panel; the long
            // title under the bar, whole, wrapping within the panel.
            const title = named(page, "noteTitle")
            verify(rightOf(named(page, "noteEdit")) <= rightOf(named(page, "notePanel")) + 0.5, "Edit stays in the panel")
            verify(rightOf(title) <= rightOf(named(page, "notePanel")) - testTheme.cardPadding + 0.5, "the title within the panel")
            verify(named(page, "noteEdit").mapToItem(page, 0, 0).y < title.mapToItem(page, 0, 0).y, "Edit in the bar, above the title")
        }

        // Where the folders and the list leave the note less than 680 points, its text takes the whole
        // card: the outline folds at its top, the ties go under it. With nothing to show beside it,
        // no column is kept for it.
        function test_the_text_keeps_its_room_beside_the_folders() {
            for (const width of [1280, 1064]) {
                openAt(width)
                const text = named(page, "noteReadList"), panel = named(page, "notePanel")
                tryVerify(() => text.width >= panel.width - 40, 2000, width + ": the text " + text.width + " wide in " + panel.width)
                verify(named(page, "outlineFold").visible && !named(page, "outlineSide").visible)
            }
            room.width = 1600
            tryVerify(() => named(page, "outlineSide").visible && named(page, "noteReadList").width >= 370)
            page.note = Object.assign({}, page.note, { outline: [], checkboxes: [] })
            const related = side(page)
            related.items = []
            tryVerify(() => !named(page, "noteSide").visible && named(page, "noteReadList").width >= named(page, "notePanel").width - 40)
            related.reload()
            page.shownStamp = ""
            page.reload()
        }

        // The page beside the places and their names, in a window 1600 wide.
        function test_beside_the_named_places_nothing_passes_the_column() {
            check(1600 - 216)
        }

        // The page beside the places' icons alone.
        function test_beside_the_places_icons_nothing_passes_the_column() {
            check(1600 - 56)
        }

        // The page on the whole 1600.
        function test_on_the_whole_width_nothing_passes_the_column() {
            check(1600)
        }

        // The note's tags under its path, each a chip with its look (TagChip.qml,
        // docs/looks.md): the icon given to one shows before its name, the others plain;
        // the path alone on its line, cut in its middle.
        function test_a_note_s_tags_show_with_their_looks() {
            testTheme.tagLooks = { note: { website: { icon: "globe", colour: "#0072b2", coloured: false } } }
            openAt(1600)
            const row = named(page, "noteTags")
            verify(row !== null && row.visible, "its tags shown")
            const chips = all(row, "tagChip", [])
            compare(chips.map(c => c.name), ["client", "website", "library", "children"])
            compare(chips[1].iconName, "globe", "the look given: its icon")
            verify(chips[1].coloured, "and its colour")
            verify(all(chips[1], "tagIcon", [])[0].visible)
            compare(chips[0].iconName, "", "no look: its name alone")
            compare(named(page, "notePath").text, "Projects/Fernhill Library.md")
            for (const chip of chips)
                verify(rightOf(chip) <= rightOf(named(page, "notePanel")) + 0.5, "a tag stays in the note's panel")
            testTheme.tagLooks = ({})
        }

        // A heading pressed brings its place to the top of the note as it is read.
        function test_a_heading_pressed_brings_its_place_into_view() {
            openAt(1600)
            const flick = named(page, "noteReadList")
            compare(flick.contentY, 0)
            const lines = headings(named(page, "outlineSide"))
            mouseClick(lines[4])
            tryVerify(() => flick.contentY > 0 && offTop("Opening hours") < 2, 2000, "the part at the top: " + offTop("Opening hours"))
            mouseClick(lines[2])
            tryVerify(() => offTop("The mock-up") < 2, 2000)
            // A link to one of its headings, written as a web page writes it, or by its words.
            page.follow("#launch")
            tryVerify(() => offTop("Launch") < 2)
            page.follow("#where-it-stands")
            tryVerify(() => offTop("Where it stands") < 2, 1000, "as a web page writes a heading")
            page.follow("sioul:note/Projects/Fernhill%20Library.md#The%20pages")
            tryVerify(() => offTop("The pages") < 2)
            mouseClick(lines[0])
            tryCompare(flick, "contentY", 0)
        }

        // Being edited, a heading pressed puts the cursor on its line, in view;
        // the outline follows the text after a pause.
        function test_editing_a_heading_pressed_puts_the_cursor_on_its_line() {
            openAt(1600)
            mouseClick(named(page, "noteEdit"))
            const editor = named(page, "noteEditor")
            // Laid out: a person presses a heading once the text shows.
            tryVerify(() => editor.visible && editor.text === mock.noteText && editor.width > 300)
            mouseClick(headings(named(page, "outlineSide"))[3])
            const line = mock.noteText.split("\n").slice(0, 12).join("\n").length + 1
            compare(editor.cursorPosition, line, "the cursor at the start of line 13, the third part's heading")
            const flick = named(page, "noteEditView").contentItem
            verify(flick.contentY > 0, "brought into view")
            editor.insert(editor.length, "\n## Added at the end\n")
            compare(headings(named(page, "outlineSide")).length, 7, "not at each key")
            tryVerify(() => headings(named(page, "outlineSide")).length === 8, 3000, "the heading added, after a pause")
        }

        // Formatted by a press on the bar, the note is to be saved, and typing goes on in it.
        function test_the_note_formatted_by_its_bar() {
            openAt(1600)
            mouseClick(named(page, "noteEdit"))
            const editor = named(page, "noteEditor")
            tryVerify(() => editor.visible && editor.text === mock.noteText && editor.width > 300)
            editor.insert(editor.length, "\n\nlast words")
            editor.cursorPosition = editor.length
            mouseClick(named(page, "markdown-italic"))
            compare(editor.text.slice(-12), "last *words*")
            verify(editor.activeFocus)
            page.finishWriting()
            verify(mock.savedNotes.length > 0)
            verify(JSON.stringify(mock.savedNotes[mock.savedNotes.length - 1]).indexOf("last *words*") > 0)
        }

        // Two quick taps on a row of a list card (`homecard::tap`): the note open to be written, at that line of its file.
        function test_a_list_card_opens_the_note_at_its_line() {
            openAt(1600)
            page.openAt("Projects/Fernhill Library.md", ":" + mock.boxLine)
            const editor = named(page, "noteEditor")
            tryVerify(() => editor.visible && editor.text === mock.noteText)
            tryCompare(editor, "cursorPosition", mock.noteText.split("\n").slice(0, mock.boxLine).join("\n").length + 1)
            compare(mock.savedNotes.length, 0, "nothing written by opening it")
        }

        // A note with no-break spaces, opened to be written and left as it was, is not written; a
        // word added, they stay.
        function test_a_note_nobody_typed_in_is_never_rewritten() {
            openAt(1600)
            const held = "# Prix\u00a0: 12\u00a0€\r\n\r\nRien\u00a0!\n"
            page.note = Object.assign({}, page.note, { text: held })
            mock.savedNotes = []
            page.editing = true
            const editor = named(page, "noteEditor")
            verify(!page.dirty, "nothing typed")
            page.finishWriting()
            compare(mock.savedNotes.length, 0, "nothing written")
            page.note = Object.assign({}, page.note, { text: "Prix\u00a0: 12\u00a0€\n" })
            page.editing = true
            editor.insert(editor.length, "Oui")
            page.finishWriting()
            compare(mock.savedNotes, ["Prix\u00a0: 12\u00a0€\nOui"])
        }

        // « Oui » typed at the end of the note open.
        function typing() {
            openAt(1600)
            page.editing = true
            const editor = named(page, "noteEditor")
            editor.insert(editor.length, "Oui")
            verify(page.dirty)
            mock.acts = []
            return editor
        }
        // A save that fails: whatever would take the note's place leaves it there, its words in the editor.
        function test_words_that_cannot_be_saved_stay_data() {
            return [{ tag: "another note", go: () => page.open("Projects/Other.md") },
                    { tag: "Back", go: () => page.back() },
                    { tag: "a new note", go: () => page.startNew() },
                    { tag: "the trash", go: () => page.trashShown() },
                    { tag: "its folder moved", go: () => page.moveInto("Projects", "Old", true) },
                    { tag: "its folder removed", go: () => page.removeFolder("Projects") }]
        }
        function test_words_that_cannot_be_saved_stay(row) {
            const editor = typing()
            mock.saveProblem = "no room"
            row.go()
            mock.saveProblem = ""
            compare(page.path, "Projects/Fernhill Library.md")
            verify(page.editing && page.dirty && !page.making)
            verify(editor.text.endsWith("Oui"))
            compare(mock.status, "no room")
            compare(mock.acts, [])
        }
        // A save refused for good (a full folder): the note can be left all the same, by its button alone.
        function test_a_note_that_cannot_be_saved_can_be_left() {
            typing()
            mock.saveProblem = "no room"
            verify(!named(page, "noteStuck").visible)
            // A memo just recorded waits for the note's words, refused.
            page.pending = "Projects/Other.md"
            mock.notesChanged()
            compare(page.pending, "Projects/Other.md")
            page.back()
            const leave = named(page, "noteLeaveUnsaved")
            verify(leave.visible)
            leave.clicked()
            mock.saveProblem = ""
            compare(page.path, "")
            verify(!page.dirty && !page.editing)
            compare(mock.acts, [])
            mock.notesChanged()
            compare(page.path, "", "nothing opens by itself later")
        }
        // Sent to the trash or removed with its folder: what was typed goes with it, for the Undo.
        function test_what_is_typed_goes_to_the_trash_with_its_note() {
            typing()
            page.trashShown()
            compare(mock.acts, ["save", "trash Projects/Fernhill Library.md"])
            typing()
            page.removeFolder("Projects")
            compare(mock.acts, ["save", "remove Projects"])
        }

        // The block that draws the checklist's box, and a click on the box itself.
        function clickBox() {
            const block = boxBlock()
            const at = block.getText(0, block.length).search(/[\u2610\u2611]/)
            const box = block.positionToRectangle(at)
            const next = block.positionToRectangle(at + 1)
            mouseClick(block, (box.x + next.x) / 2, box.y + box.height / 2)
        }

        // A tap on the words of the box's block, `words` found in it.
        function tapWords(words) {
            const block = boxBlock()
            const at = block.getText(0, block.length).indexOf(words)
            verify(at >= 0, words)
            const place = block.positionToRectangle(at + 2)
            mouseClick(block, place.x + 1, place.y + place.height / 2)
        }

        // TODO 16af, the owner's word: a tap on an item's words, away from its tiny box, ticks
        // it, on a phone as anywhere; a tap on a link inside the item follows it, ticks nothing.
        function test_a_tap_on_an_item_s_words_ticks_its_box() {
            // A phone's 412 points, the note alone in the page (`compact`): a computer's window at
            // that width kept the note at its card's width only while the bar's buttons widened it.
            fakeWindow.compact = true
            openAt(412)
            verify(!page.editing)
            tapWords("hours")
            tryVerify(() => mock.ticks.length === 1, 3000, "a tap on its words ticks it")
            compare([mock.ticks[0].line, mock.ticks[0].state], [mock.boxLine, "toggle"])
            tryVerify(() => page.blocks.some(b => b.html.indexOf("\u2611") >= 0), 2000, "read again, ticked")
            wait(700)
            tapWords("photo")
            wait(900)
            compare(mock.ticks.length, 1, "the link inside the item ticks nothing")
        }

        // The block that draws the checklist's box, brought into view.
        function boxBlock() {
            const list = named(page, "noteReadList")
            waitForRendering(page)
            list.positionViewAtEnd()
            list.forceLayout()
            wait(50)
            let block
            tryVerify(() => {
                block = all(list.contentItem, "noteBlock", []).find(b => typeof b.getText === "function" && b.visible && /[\u2610\u2611]/.test(b.getText(0, b.length)))
                return block !== undefined
            }, 2000, "the box is drawn")
            return block
        }

        // A box of the checklist, clicked while the note is read: ticked through the
        // backend, by its line in the file and the note's stamp as read; drawn ticked
        // after; clicked again, unticked. Never in edit mode.
        function test_a_box_ticks_while_the_note_is_read() {
            openAt(1600)
            verify(!page.editing)
            clickBox()
            tryVerify(() => mock.ticks.length === 1, 2000, "the click ticks")
            compare(mock.ticks[0].path, "Projects/Fernhill Library.md")
            compare(mock.ticks[0].line, mock.boxLine)
            compare(mock.ticks[0].state, "toggle")
            compare(mock.ticks[0].stamp, "1", "the note as it was shown")
            verify(!page.editing, "still read, not edited")
            tryVerify(() => page.blocks.some(b => b.html.indexOf("\u2611") >= 0), 2000, "read again, ticked")
            clickBox()
            tryVerify(() => mock.ticks.length === 2 && mock.ticks[1].stamp === "2", 2000, "unticked, from the new stamp")
            tryVerify(() => page.blocks.some(b => b.html.indexOf("\u2610") >= 0))
        }

        // The file changed by another app since it was shown: nothing written, said, and read again.
        function test_a_box_on_a_note_changed_underneath_is_refused_calmly() {
            openAt(1600)
            mock.tickProblem = "This note changed since it was shown."
            clickBox()
            tryVerify(() => mock.ticks.length === 1, 2000)
            compare(mock.status, "This note changed since it was shown.")
            compare(page.shownStamp, "3", "the note read again as it is now")
            verify(page.blocks.some(b => b.html.indexOf("\u2610") >= 0), "still unticked")
        }

        // On a phone, the outline is one fold at the top of the note, closed until opened.
        // The note closes by its ✕ at the top right of its card (CardClose.qml), its head
        // across the card above the note and the column beside it; on a phone too.
        // The note's card on the cards' one geometry (card-unity, cardunity.js), in its page, at a
        // phone's 412 points and a computer's 1280: no box and no page margin around it (its top,
        // right and bottom the page's; a phone's, its left too), its text `cardPadding` from each
        // side, its links' bar edge to edge at its very bottom.
        function test_the_note_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412, height: 891 }, { tag: "computer", width: 1280, height: 860 }]
        }
        function test_the_note_holds_the_one_geometry(data) {
            const phone = data.width < 600
            fakeWindow.compact = phone
            testTheme.compact = phone
            room.height = data.height
            try {
                openAt(data.width)
                const card = named(page, "notePanel")
                verify(card !== null && card.visible)
                const frame = named(card, "noteFrame")
                // All of design §4.1 (review 39 R39-6): the ✕, the body's top and its end above the links' bar.
                const found = CardUnity.problems(card, { bar: named(card, "cardBar"), line: named(card, "noteBarLine"), title: named(card, "noteTitle"), body: named(card, "noteBody"), toolbar: named(card, "thingActions"), close: frame.barItem.closeItem, within: true, linesUnder: true }, testTheme)
                found.push(...CardUnity.problems(card, { title: frame.titleItem, body: frame.bodyItem, scroll: frame.scrollItem }, testTheme))
                // On the cards' one frame (card-unity step 10): the same part as every card's.
                if (!(named(card, "noteFrame") instanceof CardFrame))
                    found.push("not on CardFrame")
                // Its type's mark on the bar, its title the cards' one size (card-unity step 10).
                if (!named(card, "cardType").visible)
                    found.push("no type's mark")
                if (named(card, "noteTitle").font.pixelSize !== 19)
                    found.push("title " + named(card, "noteTitle").font.pixelSize + " points, not 19")
                // A box: its ground and border drawn around the note.
                if (card.background && card.background.border !== undefined && card.background.border.width > 0)
                    found.push("card border = " + card.background.border.width + ", not 0")
                const at = card.mapToItem(room, 0, 0)
                if (Math.abs(at.y) > 0.5)
                    found.push("card y = " + at.y + ", not 0")
                if (Math.abs(at.x + card.width - data.width) > 0.5)
                    found.push("card right = " + (at.x + card.width) + ", not " + data.width)
                if (Math.abs(at.y + card.height - data.height) > 0.5)
                    found.push("card bottom = " + (at.y + card.height) + ", not " + data.height)
                if (phone && Math.abs(at.x) > 0.5)
                    found.push("card x = " + at.x + ", not 0")
                compare(CardUnity.verdict("note, " + data.width, found, false), "")
            } finally {
                testTheme.compact = false
                room.height = root.height
                room.width = root.width
            }
        }

        function test_the_note_closes_by_its_cross() {
            for (const compact of [false, true]) {
                fakeWindow.compact = compact
                openAt(compact ? 412 : 1600)
                // On a phone the window's « ‹ » closes it (`canGoBack`, `back()`): no ✕ beside it.
                compare(CardCheck.problems(named(page, "notePanel"), { windowBack: compact }), [], "compact " + compact)
                const side = named(page, "noteSide")
                if (compact) {
                    verify(!named(page, "noteClose").visible && page.canGoBack, "one way back: the window's « ‹ »")
                    page.back()
                } else {
                    verify(named(page, "noteClose").mapToItem(page, 0, 0).y < side.mapToItem(page, 0, 0).y, "the ✕ above the column")
                    mouseClick(named(page, "noteClose"))
                }
                tryCompare(page, "note", null, 2000, "closed, compact " + compact)
            }
        }

        // A new note is made on its card, as every data object (card-unity step 10, no popup):
        // its title a field with the caret in it, made at Enter and opened to be written in;
        // left empty, nothing made; left with a title, made once; « Lier à… » holds its ties.
        function test_a_new_note_is_made_on_its_card() {
            fakeWindow.compact = false
            room.width = 1600
            page.open("")
            mock.made = []
            page.startNew()
            const field = () => named(named(page, "noteFrame"), "cardTitleField")
            tryVerify(() => field() !== null && field().visible && field().activeFocus, 2000, "its title a field, the caret in it")
            verify(named(page, "noteFrame").visible && page.making, "the card shows, being made")
            verify(!named(page, "noteBody").visible && !named(page, "noteEdit").visible, "its title alone until it exists")
            compare(Overlay.overlay ? Overlay.overlay.children.filter(c => c.visible && c.opened === true).length : 0, 0, "no popup")
            // Left empty: nothing made.
            page.back()
            compare(mock.made, [], "nothing made when it is left empty")
            verify(!page.making && !named(page, "noteFrame").visible)
            // Typed, Enter: made, opened, being written.
            page.startNew()
            tryVerify(() => field() !== null && field().visible && field().activeFocus, 2000)
            page.holdTie({ uri: "sioul:task/t1", title: "Call the library", kind: "task" })
            page.holdTie({ uri: "sioul:task/t1", title: "Call the library", kind: "task" })
            compare(page.heldTies.length, 1, "a tie held once")
            field().text = "Opening hours"
            keyClick(Qt.Key_Return)
            compare(mock.made.length, 1, "made once, at Enter")
            compare([mock.made[0].title, mock.made[0].links, mock.made[0].folder], ["Opening hours", ["sioul:task/t1"], ""], "its title and its held ties, where new notes go")
            verify(page.making && page.makingAsked !== "" && !page.editing && page.path !== "Projects/Fernhill Library.md", "made off the window's thread: the card waits, nothing opened before the answer")
            keyClick(Qt.Key_Return)
            compare(mock.made.length, 1, "Enter again while it is made: once")
            mock.noteMade("note-999", "Projects/Another.md")
            verify(!page.editing && page.path !== "Projects/Another.md", "another note's answer not taken")
            mock.answerNotes()
            verify(!page.making && page.editing && page.path === "Projects/Fernhill Library.md", "opened to be written in once made")
            // Typed, then left: made, not opened.
            page.open("")
            page.startNew()
            tryVerify(() => field() !== null && field().visible && field().activeFocus, 2000)
            field().text = "Launch day"
            page.back()
            compare(mock.made.length, 2, "made once as it is left")
            compare(mock.made[1].title, "Launch day")
            mock.answerNotes()
            verify(!page.making && page.note === null, "closed, not opened once made")
            compare(mock.oldDoors, 0, "the old doors, on the window's thread, never called")
            mock.made = []
        }

        // Review 97 R97-9: New ▸ A note while one is being made makes that one first when it has a
        // title; a make that fails keeps the card, its title and its ties (at Enter), or gives them
        // back when nothing else shows (a card left).
        function test_a_note_being_made_is_never_lost() {
            fakeWindow.compact = false
            room.width = 1600
            page.open("")
            mock.made = []
            mock.noteTokens = []
            const field = () => named(named(page, "noteFrame"), "cardTitleField")
            page.startNew()
            tryVerify(() => field() !== null && field().visible && field().activeFocus, 2000)
            field().text = "First thoughts"
            page.startNew()
            compare(mock.made.map(m => m.title), ["First thoughts"], "the one being made made first")
            tryVerify(() => field() !== null && field().visible && field().activeFocus, 2000)
            compare(page.typedTitle, "", "the new card blank")
            mock.answerNotes()
            // At Enter, not made: the card stays with its title and its tie.
            page.holdTie({ uri: "sioul:task/t2", title: "Ask the archive", kind: "task" })
            field().text = "Archive visit"
            keyClick(Qt.Key_Return)
            mock.answerNotes("")
            verify(page.making && page.makingAsked === "" && page.typedTitle === "Archive visit" && page.heldTies.length === 1, "kept for another try")
            // Left, not made: given back, title and tie, nothing else showing.
            page.back()
            verify(!page.making, "left")
            mock.answerNotes("")
            verify(page.making && page.typedTitle === "Archive visit" && page.heldTies.length === 1, "given back")
            tryVerify(() => field() !== null && field().visible, 2000, "its title a field again")
            field().text = ""
            page.back()
            verify(!page.making)
            mock.made = []
            mock.noteTokens = []
        }

        // Let go after a while unseen (PageKeeper.qml): the note open given back when the page is
        // made again; never let go while its text holds words not saved, or a note is being made.
        function test_the_note_open_comes_back_and_unsaved_words_keep_the_page() {
            fakeWindow.compact = false
            openAt(1600)
            const state = page.keptState()
            compare([state.path, state.editing, state.query], ["Projects/Fernhill Library.md", false, ""], "the note open given")
            verify(!page.keepMade, "nothing to keep")
            page.open("")
            compare(page.keptState().path, "", "no note open: none given")
            page.restoreState(state)
            tryVerify(() => page.note !== null && page.path === "Projects/Fernhill Library.md", 2000, "opened again")
            // Its search words and its editor given back; then asked another note, it opens that.
            page.open("")
            page.restoreState(Object.assign({}, state, { query: "library", editing: true }))
            compare([page.query, mock.searched], ["library", "library"], "the search given back and asked")
            tryVerify(() => page.path === "Projects/Fernhill Library.md" && page.editing, 2000, "in the editor again")
            page.editing = false
            page.open("")
            compare(page.path, "", "asked something after: done")
            page.restoreState({ path: "", editing: false, reading: 0, query: "", list: 0 })
            page.open("Projects/Fernhill Library.md")
            compare(page.path, "Projects/Fernhill Library.md")
            page.dirty = true
            verify(page.keepMade, "words not saved keep the page")
            page.dirty = false
            page.making = true
            verify(page.keepMade, "a note being made keeps the page")
            page.making = false
            verify(!page.keepMade)
            // A note asked made waits for its answer (one that fails is given back with its title);
            // a folder to delete waits to learn what it holds.
            page.noteAsked = { "note-9": { openIt: false, title: "Plan", held: [] } }
            verify(page.keepMade, "a make asked keeps the page")
            page.noteAsked = ({})
            page.deleteAsked = { key: "note-folder-holds {}", path: "Projects" }
            verify(page.keepMade, "a folder's delete asked keeps the page")
            page.deleteAsked = null
            verify(!page.keepMade)
            // Its typed words its own to keep (PageKeeper.qml's `typedKept`), but a title being
            // changed in its card, not yet written.
            verify(page.typedKept(), "a note's words saved or held by the page")
            const frame = named(page, "noteFrame")
            // The title's field opened on the note's title, as `writeTitle` opens it.
            named(frame, "cardTitleField").text = frame.title
            frame.titleEditing = true
            verify(page.typedKept(), "the title's field open, unchanged")
            named(frame, "cardTitleField").text = "Another title"
            verify(!page.typedKept(), "a title being changed holds the page")
            frame.titleEditing = false
            verify(page.typedKept())
        }

        function test_on_a_phone_the_outline_folds_at_the_top_of_the_note() {
            fakeWindow.compact = true
            openAt(412)
            const fold = named(page, "outlineFold")
            verify(fold.visible && !fold.open, "folded")
            verify(!named(page, "outlineSide").visible)
            compare(headings(fold).length, 0)
            verify(fold.mapToItem(page, 0, 0).y < named(page, "noteReadView").mapToItem(page, 0, 0).y, "above the note's text")
            mouseClick(named(fold, "foldLine"))
            verify(fold.open)
            tryVerify(() => headings(fold).length === 7 && headings(fold)[6].width > 100, 2000, "laid out")
            const lines = headings(fold)
            const edge = rightOf(named(page, "notePanel"))
            for (const line of lines)
                verify(rightOf(line) <= edge + 0.5, "a heading ends at " + rightOf(line) + ", past " + edge)
            // A heading chosen: the fold closes, the note's text takes its room, at that heading.
            mouseClick(lines[4])
            tryVerify(() => !fold.open && named(page, "noteReadList").contentY > 0 && offTop("Opening hours") < 2, 2000, "at the heading: " + offTop("Opening hours"))
        }

        // Every control the Notes page shows says what it is to a screen reader (NameCheck.qml;
        // accessibility pass 1, December 2026).
        function test_every_control_named() {
            compare(names.unnamed(page), [])
        }
    }

    NameCheck {
        id: names
    }
}
