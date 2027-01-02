// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The letters' editor (docs/letters.md, "The editor in the window"): a
// written letter's header as a form in four headed sections (To, From,
// Letter, Page) or as the text it is, and its body as Markdown; beside it
// on a computer, under a "Page" tab on a phone, the page rendered shortly
// after the typing stops, and the remarks, one line each. The page is
// rendered into the cache (writing.rs, `preview`): nothing is written in the
// letters' folder until the editor leaves the letter, exports it, or marks
// it as sent. A sent letter shows read-only: it stays as it left.
//
// Its attachments (docs/letters.md, "Attachments") print after it: "Attach a
// file…" looks at each file chosen first, then asks once which pages of a
// PDF, what to do with pages of another size than the letter's paper
// (resize them, change the whole letter's paper, keep them), and whether
// pictures go one per page or on the fewest pages. Each attachment's line
// says what it is; a PDF's "Pages…" asks again, a picture's "Turn" turns it
// a quarter clockwise, "Remove" takes it off. A new letter is saved first,
// so that its files have a place beside it.
//
// Nothing asks to confirm or review; a remark is a line of text, with no
// count and no badge. No letter or digit key is a shortcut.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
// PdfView, on a phone: its file is in qml/android/, which only the module names.
import com.aurelienpierre.sioul

SafeDialog {
    id: editor

    // Sioul's backend (backend.rs), or a test's stand-in.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The window (main.qml), for the PDF viewer's links.
    property var window: null

    // The letter: its id ("" until a new one is first saved), its source as it stands.
    property string letterId: ""
    property string source: ""
    // The source's fingerprint as it was read or written last (writing.rs, `save`).
    property string stamp: ""
    // Another writer changed the letter: what became of the text, or that this is the newer one.
    property string elsewhere: ""
    property string letterState: "draft"
    property string pdf: ""
    // The folder of the person's own a new letter is made in ("" for none).
    property string folder: ""
    // What the form shows, and the body.
    property var fields: ({})
    property string body: ""
    // The header shown as the text it is, rather than as the form.
    property bool textMode: false
    // What went wrong last (a header that does not read, a save refused), said in one line.
    property string problem: ""
    // Closing it could not write it.
    property bool unwritten: false
    // The last writing failed, and `problem` says why; the header's text that did not read then.
    property bool notWritten: false
    property string unreadSource: ""
    // First written by itself: its files' name is not settled.
    property bool namedEarly: false
    property var remarks: []
    // Its attachments as the last render read them, each with its line (writing.rs, `preview`).
    property var attached: []
    // The page rendered last, in the cache.
    property string preview: ""
    // A page is being rendered; asked again meanwhile. `shownCount` counts the letters shown.
    property bool rendering: false
    property bool renderAgain: false
    property int shownCount: 0
    property bool dirty: false
    // On a phone: the page shown rather than the form.
    property bool showPage: false
    // The cards found for the recipient's field.
    property var found: []
    property var usual: ({ openings: [], closings: [], envelopes: [] })

    readonly property bool wide: editor.width >= 860
    readonly property bool frozen: editor.letterState !== "draft"
    // Files being attached off the window's thread (`actOff` "letter-attach"): the editor waits,
    // so that nothing typed meanwhile is lost under the source the answer brings.
    property bool attaching: false
    // The letter they go to, `{id, stamp}`, as it was last written.
    property var attachesTo: null
    // Acts whose answer the editor waits for, made off the window's thread (ActsOff.qml): a
    // file chosen looked at, files attached; a phone's document is copied first there.
    readonly property ActsOff actsOff: ActsOff {
        sioul: editor.sioul
    }
    readonly property string pageShown: editor.frozen ? editor.pdf : editor.preview
    // The "Mark as sent" card, for a test to fill.
    readonly property alias sentForm: sentDialog
    // The attachments' questions, for a test to answer.
    readonly property alias attachForm: attachDialog

    // Said when a letter was saved, so that the page lists it.
    signal saved(string id)
    // Said when a letter could not be read, and so was not opened.
    signal refused(string why)

    parent: Overlay.overlay
    modal: true
    width: editor.roomWidth - 2 * editor.safeGap
    height: editor.roomHeight - 2 * editor.safeGap
    padding: editor.theme.gap
    closePolicy: Popup.CloseOnEscape
    title: editor.fields.to_name ? editor.sioul.textWith("letter-editor-title", "to", editor.fields.to_name) : editor.sioul.text("letter-editor-title-new")

    // A letter of the list opened: its source read, its page rendered. One that can't be read is
    // not opened (`refused`), or stays as it is shown.
    function openLetter(id) {
        const shown = JSON.parse(editor.sioul.letterOpen(id))
        if ((shown.error || "") !== "") {
            if (editor.opened)
                editor.problem = shown.error
            else
                editor.refused(shown.error)
            return false
        }
        editor.show(id, shown)
        editor.open()
        return true
    }

    // A letter as `letterOpen` read it, in the place of the one before.
    function show(id, shown) {
        editor.begin(id)
        editor.letterState = shown.state || "draft"
        editor.pdf = shown.pdf || ""
        editor.stamp = shown.stamp || ""
        editor.load(shown.source || "")
        editor.dirty = false
    }

    // Nothing of the letter before stays, nor of its page still being rendered.
    function begin(id) {
        renderTimer.stop()
        editor.shownCount += 1
        editor.attaching = false
        editor.attachesTo = null
        editor.rendering = false
        editor.letterId = id
        editor.folder = ""
        editor.stamp = ""
        editor.elsewhere = ""
        editor.unwritten = false
        editor.notWritten = false
        editor.unreadSource = ""
        editor.namedEarly = false
        editor.problem = ""
        editor.attached = []
        editor.remarks = []
        editor.preview = ""
    }

    // A new letter, its fields given or none, its body given or empty.
    function newLetter(given, folder, body) {
        editor.begin("")
        editor.letterState = "draft"
        editor.pdf = ""
        editor.folder = folder || ""
        editor.load(editor.sioul.letterCompose("", JSON.stringify(given || {}), body || ""))
        editor.dirty = true
        editor.open()
    }

    // "Write again from this one": a new draft with the same header and body,
    // and copies of its attachments of its own; this one kept as it is. What its source says now,
    // typed as text or not: one whose header does not read is not copied.
    function copyLetter() {
        if (!editor.settled() || !editor.showForm())
            return
        const from = editor.letterId
        const attachments = (editor.fields.attachments || []).length > 0
        const fields = Object.assign({}, editor.fields)
        delete fields.id
        delete fields.date
        delete fields.attachments
        // Each letter is signed on its own.
        delete fields.signature_picture
        // What the first one answers has its answer.
        delete fields.answers
        editor.saved(editor.letterId)
        editor.newLetter(fields, "", editor.body)
        if (attachments && editor.save())
            editor.adopt(JSON.parse(editor.sioul.letterCopyAttachments(from, editor.letterId, editor.source)))
    }

    function load(text) {
        editor.source = text
        const read = JSON.parse(editor.sioul.letterFields(text))
        if (read.error !== "") {
            editor.problem = editor.sioul.textWith("letter-editor-unread", "line", String(read.line)) + " " + read.error
            editor.textMode = true
            // Nothing of a letter shown before.
            editor.fields = {}
            editor.body = ""
        } else {
            editor.fields = read.fields
            editor.body = read.body
            editor.textMode = false
        }
        const listed = (editor.fields.attachments || []).map(a => a.file)
        editor.attached = editor.attached.filter(a => listed.includes(a.file))
        editor.usual = JSON.parse(editor.sioul.letterUsual(editor.fields.format || ""))
        editor.render()
    }

    // One field of the form changed: the source written again over itself.
    function setField(key, value) {
        if (editor.frozen)
            return
        const changed = Object.assign({}, editor.fields)
        changed[key] = value
        editor.fields = changed
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(changed), editor.body)
        editor.dirty = true
        if (key === "format")
            editor.usual = JSON.parse(editor.sioul.letterUsual(value))
        renderTimer.restart()
    }

    function setBody(text) {
        if (editor.frozen || text === editor.body)
            return
        editor.body = text
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(editor.fields), text)
        editor.dirty = true
        renderTimer.restart()
    }

    // The whole source typed as text.
    function setSource(text) {
        if (editor.frozen || text === editor.source)
            return
        editor.source = text
        editor.dirty = true
        renderTimer.restart()
    }

    // Back to the form from the text: only when the header reads.
    function showForm() {
        const read = JSON.parse(editor.sioul.letterFields(editor.source))
        if (read.error !== "") {
            editor.problem = editor.sioul.textWith("letter-editor-unread", "line", String(read.line)) + " " + read.error
            return false
        }
        editor.fields = read.fields
        editor.body = read.body
        editor.problem = ""
        editor.textMode = false
        return true
    }

    // The page rendered off the window's thread, one at a time: what changed meanwhile is rendered
    // after it, and the page of a letter shown before counts for nothing.
    function render() {
        if (editor.rendering) {
            editor.renderAgain = true
            return
        }
        editor.rendering = true
        editor.renderAgain = false
        const count = editor.shownCount
        const said = editor.problem
        const asked = { id: editor.letterId, source: editor.source }
        editor.actsOff.act("letter-preview", asked, () => editor.sioul.letterPreview(asked.id, asked.source), made => {
            if (count !== editor.shownCount)
                return
            editor.rendering = false
            editor.rendered(made, said)
            if (editor.renderAgain)
                editor.render()
        })
    }

    // A page rendered, asked while `said` was the problem shown: one said since stays.
    function rendered(made, said) {
        editor.attached = made.attachments || []
        if (editor.frozen) {
            editor.remarks = []
            return
        }
        editor.preview = made.pdf || ""
        editor.remarks = made.remarks || []
        if ((made.error || "") !== "")
            editor.problem = made.error
        else if (!editor.textMode && !editor.notWritten && editor.problem === said)
            editor.problem = ""
    }

    // The draft written: its source and its PDF in the letters' folder. By itself (`quiet`), a
    // header typed as text that does not read yet is not said, until it stands as it was at the
    // time before; any other refusal is (a full disk): nothing of the letter would be kept.
    function save(quiet) {
        if (editor.frozen || !editor.dirty) {
            if (quiet !== true && !editor.frozen)
                editor.nameAfter()
            return true
        }
        const done = JSON.parse(editor.sioul.letterSave(editor.letterId, editor.source, editor.folder, editor.stamp))
        if (done.error !== "") {
            editor.stamp = done.stamp || editor.stamp
            const typing = quiet === true && done.unread === true && editor.unreadSource !== editor.source
            editor.unreadSource = done.unread === true ? editor.source : ""
            if (!typing) {
                editor.problem = done.error
                editor.notWritten = true
            }
            return false
        }
        if (editor.notWritten)
            editor.problem = ""
        editor.notWritten = false
        editor.unreadSource = ""
        // Made while its recipient may be half typed: named again once it is asked for.
        if (quiet === true && editor.letterId === "")
            editor.namedEarly = true
        if (editor.attachesTo !== null && editor.attachesTo.id === editor.letterId) {
            editor.attachesTo.id = done.id
            editor.attachesTo.stamp = done.stamp || ""
        }
        editor.letterId = done.id
        editor.pdf = done.pdf
        editor.stamp = done.stamp || ""
        if ((done.kept || "") !== "")
            editor.elsewhere = done.kept
        editor.dirty = false
        editor.saved(done.id)
        if (quiet !== true)
            editor.nameAfter()
        return true
    }

    // Saved, and what is shown is what its folder holds, before it is printed, sent or copied:
    // changed by another writer meanwhile, the letter shows as it is now, and nothing else is done.
    // `printed`: its PDF leaves, and is made again unless it just was: another device's source may
    // have come without it.
    function settled(printed) {
        const id = editor.letterId
        const fresh = editor.dirty
        if (!editor.save() || (id !== "" && editor.letterId !== id))
            return false
        if (editor.letterId === "")
            return true
        const now = JSON.parse(editor.sioul.letterOpen(editor.letterId))
        if ((now.error || "") !== "") {
            editor.problem = now.error
            return false
        }
        if ((now.stamp || "") === editor.stamp && now.state === editor.letterState) {
            if (printed !== true || fresh || editor.frozen)
                return true
            editor.dirty = true
            return editor.save()
        }
        editor.show(editor.letterId, now)
        // Its PDF made again from this source before it leaves.
        editor.dirty = !editor.frozen
        editor.elsewhere = editor.sioul.text("letter-editor-changed-elsewhere")
        return false
    }

    // The files of a letter first written by itself, named after its recipient as it is now.
    function nameAfter() {
        // Not while files are copied beside it, under its name as it was.
        if (!editor.namedEarly || editor.letterId === "" || editor.attaching)
            return
        const pdf = editor.sioul.letterNameAfter(editor.letterId)
        if (pdf === "")
            return
        editor.namedEarly = false
        editor.pdf = pdf
    }

    // Export: saved, then the PDF opened in the system's reader, to print it or keep a copy.
    function exportPdf() {
        if (!editor.settled(true) || editor.pdf === "")
            return
        Qt.openUrlExternally(editor.theme.fileUrl(editor.pdf))
    }

    function openFolder() {
        if (editor.pdf !== "")
            Qt.openUrlExternally(editor.theme.fileUrl(editor.pdf.replace(/[\\/][^\\/]*$/, "")))
    }

    // La Poste's page for an online registered letter, and the PDF's folder to drop it from.
    function sendOnline() {
        if (!editor.settled(true))
            return
        Qt.openUrlExternally(editor.sioul.letterLaPoste())
        editor.openFolder()
    }

    function backToDraft() {
        const wrong = editor.sioul.letterBackToDraft(editor.letterId)
        if (wrong !== "") {
            editor.problem = wrong
            return
        }
        editor.saved(editor.letterId)
        editor.openLetter(editor.letterId)
    }

    // A card picked for the recipient: its name and address written out in the letter.
    function pick(card) {
        const changed = Object.assign({}, editor.fields, { to_name: card.name, to_address: card.address, to_contact: card.contact })
        editor.fields = changed
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(changed), editor.body)
        editor.found = []
        editor.dirty = true
        renderTimer.restart()
    }

    // The recipients, what the form holds of the one it shows (`to_at`) put back among them.
    function recipients() {
        const all = (editor.fields.to || []).slice()
        const at = editor.fields.to_at || 0
        all[at] = Object.assign({}, all[at] || {}, { name: editor.fields.to_name || "", attention: editor.fields.to_attention || "", address: editor.fields.to_address || "", contact: editor.fields.to_contact || "" })
        return all
    }

    // The recipients as `all` now, the one at `at` in the form; the source written again.
    function showRecipient(all, at) {
        if (editor.frozen)
            return
        const shown = all[at] || {}
        const changed = Object.assign({}, editor.fields, { to: all, to_at: at, to_name: shown.name || "", to_attention: shown.attention || "", to_address: shown.address || "", to_contact: shown.contact || "", to_person: shown.person || "" })
        editor.fields = changed
        editor.found = []
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(changed), editor.body)
        editor.dirty = true
        renderTimer.restart()
    }

    // The header's fields read again from the source, the header typed as text included.
    function syncFields() {
        const read = JSON.parse(editor.sioul.letterFields(editor.source))
        if (read.error !== "")
            return false
        editor.fields = read.fields
        editor.body = read.body
        return true
    }

    // Files attached to a letter closed meanwhile, another one shown since: written in their own.
    function attachedLate(whose, source, made) {
        let error = made.error || ""
        if ((made.source || "") !== "" && made.source !== source) {
            const done = JSON.parse(editor.sioul.letterSave(whose.id, made.source, "", whose.stamp))
            // Changed meanwhile: kept in a draft of its own, said.
            error = done.error || error || done.kept || ""
            if (!done.error) {
                editor.saved(done.id)
                // The same one, opened again: as it is now.
                if (editor.opened && editor.letterId === whose.id && !editor.dirty)
                    editor.openLetter(whose.id)
            }
        }
        if (error !== "")
            editor.sioul.status = error
    }

    // A source an attachment's action changed (`{source, error}`): shown, then saved.
    function adopt(made) {
        if (made.error !== "") {
            editor.problem = made.error
            return false
        }
        editor.load(made.source)
        editor.dirty = true
        return editor.save()
    }

    // "Attach a file…": a new letter saved first, so that its files have a place beside it.
    function chooseFiles() {
        if (editor.frozen || (editor.letterId === "" && !editor.save()) || editor.letterId === "")
            return
        attachPicker.open()
    }

    // The sheet « How to communicate with me », its questions asked as a chosen file's.
    function attachSheet() {
        if (editor.frozen || (editor.letterId === "" && !editor.save()) || editor.letterId === "")
            return
        const id = editor.letterId
        phraseButton.printSheet(url => {
            if (editor.letterId === id)
                editor.lookAt([url])
        })
    }

    // A file being looked at, before its answer: its name alone.
    function lookPending(url) {
        const name = decodeURIComponent(url.slice(url.lastIndexOf("/") + 1)).replace("attached:", "")
        return { name: name, kind: "" }
    }

    // Files chosen: the questions asked once, each file looked at off the window's thread
    // (nothing copied yet), its questions shown when its answer comes.
    function lookAt(urls) {
        attachDialog.ask("attach", urls.map(url => ({ url: url, look: editor.lookPending(url), some: false, pages: "", fit: "resize", index: -1 })))
        for (let row = 0; row < urls.length; row++)
            attachDialog.lookAgain(row, "")
    }

    // A picture turned a quarter clockwise.
    function turn(index) {
        if (editor.frozen || !editor.syncFields())
            return
        const list = (editor.fields.attachments || []).map(a => Object.assign({}, a))
        if (index < 0 || index >= list.length)
            return
        list[index].turn = ((list[index].turn || 0) + 90) % 360
        editor.setField("attachments", list)
    }

    // An attachment taken off: its copy removed, the file it came from left where it is.
    function detach(file) {
        if (!editor.frozen && editor.settled())
            editor.adopt(JSON.parse(editor.sioul.letterDetach(editor.letterId, editor.source, file)))
    }

    // "Pages…" on a PDF attached: its pages and their size asked again.
    function editPages(index) {
        if (editor.frozen || !editor.syncFields())
            return
        const a = (editor.fields.attachments || [])[index]
        if (!a)
            return
        const url = "attached:" + a.file
        attachDialog.ask("edit", [{ url: url, look: editor.lookPending(url), some: (a.pages || "") !== "", pages: a.pages || "", fit: a.fit === "resize" ? "resize" : "keep", index: index }])
        attachDialog.lookAgain(0, a.pages || "")
    }

    // Closed by its button, Escape or the phone's Back: a letter that could not be written comes back
    // with why, and may then be closed without being saved; what was typed in holds the focus again.
    property Item typedIn: null
    readonly property Item focused: editor.contentItem ? editor.contentItem.Window.activeFocusItem : null
    onFocusedChanged: {
        for (let at = editor.focused; at !== null; at = at.parent)
            if (at === editor.contentItem)
                editor.typedIn = editor.focused
    }
    onClosed: {
        const id = editor.letterId
        const written = editor.save()
        editor.unwritten = !written
        // Kept as another letter, it shows once more with why.
        if (!written || (id !== "" && editor.letterId !== id))
            Qt.callLater(editor.openAgain)
    }
    function openAgain() {
        editor.open()
        if (editor.typedIn !== null)
            editor.typedIn.forceActiveFocus()
    }
    onDirtyChanged: {
        if (!editor.dirty)
            editor.unwritten = false
    }

    // Written every half minute, and as the app is put away: a phone may stop Sioul at any time then.
    Timer {
        interval: 30000
        repeat: true
        running: editor.opened && editor.dirty && !editor.frozen && !editor.attaching
        onTriggered: editor.save(true)
    }
    Connections {
        target: Application

        function onStateChanged() {
            if (editor.opened && (Application.state === Qt.ApplicationSuspended || Application.state === Qt.ApplicationHidden))
                editor.save(true)
        }
    }

    Timer {
        id: renderTimer

        interval: 300
        onTriggered: editor.render()
    }

    // One field of the form: its label, then a line or several. Given the
    // editor (`host`): an inline component does not see this file's ids.
    component Field: ColumnLayout {
        id: field

        required property var host
        required property string key
        required property string label
        property bool several: false
        property string hint: ""

        Layout.fillWidth: true
        spacing: field.host.theme.labelGap

        Label {
            Layout.fillWidth: true
            text: field.label
            textFormat: Text.PlainText
            color: field.host.theme.muted
            wrapMode: Text.Wrap
        }
        TextField {
            visible: !field.several
            objectName: "letterField_" + field.key
            Layout.fillWidth: true
            enabled: !field.host.frozen
            placeholderText: editor.theme.plain(field.hint)
            text: field.host.fields[field.key] !== undefined ? String(field.host.fields[field.key]) : ""
            onTextEdited: field.host.setField(field.key, text)
        }
        TextArea {
            visible: field.several
            objectName: "letterArea_" + field.key
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(implicitHeight, 3 * font.pixelSize * 1.6)
            enabled: !field.host.frozen
            wrapMode: TextEdit.Wrap
            placeholderText: editor.theme.plain(field.hint)
            text: field.host.fields[field.key] !== undefined ? String(field.host.fields[field.key]) : ""
            onTextChanged: if (activeFocus)
                field.host.setField(field.key, text)
        }
    }

    // A section's heading, as a modal card's.
    component Heading: Label {
        required property var host

        Layout.fillWidth: true
        Layout.topMargin: host.theme.sectionGap
        font.bold: true
        wrapMode: Text.Wrap
    }

    // Its title, then its actions on as many lines as the width takes (a phone's narrow screen).
    header: Pane {
        padding: editor.theme.gap

        ColumnLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            spacing: editor.theme.rowGap

            Label {
                Layout.fillWidth: true
                text: editor.title
                textFormat: Text.PlainText
                font.bold: true
                elide: Text.ElideRight
            }
            Flow {
                objectName: "letterActions"
                Layout.fillWidth: true
                spacing: editor.theme.rowGap

                Button {
                    objectName: "letterExport"
                    text: editor.sioul.text("letter-editor-export")
                    onClicked: editor.frozen ? Qt.openUrlExternally(editor.theme.fileUrl(editor.pdf)) : editor.exportPdf()
                }
                Button {
                    objectName: "letterMarkSent"
                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                    visible: !editor.frozen
                    text: editor.sioul.text("letter-editor-mark-sent")
                    onClicked: {
                        if (editor.settled())
                            sentDialog.open()
                    }
                }
                Button {
                    objectName: "letterBackToDraft"
                    visible: editor.frozen
                    flat: true
                    text: editor.sioul.text("letter-editor-back-to-draft")
                    onClicked: editor.backToDraft()
                }
                Button {
                    id: moreButton

                    objectName: "letterMore"
                    flat: true
                    text: editor.sioul.text("letter-editor-more")
                    onClicked: moreMenu.open()

                    SioulMenu {
                        id: moreMenu

                        y: moreButton.height

                        MenuItem {
                            text: editor.sioul.text("letter-editor-la-poste")
                            onTriggered: editor.sendOnline()
                        }
                        MenuItem {
                            enabled: editor.pdf !== ""
                            text: editor.sioul.text("letter-editor-open-folder")
                            onTriggered: editor.openFolder()
                        }
                        MenuItem {
                            objectName: "letterCopy"
                            text: editor.sioul.text("letter-editor-copy")
                            onTriggered: editor.copyLetter()
                        }
                    }
                }
                Button {
                    objectName: "letterCloseUnsaved"
                    visible: editor.unwritten
                    flat: true
                    text: editor.sioul.text("letter-editor-close-unsaved")
                    onClicked: {
                        editor.dirty = false
                        editor.close()
                    }
                }
                Button {
                    objectName: "letterClose"
                    flat: true
                    text: editor.sioul.text("letter-editor-close")
                    onClicked: editor.close()
                }
            }
        }
    }

    contentItem: ColumnLayout {
        enabled: !editor.attaching
        spacing: editor.theme.rowGap

        // A phone: the form or the page, one at a time.
        TabBar {
            objectName: "letterTabs"
            visible: !editor.wide
            Layout.fillWidth: true
            currentIndex: editor.showPage ? 1 : 0
            onCurrentIndexChanged: editor.showPage = currentIndex === 1

            TabButton {
                text: editor.sioul.text("letter-editor-write")
            }
            TabButton {
                text: editor.sioul.text("letter-editor-page")
            }
        }

        Label {
            objectName: "letterElsewhere"
            visible: editor.elsewhere !== ""
            Layout.fillWidth: true
            text: editor.elsewhere
            textFormat: Text.PlainText
            color: editor.theme.muted
            wrapMode: Text.Wrap
        }
        Label {
            objectName: "letterProblem"
            visible: editor.problem !== ""
            Layout.fillWidth: true
            text: editor.problem
            textFormat: Text.PlainText
            color: editor.theme.warm
            wrapMode: Text.Wrap
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: editor.theme.gap

            // The letter: the header as a form or as text, then the body.
            ScrollView {
                id: writePane

                objectName: "letterWrite"
                visible: editor.wide || !editor.showPage
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: editor.wide ? editor.width * 0.48 : editor.width
                contentWidth: availableWidth

                ColumnLayout {
                    width: writePane.availableWidth
                    spacing: editor.theme.rowGap

                    Label {
                        visible: editor.frozen
                        Layout.fillWidth: true
                        text: editor.sioul.text("letter-editor-frozen")
                        color: editor.theme.muted
                        wrapMode: Text.Wrap
                    }
                    Switch {
                        objectName: "letterAsText"
                        text: editor.sioul.text("letter-editor-as-text")
                        checked: editor.textMode
                        onToggled: {
                            if (checked)
                                editor.textMode = true
                            else if (!editor.showForm())
                                checked = true
                        }
                    }

                    // The whole source, header and body, as text.
                    TextArea {
                        objectName: "letterSource"
                        visible: editor.textMode
                        Layout.fillWidth: true
                        enabled: !editor.frozen
                        wrapMode: TextEdit.Wrap
                        font.family: "monospace"
                        text: editor.source
                        onTextChanged: if (activeFocus)
                            editor.setSource(text)
                    }

                    ColumnLayout {
                        visible: !editor.textMode
                        Layout.fillWidth: true
                        spacing: editor.theme.rowGap

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-to")
                        }
                        // Several: each one's name, the one in the form pressed down.
                        Flow {
                            id: recipientsRow

                            readonly property var all: editor.recipients()

                            visible: recipientsRow.all.length > 1
                            Layout.fillWidth: true
                            spacing: editor.theme.rowGap

                            Repeater {
                                model: recipientsRow.all.length > 1 ? recipientsRow.all.length : 0

                                delegate: Button {
                                    id: toOne

                                    required property int index
                                    readonly property var who: recipientsRow.all[toOne.index] || {}

                                    objectName: "letterTo" + toOne.index
                                    flat: true
                                    highlighted: toOne.index === (editor.fields.to_at || 0)
                                    enabled: !editor.frozen
                                    text: editor.theme.plain(toOne.who.name || toOne.who.attention || editor.sioul.text("letter-editor-recipient-new"))
                                    onClicked: editor.showRecipient(recipientsRow.all, toOne.index)
                                }
                            }
                        }
                        TextField {
                            objectName: "letterSearch"
                            visible: !editor.frozen
                            Layout.fillWidth: true
                            placeholderText: editor.sioul.text("letter-editor-search")
                            onTextEdited: editor.found = JSON.parse(editor.sioul.letterRecipients(text))
                        }
                        Repeater {
                            model: editor.found

                            delegate: Button {
                                required property var modelData

                                Layout.fillWidth: true
                                flat: true
                                text: editor.theme.plain(modelData.label)
                                onClicked: editor.pick(modelData)
                            }
                        }
                        Field {
                            host: editor
                            key: "to_name"
                            label: editor.sioul.text("letter-editor-name")
                        }
                        Field {
                            host: editor
                            key: "to_attention"
                            label: editor.sioul.text("letter-editor-attention")
                        }
                        Field {
                            host: editor
                            key: "to_address"
                            label: editor.sioul.text("letter-editor-address")
                            several: true
                        }
                        Button {
                            objectName: "letterToAdd"
                            visible: !editor.frozen && (editor.fields.to_name || "") !== ""
                            flat: true
                            text: editor.sioul.text("letter-editor-add-recipient")
                            ToolTip.visible: hovered
                            ToolTip.delay: 600
                            ToolTip.text: editor.sioul.text("letter-editor-add-recipient-help")
                            Accessible.description: editor.sioul.text("letter-editor-add-recipient-help")
                            onClicked: {
                                const all = editor.recipients()
                                editor.showRecipient(all.concat([{}]), all.length)
                            }
                        }
                        Button {
                            objectName: "letterToRemove"
                            visible: !editor.frozen && recipientsRow.all.length > 1
                            flat: true
                            text: editor.sioul.text("letter-editor-remove-recipient")
                            onClicked: editor.showRecipient(editor.recipients().filter((_, at) => at !== (editor.fields.to_at || 0)), 0)
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-from")
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-from-help")
                            color: editor.theme.muted
                            wrapMode: Text.Wrap
                        }
                        Field {
                            host: editor
                            key: "from_name"
                            label: editor.sioul.text("letter-editor-name")
                        }
                        Field {
                            host: editor
                            key: "from_address"
                            label: editor.sioul.text("letter-editor-address")
                            several: true
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-letter")
                        }
                        Field {
                            host: editor
                            key: "subject"
                            label: editor.sioul.text("letter-editor-subject")
                        }
                        Field {
                            host: editor
                            key: "place"
                            label: editor.sioul.text("letter-editor-place")
                        }
                        Field {
                            host: editor
                            key: "date"
                            label: editor.sioul.text("letter-editor-date")
                            hint: editor.sioul.text("letter-editor-date-hint")
                        }
                        Field {
                            host: editor
                            key: "our_ref"
                            label: editor.sioul.text("letter-editor-our-ref")
                        }
                        Field {
                            host: editor
                            key: "your_ref"
                            label: editor.sioul.text("letter-editor-your-ref")
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-opening")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            objectName: "letterOpening"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            editable: true
                            model: (editor.usual.openings || []).map(words => editor.theme.plain(words))
                            editText: editor.fields.opening || ""
                            // The words as Sioul gave them, never as drawn (a "<" drawn with a word joiner after it).
                            onActivated: index => editor.setField("opening", (editor.usual.openings || [])[index] || currentText)
                            onAccepted: editor.setField("opening", editText)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-closing")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            objectName: "letterClosing"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            editable: true
                            model: (editor.usual.closings || []).map(words => editor.theme.plain(words))
                            editText: editor.fields.closing || ""
                            // The words as Sioul gave them, never as drawn (a "<" drawn with a word joiner after it).
                            onActivated: index => editor.setField("closing", (editor.usual.closings || [])[index] || currentText)
                            onAccepted: editor.setField("closing", editText)
                        }
                        Field {
                            host: editor
                            key: "signature"
                            label: editor.sioul.text("letter-editor-signature")
                            several: true
                        }
                        WrapCheckBox {
                            objectName: "letterSignaturePicture"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            text: editor.sioul.text("letter-editor-signature-picture")
                            checked: editor.fields.signature_picture === true
                            onToggled: editor.setField("signature_picture", checked)
                        }
                        WrapCheckBox {
                            objectName: "letterRegistered"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            text: editor.sioul.text("letter-editor-registered")
                            checked: editor.fields.registered === true
                            onToggled: editor.setField("registered", checked)
                        }
                        Field {
                            host: editor
                            key: "enclosures"
                            label: editor.sioul.text("letter-editor-enclosures")
                            several: true
                        }
                        Field {
                            host: editor
                            key: "cc"
                            label: editor.sioul.text("letter-editor-cc")
                            several: true
                        }
                        Field {
                            host: editor
                            key: "ps"
                            label: editor.sioul.text("letter-editor-ps")
                            several: true
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-page-section")
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-format")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            objectName: "letterFormat"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            textRole: "label"
                            valueRole: "id"
                            model: [{ id: "", label: editor.sioul.text("letter-editor-default") }, { id: "fr", label: editor.sioul.text("letter-editor-format-fr") }, { id: "us", label: editor.sioul.text("letter-editor-format-us") }, { id: "us-modified", label: editor.sioul.text("letter-editor-format-us-modified") }]
                            currentIndex: Math.max(0, ["", "fr", "us", "us-modified"].indexOf(editor.fields.format || ""))
                            onActivated: editor.setField("format", currentValue)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-envelope")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            id: envelopeBox

                            readonly property var choices: [{ id: "", name: editor.sioul.text("letter-editor-default") }].concat(editor.usual.envelopes || []).concat([{ id: "none", name: editor.sioul.text("letter-editor-envelope-none") }])

                            objectName: "letterEnvelope"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            textRole: "name"
                            valueRole: "id"
                            model: envelopeBox.choices.map(choice => Object.assign({}, choice, { name: editor.theme.plain(choice.name) }))
                            currentIndex: Math.max(0, envelopeBox.choices.findIndex(e => e.id === (editor.fields.envelope || "")))
                            onActivated: editor.setField("envelope", currentValue)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-size")
                            color: editor.theme.muted
                        }
                        SpinBox {
                            objectName: "letterSize"
                            enabled: !editor.frozen
                            from: 8
                            to: 12
                            value: editor.fields.font_size >= 8 ? editor.fields.font_size : 11
                            onValueModified: editor.setField("font_size", value)
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-body")
                        }
                        PhraseButton {
                            id: phraseButton

                            sioul: editor.sioul
                            theme: editor.theme
                            enabled: !editor.frozen
                            about: ({ name: editor.fields.to_name || "" })
                            onPicked: (text, toFill) => {
                                const at = letterBody.cursorPosition
                                editor.setBody(editor.body.slice(0, at) + text + editor.body.slice(at))
                                phraseButton.stand(letterBody, at, text, toFill)
                            }
                            onFailed: problem => editor.problem = problem
                        }
                        // What the page prints: neither boxes to tick nor words struck through.
                        MarkdownBar {
                            Layout.fillWidth: true
                            sioul: editor.sioul
                            theme: editor.theme
                            field: letterBody
                            without: ["tick", "strike"]
                        }
                        MarkdownField {
                            id: letterBody

                            // The body as the editor holds it, when something else than this field changed it.
                            function follow() {
                                if (letterBody.written() !== editor.body)
                                    letterBody.show(editor.body)
                            }

                            objectName: "letterBody"
                            theme: editor.theme
                            finishes: false
                            Layout.fillWidth: true
                            // Its own width, not its text's: it wraps on a phone.
                            Layout.preferredWidth: 120
                            Layout.preferredHeight: Math.max(implicitHeight, 12 * font.pixelSize * 1.6)
                            enabled: !editor.frozen
                            placeholderText: editor.sioul.text("letter-editor-body-hint")
                            onTextChanged: if (!letterBody.showing)
                                editor.setBody(letterBody.written())
                            Component.onCompleted: letterBody.follow()

                            Connections {
                                target: editor

                                function onBodyChanged() {
                                    letterBody.follow()
                                }
                            }
                        }
                    }

                    // The attachments, printed after the letter in this order: each its name, what it is, its actions.
                    Heading {

                        host: editor
                        text: editor.sioul.text("letter-editor-attachments")
                    }
                    Label {
                        objectName: "letterAttachmentsNone"
                        visible: editor.attached.length === 0
                        Layout.fillWidth: true
                        text: editor.sioul.text("letter-editor-attachments-none")
                        color: editor.theme.muted
                        wrapMode: Text.Wrap
                    }
                    Repeater {
                        model: editor.attached

                        delegate: ColumnLayout {
                            id: attachedRow

                            required property var modelData
                            required property int index

                            objectName: "letterAttachment_" + attachedRow.index
                            Layout.fillWidth: true
                            spacing: editor.theme.labelGap

                            Label {
                                Layout.fillWidth: true
                                text: attachedRow.modelData.file
                                textFormat: Text.PlainText
                                font.bold: true
                                elide: Text.ElideMiddle
                            }
                            Label {
                                objectName: "letterAttachmentSaid"
                                Layout.fillWidth: true
                                text: attachedRow.modelData.said || ""
                                textFormat: Text.PlainText
                                color: attachedRow.modelData.kind === "missing" || attachedRow.modelData.kind === "unread" ? editor.theme.warm : editor.theme.muted
                                wrapMode: Text.Wrap
                            }
                            Flow {
                                visible: !editor.frozen
                                Layout.fillWidth: true
                                spacing: editor.theme.rowGap

                                Button {
                                    objectName: "letterAttachmentPages"
                                    visible: attachedRow.modelData.kind === "pdf"
                                    text: editor.sioul.text("letter-editor-attachment-pages")
                                    Accessible.description: attachedRow.modelData.file
                                    onClicked: editor.editPages(attachedRow.index)
                                }
                                Button {
                                    objectName: "letterAttachmentTurn"
                                    visible: attachedRow.modelData.kind === "picture"
                                    text: editor.sioul.text("letter-editor-attachment-turn")
                                    Accessible.description: editor.sioul.text("letter-editor-attachment-turn-about")
                                    onClicked: editor.turn(attachedRow.index)
                                }
                                Button {
                                    objectName: "letterAttachmentRemove"
                                    flat: true
                                    text: editor.sioul.text("letter-editor-attachment-remove")
                                    Accessible.description: editor.sioul.text("letter-editor-attachment-remove-about")
                                    onClicked: editor.detach(attachedRow.modelData.file)
                                }
                            }
                        }
                    }
                    Button {
                        objectName: "letterAttach"
                        visible: !editor.frozen
                        text: editor.sioul.text(editor.attaching ? "import-reading" : "letter-editor-attach")
                        icon.name: "mail-attachment"
                        onClicked: editor.chooseFiles()
                    }
                    // The sheet « How to communicate with me », printed after the letter as its other files.
                    Button {
                        objectName: "letterAttachSheet"
                        visible: !editor.frozen && phraseButton.sheet
                        flat: true
                        text: editor.sioul.text("written-attach-sheet")
                        icon.name: "list-add"
                        onClicked: editor.attachSheet()
                    }
                }
            }

            // The page, and the remarks under it.
            ColumnLayout {
                objectName: "letterPage"
                visible: editor.wide || editor.showPage
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: editor.wide ? editor.width * 0.48 : editor.width
                spacing: editor.theme.rowGap

                Loader {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    active: editor.pageShown !== ""
                    sourceComponent: PdfView {
                        source: editor.theme.fileUrl(editor.pageShown)
                        sioul: editor.sioul
                        theme: editor.theme
                        window: editor.window
                    }
                }
                Button {
                    objectName: "letterOpenPdf"
                    visible: editor.pageShown !== ""
                    flat: true
                    text: editor.sioul.text("letter-editor-open-pdf")
                    onClicked: Qt.openUrlExternally(editor.theme.fileUrl(editor.pageShown))
                }
                Repeater {
                    model: editor.remarks

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    // PDF and pictures, several at once; each looked at before anything is copied.
    FileDialog {
        id: attachPicker

        title: editor.sioul.text("letter-editor-attach-title")
        fileMode: FileDialog.OpenFiles
        nameFilters: [editor.sioul.text("letter-editor-attach-filter") + " (*.pdf *.png *.jpg *.jpeg *.webp *.gif)"]
        onAccepted: editor.lookAt(Array.from(attachPicker.selectedFiles, f => f.toString()))
    }

    // The questions asked when files are attached, or again for a PDF's pages:
    // which pages, what to do with pages of another size than the letter's
    // paper, pictures one per page or on the fewest pages. One card, calm,
    // the usual answer chosen; each answer a radio button in its group.
    SafeDialog {
        id: attachDialog

        // "attach": files chosen; "edit": a PDF attached, its pages asked again.
        property string mode: "attach"
        // How many pictures were chosen, and whether they go on the fewest pages.
        property int pictures: 0
        property bool packed: false
        // The person chose how pictures are laid: the answers that come no longer choose it.
        property bool packedChosen: false
        // Each ask a round of its own: an answer of an earlier round is not this one's.
        property int round: 0
        property int looks: 0
        // A file still being looked at: the dialog's main button waits.
        property bool reading: false
        readonly property alias askedModel: askedFiles

        objectName: "letterAttachDialog"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(520, (parent ? attachDialog.roomWidth : 520) - 2 * editor.theme.gap)
        height: Math.min(implicitHeight, (parent ? attachDialog.roomHeight : 800) - 2 * editor.theme.gap)
        title: editor.sioul.text("letter-editor-attach-title")

        function ask(mode, items) {
            attachDialog.mode = mode
            attachDialog.round += 1
            attachDialog.packedChosen = false
            askedFiles.clear()
            for (const item of items)
                askedFiles.append({ url: item.url, lookJson: JSON.stringify(item.look), some: item.some, pages: item.pages, fit: item.fit, place: item.index, reading: false, ticket: 0 })
            attachDialog.recount()
            attachDialog.open()
        }

        // The pictures counted from the looks come; laid on the fewest pages when there are
        // several, unless the person chose.
        function recount() {
            let pictures = 0
            let reading = false
            for (let i = 0; i < askedFiles.count; i++) {
                if (JSON.parse(askedFiles.get(i).lookJson).kind === "picture")
                    pictures += 1
                reading = reading || askedFiles.get(i).reading
            }
            attachDialog.reading = reading
            attachDialog.pictures = pictures
            if (!attachDialog.packedChosen)
                attachDialog.packed = pictures > 1
        }

        // One file looked at off the window's thread (`actOff` "letter-look") with its pages
        // `pages` kept; the answer replaces its look if it is still the last one asked.
        function lookAgain(row, pages) {
            attachDialog.looks += 1
            const ticket = attachDialog.looks
            const round = attachDialog.round
            const url = askedFiles.get(row).url
            askedFiles.setProperty(row, "reading", true)
            askedFiles.setProperty(row, "ticket", ticket)
            attachDialog.reading = true
            const asked = { id: editor.letterId, source: editor.source, url: url, pages: pages }
            editor.actsOff.act("letter-look", asked, () => editor.sioul.letterLook(asked.id, asked.source, url, pages), look => {
                if (round !== attachDialog.round || row >= askedFiles.count || askedFiles.get(row).ticket !== ticket)
                    return
                askedFiles.setProperty(row, "lookJson", JSON.stringify(look))
                askedFiles.setProperty(row, "reading", false)
                attachDialog.recount()
            })
        }

        // One file's pages changed: looked at again, its sizes said anew.
        function pagesOf(row, some, pages) {
            askedFiles.setProperty(row, "some", some)
            askedFiles.setProperty(row, "pages", pages)
            attachDialog.lookAgain(row, some ? pages : "")
        }

        // The stand-in's door (a stand-in without `actOff`): each file attached in turn, on the
        // source the one before gave, as `chosen_act_made` "letter-attach" does.
        function attachEach(asked) {
            let source = asked.source
            for (const item of asked.items) {
                const made = JSON.parse(editor.sioul.letterAttach(asked.id, source, item.url, JSON.stringify(item.options)))
                if (made.error !== "")
                    return JSON.stringify({ source: source, error: made.error })
                source = made.source
            }
            return JSON.stringify({ source: source, error: "" })
        }

        function confirm() {
            if (attachDialog.reading)
                return
            const items = []
            for (let i = 0; i < askedFiles.count; i++)
                items.push(Object.assign({}, askedFiles.get(i), { look: JSON.parse(askedFiles.get(i).lookJson) }))
            const paper = items.find(i => i.fit === "paper" && i.look.other)
            if (paper)
                editor.setField("paper", paper.look.other)
            attachDialog.close()
            if (attachDialog.mode === "edit") {
                if (!editor.syncFields())
                    return
                const list = (editor.fields.attachments || []).map(a => Object.assign({}, a))
                for (const item of items) {
                    if (item.place >= 0 && item.place < list.length) {
                        list[item.place].pages = item.some ? item.pages.trim() : ""
                        list[item.place].fit = item.fit === "resize" ? "resize" : ""
                    }
                }
                editor.setField("attachments", list)
                editor.save()
                return
            }
            const attached = []
            for (const item of items) {
                if (item.look.kind !== "pdf" && item.look.kind !== "picture")
                    continue
                const pdf = item.look.kind === "pdf"
                attached.push({ url: item.url, options: { pages: pdf && item.some ? item.pages.trim() : "", fit: pdf && item.fit === "resize" ? "resize" : "", layout: !pdf && attachDialog.packed ? "packed" : "" } })
            }
            // Copied off the window's thread, the editor waiting; the first that fails stops the
            // rest, the ones before kept and the problem said.
            const asked = { id: editor.letterId, source: editor.source, items: attached }
            const count = editor.shownCount
            const whose = { id: asked.id, stamp: editor.stamp }
            editor.attaching = true
            editor.attachesTo = whose
            editor.actsOff.act("letter-attach", asked, () => attachDialog.attachEach(asked), made => {
                if (count !== editor.shownCount) {
                    editor.attachedLate(whose, asked.source, made)
                    return
                }
                editor.attaching = false
                editor.attachesTo = null
                editor.adopt({ source: made.source || asked.source, error: "" })
                if ((made.error || "") !== "")
                    editor.problem = made.error
            })
        }

        ListModel {
            id: askedFiles
        }

        header: DialogHead {
            sioul: editor.sioul
            theme: editor.theme
            title: attachDialog.title
            closes: false
        }

        contentItem: ScrollView {
            id: attachScroll

            contentWidth: availableWidth

            ColumnLayout {
                width: attachScroll.availableWidth
                spacing: editor.theme.rowGap

                Repeater {
                    model: askedFiles

                    delegate: ColumnLayout {
                        id: asked

                        required property int index
                        required property string url
                        required property string lookJson
                        required property bool some
                        required property string pages
                        required property string fit
                        required property bool reading
                        readonly property var look: JSON.parse(asked.lookJson)
                        readonly property bool pdf: asked.look.kind === "pdf"
                        readonly property bool differs: asked.pdf && (asked.look.differ || []).length > 0

                        Layout.fillWidth: true
                        spacing: editor.theme.labelGap

                        ButtonGroup {
                            id: pagesGroup
                        }
                        ButtonGroup {
                            id: fitGroup
                        }
                        Label {
                            Layout.fillWidth: true
                            text: asked.look.name || ""
                            textFormat: Text.PlainText
                            font.bold: true
                            wrapMode: Text.Wrap
                        }
                        Label {
                            objectName: "letterAttachReading"
                            visible: asked.reading
                            Layout.fillWidth: true
                            text: editor.sioul.text("import-reading")
                            color: editor.theme.muted
                        }
                        Label {
                            objectName: "letterAttachUnread"
                            visible: !asked.reading && !asked.pdf && asked.look.kind !== "picture"
                            Layout.fillWidth: true
                            text: asked.look.error ? asked.look.error : editor.sioul.textWith("letter-attach-unread", "name", asked.look.name || "")
                            textFormat: Text.PlainText
                            color: editor.theme.warm
                            wrapMode: Text.Wrap
                        }
                        Label {
                            visible: asked.pdf
                            Layout.fillWidth: true
                            text: editor.sioul.textCounted("letter-attach-pages-count", asked.look.pages_in_file || 0)
                            color: editor.theme.muted
                        }
                        RadioButton {
                            objectName: "letterAttachAllPages"
                            visible: asked.pdf && asked.look.pages_in_file > 1
                            ButtonGroup.group: pagesGroup
                            text: editor.sioul.text("letter-attach-all-pages")
                            checked: !asked.some
                            onClicked: attachDialog.pagesOf(asked.index, false, asked.pages)
                        }
                        RadioButton {
                            objectName: "letterAttachSomePages"
                            visible: asked.pdf && asked.look.pages_in_file > 1
                            ButtonGroup.group: pagesGroup
                            text: editor.sioul.text("letter-attach-some-pages")
                            checked: asked.some
                            onClicked: attachDialog.pagesOf(asked.index, true, asked.pages)
                        }
                        FormField {
                            objectName: "letterAttachPages"
                            visible: asked.pdf && asked.some
                            Layout.fillWidth: true
                            placeholderText: editor.sioul.text("letter-attach-pages-hint")
                            given: [asked.pages]
                            Accessible.name: editor.sioul.text("letter-attach-some-pages")
                            onEditingFinished: attachDialog.pagesOf(asked.index, true, text)
                        }
                        // Pages of another size than the letter's paper: resized, the letter's paper changed, or kept.
                        Label {
                            objectName: "letterAttachSize"
                            visible: asked.differs
                            Layout.fillWidth: true
                            text: asked.look.size_line || ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                        }
                        RadioButton {
                            objectName: "letterAttachResize"
                            visible: asked.differs
                            ButtonGroup.group: fitGroup
                            text: editor.theme.plain(asked.look.resize || "")
                            checked: asked.fit === "resize"
                            onClicked: askedFiles.setProperty(asked.index, "fit", "resize")
                        }
                        RadioButton {
                            objectName: "letterAttachChangePaper"
                            visible: asked.differs && (asked.look.change || "") !== ""
                            ButtonGroup.group: fitGroup
                            text: editor.theme.plain(asked.look.change || "")
                            checked: asked.fit === "paper"
                            onClicked: askedFiles.setProperty(asked.index, "fit", "paper")
                        }
                        WrapRadioButton {
                            objectName: "letterAttachKeep"
                            Layout.fillWidth: true
                            visible: asked.differs
                            ButtonGroup.group: fitGroup
                            text: editor.sioul.text("letter-attach-keep")
                            checked: asked.fit === "keep"
                            onClicked: askedFiles.setProperty(asked.index, "fit", "keep")
                        }
                        Label {
                            objectName: "letterAttachAnnotations"
                            visible: asked.pdf && asked.look.annotations === true
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-attach-annotations")
                            color: editor.theme.warm
                            wrapMode: Text.Wrap
                        }
                    }
                }

                // The pictures chosen: one per page, or on the fewest pages to spare paper.
                ColumnLayout {
                    visible: attachDialog.pictures > 0
                    Layout.fillWidth: true
                    spacing: editor.theme.labelGap

                    ButtonGroup {
                        id: layoutGroup
                    }
                    Label {
                        Layout.fillWidth: true
                        text: editor.sioul.textCounted("letter-attach-pictures", attachDialog.pictures)
                        font.bold: true
                    }
                    RadioButton {
                        objectName: "letterAttachOnePerPage"
                        ButtonGroup.group: layoutGroup
                        text: editor.sioul.text("letter-attach-one-per-page")
                        checked: !attachDialog.packed
                        onClicked: {
                            attachDialog.packedChosen = true
                            attachDialog.packed = false
                        }
                    }
                    WrapRadioButton {
                        objectName: "letterAttachFewest"
                        Layout.fillWidth: true
                        ButtonGroup.group: layoutGroup
                        text: editor.sioul.text("letter-attach-fewest")
                        checked: attachDialog.packed
                        onClicked: {
                            attachDialog.packedChosen = true
                            attachDialog.packed = true
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: editor.sioul.text("letter-attach-upright")
                        color: editor.theme.muted
                        wrapMode: Text.Wrap
                    }
                }

            }
        }

        footer: DialogFoot {
            sioul: editor.sioul
            theme: editor.theme
            mainName: "letterAttachConfirm"
            mainEnabled: !attachDialog.reading
            mainText: editor.sioul.text(attachDialog.mode === "edit" ? "letter-attach-apply" : "letter-attach-confirm")
            onAccepted: attachDialog.confirm()
            onRejected: attachDialog.close()
        }
    }

    // "Mark as sent": the day, how it went, a tracking number; then it stays as it left.
    SafeDialog {
        id: sentDialog

        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(440, (parent ? sentDialog.roomWidth : 440) - 2 * editor.theme.gap)
        title: editor.sioul.text("letter-editor-mark-sent")

        header: DialogHead {
            sioul: editor.sioul
            theme: editor.theme
            title: sentDialog.title
            closes: false
        }

        contentItem: ScrollView {
            id: sentDialogScroll

            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: sentDialogScroll.availableWidth
                spacing: editor.theme.rowGap

                Label {
                    text: editor.sioul.text("letter-editor-sent-day")
                }
                TextField {
                    id: sentDay

                    objectName: "letterSentDay"
                    Layout.fillWidth: true
                    text: Qt.formatDate(new Date(), "yyyy-MM-dd")
                }
                Label {
                    text: editor.sioul.text("letter-editor-sent-how")
                }
                ComboBox {
                    id: sentHow

                    objectName: "letterSentHow"
                    Layout.fillWidth: true
                    textRole: "label"
                    valueRole: "id"
                    model: ["post", "registered", "hand", "email", "online"].map(h => ({ id: h, label: editor.sioul.text("letter-how-" + h) }))
                }
                Label {
                    text: editor.sioul.text("letter-editor-sent-tracking")
                }
                TextField {
                    id: sentTracking

                    objectName: "letterSentTracking"
                    Layout.fillWidth: true
                }
                Label {
                    id: sentProblem

                    visible: text !== ""
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    color: editor.theme.warm
                    wrapMode: Text.Wrap
                }
            }
        }

        function confirm() {
            // Changed by another writer while the day was typed: shown as it is now, still a draft.
            if (!editor.settled()) {
                sentDialog.close()
                return
            }
            const wrong = editor.sioul.letterMarkSent(editor.letterId, sentDay.text, sentHow.currentValue, sentTracking.text)
            if (wrong !== "") {
                sentProblem.text = wrong
                return
            }
            sentProblem.text = ""
            sentDialog.close()
            editor.saved(editor.letterId)
            editor.openLetter(editor.letterId)
        }

        footer: DialogFoot {
            sioul: editor.sioul
            theme: editor.theme
            mainName: "letterSentConfirm"
            mainText: editor.sioul.text("letter-editor-mark-sent-save")
            onAccepted: sentDialog.confirm()
            onRejected: sentDialog.close()
        }
    }
}
