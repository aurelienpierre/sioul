// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Writing a message, in Markdown. In view: to whom, the subject, the text,
// "Attach" and "Send". Cc and Bcc are folded, the sending account shows only
// when you have several. Everything is saved as you type, so closing it
// loses nothing: the draft waits in Drafts. "Send" waits ten seconds with
// "Undo" in the main window before the message leaves. A message your
// security key signs is signed here first, at Send, with its PIN and maybe a
// touch (SecurityKeyBand.qml); the ten seconds come after.
//
// What is written, not where: on a computer a window of its own holds it
// (ComposeWindow.qml); on a phone it covers the main window's pages
// (main.qml, `openDraft`), so that a phone's Sioul never has a second
// window (Qt for Android called a window already gone as Sioul was left from
// the recent apps with drafts open: docs/android.md, "One window").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: compose

    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    required property string draftId
    // In front of the other drafts (a phone's, all in the main window): its keys work.
    property bool front: true
    property var draft: JSON.parse(compose.sioul.draft(compose.draftId) || "null")
    property bool previewing: false
    property bool copiesShown: compose.draft !== null && (compose.draft.cc !== "" || compose.draft.bcc !== "")
    // "Saved at 14:02", or what stops sending.
    property string note: ""
    // The files shown attached (a chip each), as last read.
    readonly property int attachedCount: attachments.count
    property bool problem: false
    // Sent or discarded: the main window says it, with "Undo".
    property bool leaving: false
    // The address it leaves from, with its signature (mail.rs, `SenderView`).
    readonly property var sender: compose.draft ? (compose.draft.accounts.find(a => a.id === (compose.draft.accounts.length > 1 ? from.currentValue : compose.draft.account)) || null) : null
    // Its signature goes below the text when the message is sent: drawn there, never typed.
    property bool signatureBelow: compose.draft !== null && compose.draft.signature_below === true
    // "below", "in-text" or "attached" (a forward's).
    property string originalGoes: compose.draft ? compose.draft.original_goes || "below" : "below"
    readonly property string originalSaid: !compose.draft ? "" : compose.originalGoes === "in-text" ? compose.draft.in_text : compose.originalGoes === "attached" ? compose.draft.attached : compose.signatureShown ? compose.draft.then : compose.draft.below
    readonly property bool hasSignature: compose.sender !== null && compose.sender.has_signature === true
    readonly property bool signatureShown: compose.signatureBelow && compose.hasSignature
    // What OpenPGP allows: signing with your key, encrypting to every recipient's.
    property var protection: compose.draft ? compose.draft.protection : ({ can_sign: false, can_encrypt: false, missing: [] })
    // The security key that signs for this address has an expired certificate.
    readonly property bool expired: compose.protection.expired !== undefined && compose.protection.expired !== ""
    // This device cannot use the security key that signs for this address yet (a phone): why "Sign" is off.
    readonly property string signNotHere: compose.protection.sign_not_here || ""
    // Encrypted while your own certificate cannot take it: you would not read your sent copy.
    readonly property string selfCopy: compose.protection.self_copy || ""
    // The copy of the message answered or forwarded is encrypted: unencrypted, a reply goes without its quote, a forward not at all.
    readonly property string sealedQuote: compose.protection.sealed_quote || ""
    // Encrypted with Bcc recipients: every recipient sees which keys it was encrypted to.
    readonly property string bccSeen: compose.protection.bcc_seen || ""
    // Signed or encrypted with S/MIME rather than OpenPGP: said under the boxes.
    readonly property string withSmime: compose.protection.smime || ""
    // At Send, the security key signs (else it only opens the encrypted message answered, for its quote).
    property bool keySigns: true
    // Send pressed, its answer not come yet (the drafts' line: after the draft's own writes).
    property bool sending: false
    // Files attached here and not written yet: « Attaching the file… » meanwhile (review 11 R11-1).
    property int attachWaiting: 0
    // "Attaching 2 files…" while files shared from another application are copied (outside.rs),
    // until they came (`onDraftFilesArrived`).
    property string sharedAttaching: compose.draft && compose.draft.attaching ? compose.draft.attaching : ""
    // Files attached here, still being written: said first, then the shared ones still coming.
    // Two texts, so that a dialog's file written never hides the shared files still copied
    // (review 12 R12-8: one text assigned by hand lost its binding to the draft's).
    readonly property string ownAttaching: compose.attachWaiting > 0 ? compose.sioul.textWith("compose-attaching", "count", String(compose.attachWaiting)) : ""
    readonly property string attaching: compose.ownAttaching !== "" ? compose.ownAttaching : compose.sharedAttaching
    // Under the text: files still coming, until they are there, unless something stops
    // sending; else the last save or what stops sending; else how to write in Markdown.
    readonly property string said: compose.attaching !== "" && !compose.problem ? compose.attaching : (compose.note !== "" ? compose.note : compose.sioul.text("ui-markdown-hint"))
    // Whose keys are missing to encrypt: "No key for …".
    readonly property string keysMissing: compose.protection.missing.length > 0 ? compose.sioul.textWith("ui-no-key-for", "addresses", compose.protection.missing.join(", ")) : ""
    // Too narrow for the buttons under the text in one row with a little of the note
    // beside them (a phone): the note goes on a line of its own, the buttons on two
    // rows, Delete and Send on the right of the second. Every button is a fixed
    // width in a layout: in one row they would widen the whole window's column past
    // the screen, the fields and the text with it.
    readonly property bool narrow: frame.width - 2 * compose.theme.gap < actions.implicitWidth + discardButton.implicitWidth + sendButton.implicitWidth + 3 * 8 + 48
    // The note whole between the buttons; else on its line above them, whole too
    // (the Markdown hint was cut to "Markdown: …" between them on a computer).
    readonly property bool saidBetween: !compose.narrow && frame.width - 2 * compose.theme.gap - (actions.implicitWidth + discardButton.implicitWidth + sendButton.implicitWidth + 3 * 8) >= Math.ceil(saidWords.advanceWidth) + 2

    // The window's font, as its controls take it, for the preview's text (a TextEdit, not a control).
    Label {
        id: windowFont

        visible: false
    }

    TextMetrics {
        id: saidWords

        font.pixelSize: 13
        text: compose.said
    }

    signal finished(string id)

    // The text as written, its no-break spaces kept (`body.text` gives each as a space).
    function words(): string {
        return body.written()
    }

    // What is written, as the backend saves it.
    function edit() {
        return JSON.stringify({
            id: compose.draftId,
            account: compose.draft && compose.draft.accounts.length > 1 ? from.currentValue : (compose.draft ? compose.draft.account : ""),
            to: to.text,
            cc: cc.text,
            bcc: bcc.text,
            subject: subject.text,
            body: compose.words(),
            sign: sign.checked,
            encrypt: encrypt.checked,
            signature_below: compose.signatureBelow,
            original_goes: compose.originalGoes
        })
    }

    // Where the message answered goes: below the text, in it, or attached whole (mail.rs, `DraftView`).
    function setOriginal(goes) {
        compose.originalGoes = goes
        autosave.restart()
    }

    // The message answered written at the end of the text, in quote lines, to be cut and
    // answered between them: one step of undo; nothing goes below any more.
    function quoteInText() {
        const quote = compose.sioul.quoteInText(compose.draftId)
        if (quote === "") {
            compose.note = compose.sioul.text("compose-quote-too-long")
            compose.problem = true
            return
        }
        const cursor = body.cursorPosition
        body.insert(body.length, (body.text.endsWith("\n\n") ? "" : body.text.endsWith("\n") ? "\n" : "\n\n") + quote)
        body.cursorPosition = cursor
        compose.setOriginal("in-text")
    }

    // The signature below the text, or not, for this message alone.
    function setSignature(below) {
        compose.signatureBelow = below
        autosave.restart()
    }

    // Its words and links typed at the end of the text, to be changed there; its pictures stay out.
    function writeSignature() {
        compose.replaceTail(compose.sioul.signatureSwapped(compose.words(), "", compose.sender.signature))
        compose.setSignature(false)
    }

    // Saved off the window's thread (the drafts' writer): "Saved at 14:02" and what can be
    // signed and encrypted come once written (`onDraftWritten`); only a text that cannot be
    // read is said at once.
    // The text made `wanted` by changing only what differs at its end (the signature that
    // follows « From »): the words typed before it, the cursor and the field's own undo kept
    // (setting the whole text would empty the undo and move the cursor).
    function replaceTail(wanted) {
        const now = compose.words()
        let same = 0
        while (same < now.length && same < wanted.length && now[same] === wanted[same])
            same += 1
        const cursor = body.cursorPosition
        if (same < now.length)
            body.remove(same, now.length)
        if (same < wanted.length)
            body.insert(same, wanted.slice(same))
        body.cursorPosition = Math.min(cursor, same)
    }

    // The text as last shown or saved.
    property string savedWords: ""

    function save() {
        autosave.stop()
        compose.savedWords = compose.words()
        const refused = compose.sioul.saveDraft(compose.edit())
        if (refused) {
            compose.note = refused
            compose.problem = true
        }
    }

    // Recipients changed, or keys were found: what can be signed and encrypted, again.
    function readProtection() {
        const fresh = JSON.parse(compose.sioul.draft(compose.draftId) || "null")
        if (fresh)
            compose.protection = fresh.protection
    }

    Connections {
        target: compose.sioul

        function onKeysChanged() {
            compose.readProtection()
        }

        // The files shared from another application came: attached, or said why not.
        function onDraftFilesArrived(id, line, problem) {
            if (id !== compose.draftId)
                return
            compose.sharedAttaching = ""
            compose.reloadAttachments()
            compose.note = line
            compose.problem = problem
        }

        // What was asked of this draft is written (the drafts' writer): saved, a file
        // attached or taken off; what it says, and the attachments read again.
        function onDraftWritten(id, what, line, problem) {
            if (id !== compose.draftId || compose.closed)
                return
            if (what === "saved") {
                compose.note = line
                compose.problem = problem
                return
            }
            // What can be signed and encrypted, read by the drafts' writer after the save
            // (review 11 R11-12: no longer read here, on the window's thread, at each save).
            if (what === "protection") {
                const read = JSON.parse(line || "null")
                if (read)
                    compose.protection = read
                return
            }
            // Send's answer, after the draft's own writes: the security key's band, what stops it, or gone.
            if (what === "key") {
                compose.sending = false
                compose.keyAsked(JSON.parse(line || "null"))
                return
            }
            if (what === "sent") {
                compose.sending = false
                if (problem) {
                    compose.note = line
                    compose.problem = true
                    return
                }
                compose.leaving = true
                compose.close()
                return
            }
            // A picture pasted or dropped in the text is kept: named where the cursor is, its words
            // selected, to be written over.
            if (what === "pictured") {
                if (problem) {
                    compose.note = line
                    compose.problem = true
                    return
                }
                const at = body.selectionStart
                body.write(at, body.selectionEnd, line)
                body.select(at + 2, at + line.indexOf("]("))
                body.forceActiveFocus()
                autosave.restart()
                return
            }
            if (what !== "attached" && what !== "detached") {
                if (problem) {
                    compose.sending = false
                    compose.note = line
                    compose.problem = true
                    // A signing that failed outright (its write ended by a panic): said on the key's
                    // band, which leaves « working », so that Send can be pressed again (review 12 R12-10).
                    if (what === "signing")
                        keyBand.say(line)
                }
                return
            }
            if (what === "attached")
                compose.attachWaiting = Math.max(0, compose.attachWaiting - 1)
            compose.reloadAttachments()
            if (what === "attached" && problem) {
                compose.note = line
                compose.problem = true
            }
        }
    }

    // Attachments changed: read them again, the text stays as typed.
    function reloadAttachments() {
        const fresh = JSON.parse(compose.sioul.draft(compose.draftId) || "null")
        if (fresh)
            attachments.model = fresh.attachments.concat(fresh.forwarded.map(f => Object.assign({ forwarded: true }, f)))
    }

    // Each file attached off the window's thread, after the text's save: the chips come
    // once written (`onDraftWritten`), a problem said then.
    // The sheet « How to communicate with me », as the PDF of the note as it is now.
    function attachSheet() {
        const id = compose.draftId
        phraseButton.printSheet(url => {
            if (compose.draftId === id)
                compose.attach([url])
        })
    }

    function attach(urls) {
        compose.save()
        for (const url of urls) {
            compose.sioul.attach(compose.draftId, url.toString())
            compose.attachWaiting += 1
        }
    }

    // Send: asked on the drafts' line, after the draft's own writes (its last save, a file being
    // attached), never waited for here (review 11 R11-1); its answer comes by `onDraftWritten`.
    function send() {
        // Signing already, or Send already asked: once is enough.
        if (compose.sending || keyBand.said.state === "working" || keyBand.said.state === "touch")
            return
        compose.save()
        compose.sending = true
        const problem = compose.sioul.send(compose.draftId)
        if (problem) {
            compose.sending = false
            compose.note = problem
            compose.problem = true
        }
    }

    // Signed with your security key: the band, before the ten seconds of "Undo". Its certificate
    // expired, or this device cannot use the key yet (a phone): said, nothing sent.
    function keyAsked(key) {
        if (!key)
            return
        if (key.expired || key.cannot) {
            keyBand.say(key.expired || key.cannot)
            return
        }
        compose.keySigns = key.signs !== false
        keyBand.start()
    }

    // Put away on a phone with words typed and not saved yet: saved now, before Android may end
    // Sioul (its timer stops while away; review 11 R11-3).
    function goneAway() {
        // The word a phone's keyboard still composes: as typed, so it is saved too.
        Qt.inputMethod.commit()
        if (autosave.running)
            compose.save()
    }

    Connections {
        target: Qt.application
        enabled: Qt.platform.os === "android"

        function onStateChanged() {
            if (Application.state === Qt.ApplicationSuspended || Application.state === Qt.ApplicationHidden)
                compose.goneAway()
        }
    }

    function discard() {
        autosave.stop()
        compose.sioul.discard(compose.draftId)
        compose.leaving = true
        compose.close()
    }

    // For the window's images: the writing window as it opens.
    function grab(path) {
        frame.grabToImage(result => result.saveToFile(path))
    }

    // "Write" from a contact: the address already there.
    function prefill(recipients) {
        to.text = recipients
        to.cursorPosition = 0
        compose.save()
        subject.forceActiveFocus()
    }

    // For the window's pictures: as if "Sign" were ticked.
    function setSigned(on) {
        sign.checked = on
        compose.save()
    }

    // For the window's tests: as if typed.
    function fill(recipients, title, text) {
        to.text = recipients
        subject.text = title
        body.text = text + body.text
        compose.save()
    }

    // The window's title on a computer (ComposeWindow.qml).
    readonly property string title: subject.text !== "" ? subject.text : (compose.draft ? compose.draft.title : "")
    // Closed once: saved and said (`finished`), whether it was asked here or by its window.
    property bool closed: false

    // Closing loses nothing: what was typed is saved, unless it was sent or discarded.
    function close() {
        if (compose.closed)
            return
        compose.closed = true
        if (!compose.leaving) {
            Qt.inputMethod.commit()
            // A key plugged in later sends nothing for a draft that is closed.
            compose.sioul.securityKeyNotNow(compose.draftId)
            compose.save()
            compose.sioul.draftClosed(compose.draftId)
        }
        compose.finished(compose.draftId)
    }

    Component.onCompleted: {
        body.show(compose.draft ? compose.draft.body : "")
        compose.savedWords = compose.words()
        compose.reloadAttachments()
        // Long addresses and subjects show their start: a field set shows its end.
        for (const field of [to, cc, bcc, subject])
            field.cursorPosition = 0
        // An answer starts in the text, above the quote; anything else with whom it goes to.
        if (compose.draft && compose.draft.to !== "") {
            body.forceActiveFocus()
            body.cursorPosition = 0
        } else {
            to.forceActiveFocus()
        }
    }

    Timer {
        id: autosave

        interval: 800
        onTriggered: compose.save()
    }

    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        enabled: compose.front
        onActivated: compose.send()
    }
    Shortcut {
        sequence: "Ctrl+P"
        enabled: compose.front
        onActivated: compose.previewing = !compose.previewing
    }

    FileDialog {
        id: picker

        title: compose.sioul.text("ui-attach")
        fileMode: FileDialog.OpenFiles
        onAccepted: compose.attach(picker.selectedFiles)
    }

    Rectangle {
        id: frame

        anchors.fill: parent
        color: compose.theme.background

        // A press, a wheel or a flick where no control is stays here: a phone's
        // draft lies over the pages and over the drafts opened before it
        // (main.qml's draft layer), which would take it unseen.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onWheel: wheel => wheel.accepted = true
        }

        // Files dropped anywhere on it are attached.
        DropArea {
            anchors.fill: parent
            onDropped: drop => {
                if (drop.hasUrls)
                    compose.attach(drop.urls)
            }
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: compose.theme.gap
            spacing: 10

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 12
                rowSpacing: 8

                Label {
                    visible: compose.draft !== null && compose.draft.accounts.length > 1
                    text: compose.sioul.text("compose-from")
                    color: compose.theme.muted
                }
                PlainComboBox {
                    id: from

                    objectName: "composeFrom"
                    visible: compose.draft !== null && compose.draft.accounts.length > 1
                    Layout.fillWidth: true
                    model: compose.draft ? compose.draft.accounts.map(a => Object.assign({}, a, { label: compose.theme.plain(a.label) })) : []
                    textRole: "label"
                    valueRole: "id"
                    // Said as what it chooses, then what it holds (Qt names a combo box by its text alone).
                    Accessible.name: compose.sioul.textArgs("ui-chooser-named", JSON.stringify({ label: compose.sioul.text("compose-from"), value: from.displayText }))
                    Component.onCompleted: from.currentIndex = compose.draft ? from.indexOfValue(compose.draft.account) : 0
                    // The address chosen last: its signature typed in the text gives way to the new
                    // one's; the one drawn below the text is the new address's already.
                    property string sentFrom: ""
                    onActivated: {
                        const before = from.sentFrom !== "" ? from.sentFrom : compose.draft.account
                        const signature = account => (compose.draft.accounts.find(a => a.id === account) || { signature: "" }).signature
                        const swapped = compose.signatureBelow || signature(before) === "" ? compose.words() : compose.sioul.signatureSwapped(compose.words(), signature(before), signature(from.currentValue))
                        if (swapped !== compose.words())
                            compose.replaceTail(swapped)
                        from.sentFrom = from.currentValue
                        autosave.restart()
                    }
                }

                Label {
                    text: compose.sioul.text("compose-to")
                    color: compose.theme.muted
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    AddressField {
                        id: to

                        Layout.fillWidth: true
                        sioul: compose.sioul
                        theme: compose.theme
                        text: compose.draft ? compose.draft.to : ""
                        placeholderText: compose.sioul.text("ui-to-placeholder")
                        Accessible.name: compose.sioul.text("compose-to")
                        Accessible.description: compose.sioul.text("ui-to-placeholder")
                        onTextEdited: autosave.restart()
                        onPicked: autosave.restart()
                    }
                    Button {
                        visible: !compose.copiesShown
                        flat: true
                        text: compose.sioul.text("ui-cc-bcc")
                        onClicked: compose.copiesShown = true
                    }
                }

                Label {
                    visible: compose.copiesShown
                    text: compose.sioul.text("ui-cc")
                    color: compose.theme.muted
                }
                AddressField {
                    id: cc

                    visible: compose.copiesShown
                    Layout.fillWidth: true
                    sioul: compose.sioul
                    theme: compose.theme
                    text: compose.draft ? compose.draft.cc : ""
                    Accessible.name: compose.sioul.text("ui-cc")
                    onTextEdited: autosave.restart()
                    onPicked: autosave.restart()
                }
                Label {
                    visible: compose.copiesShown
                    text: compose.sioul.text("ui-bcc")
                    color: compose.theme.muted
                }
                AddressField {
                    id: bcc

                    visible: compose.copiesShown
                    Layout.fillWidth: true
                    sioul: compose.sioul
                    theme: compose.theme
                    text: compose.draft ? compose.draft.bcc : ""
                    placeholderText: compose.sioul.text("ui-bcc-note")
                    Accessible.name: compose.sioul.text("ui-bcc")
                    Accessible.description: compose.sioul.text("ui-bcc-note")
                    onTextEdited: autosave.restart()
                    onPicked: autosave.restart()
                }

                Label {
                    text: compose.sioul.text("compose-subject")
                    color: compose.theme.muted
                }
                TextField {
                    id: subject

                    objectName: "composeSubject"
                    Layout.fillWidth: true
                    text: compose.draft ? compose.draft.subject : ""
                    Accessible.name: compose.sioul.text("compose-subject")
                    onTextEdited: autosave.restart()
                }
            }

            MarkdownBar {
                Layout.fillWidth: true
                sioul: compose.sioul
                theme: compose.theme
                field: body
            }
            // The text, in Markdown, or what it becomes: a field while you write it (the theme's
            // `field`, its `edge`, 2 points of its `focusEdge` with the focus), a card while previewed.
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: compose.previewing ? compose.theme.surface : compose.theme.field
                radius: compose.theme.radius
                border.color: body.activeFocus ? compose.theme.focusEdge : compose.previewing ? compose.theme.line : compose.theme.edge
                border.width: body.activeFocus ? 2 : 1

                ScrollView {
                    id: editor

                    visible: !compose.previewing
                    anchors.fill: parent
                    anchors.margins: 1

                    MarkdownField {
                        id: body

                        objectName: "composeBody"
                        theme: compose.theme
                        Accessible.name: compose.sioul.text("compose-body")
                        selectByMouse: true
                        color: compose.theme.text
                        padding: 12
                        background: null
                        // Ctrl+Enter sends.
                        finishes: false
                        // Typed or formatted, never as it is shown: its spacing set says « changed » too.
                        onTextChanged: if (!body.showing && compose.words() !== compose.savedWords) autosave.restart()

                        // Formatted text pasted as Markdown (frommarkup.rs), one step of undo;
                        // Ctrl+Shift+V pastes its plain words.
                        // A picture alone goes in the text (textpictures.rs), once kept (`onDraftWritten`).
                        function pasteHere() {
                            if (compose.sioul.textPicture(compose.draftId, ""))
                                return
                            const markdown = compose.sioul.pastedMarkdown()
                            if (markdown === "") {
                                body.pasteWords()
                                return
                            }
                            const start = body.selectionStart
                            const length = body.length - (body.selectionEnd - start)
                            body.write(start, body.selectionEnd, markdown)
                            body.cursorPosition = start + body.length - length
                            autosave.restart()
                        }

                        Keys.onPressed: event => {
                            if (event.key === Qt.Key_V && event.modifiers === (Qt.ControlModifier | Qt.ShiftModifier))
                                body.pasteWords()
                            else if (event.matches(StandardKey.Paste))
                                body.pasteHere()
                            else
                                return
                            event.accepted = true
                        }
                    }
                }
                // Pictures dropped on the text go in it; any other file is attached, as anywhere else on the window.
                DropArea {
                    objectName: "composePictureDrop"
                    anchors.fill: parent
                    enabled: !compose.previewing
                    onDropped: drop => {
                        if (!drop.hasUrls)
                            return
                        const pictures = drop.urls.filter(url => /\.(png|jpe?g|webp|gif)$/i.test(url.toString()))
                        const others = drop.urls.filter(url => !pictures.includes(url))
                        const at = body.positionAt(drop.x + editor.contentItem.contentX, drop.y + editor.contentItem.contentY)
                        if (pictures.length > 0)
                            body.cursorPosition = at
                        for (const url of pictures)
                            compose.sioul.textPicture(compose.draftId, url.toString())
                        if (others.length > 0)
                            compose.attach(others)
                        drop.accept()
                    }
                }
                ScrollView {
                    id: previewScroll

                    visible: compose.previewing
                    anchors.fill: parent
                    anchors.margins: 12
                    contentWidth: availableWidth

                    TextEdit {
                        width: previewScroll.availableWidth
                        // Markdown made HTML in Rust as it leaves (compose::mail_html): HTML written in it shows as words, a picture
                        // rich on purpose: from elsewhere as a link, one of this computer as its words, as the recipients get it.
                        text: compose.previewing ? String(compose.sioul.mailPreview(compose.draftId, body.text) + (compose.signatureShown ? compose.sioul.signatureBelow(compose.draftId, compose.sender.id) : "") + (compose.originalGoes === "below" ? compose.sioul.quoteBelow(compose.draftId) : "")).replace(/<a href=/g, '<a style="color:' + compose.theme.accent + '" href=') : ""
                        textFormat: TextEdit.RichText
                        readOnly: true
                        selectByMouse: true
                        wrapMode: TextEdit.Wrap
                        color: compose.theme.text
                        // The font of the window it is in (a control's, which the window gives).
                        font: windowFont.font
                    }
                }
            }

            // What goes below the text when it is sent: the signature, with what may be done of it;
            Link {
                id: signatureLine

                objectName: "composeSignature"
                visible: compose.signatureShown
                theme: compose.theme
                text: compose.sioul.text("compose-signature")
                font.pixelSize: 13
                onActivated: signatureMenu.popup(signatureLine, 0, signatureLine.height)

                SioulMenu {
                    id: signatureMenu

                    objectName: "composeSignatureMenu"

                    MenuItem {
                        text: compose.sioul.text("compose-signature-none")
                        onTriggered: compose.setSignature(false)
                    }
                    MenuItem {
                        // A signature of pictures alone has nothing to type.
                        visible: compose.sender !== null && (compose.sender.signature || "") !== ""
                        height: visible ? implicitHeight : 0
                        text: compose.sioul.text("compose-signature-write")
                        onTriggered: compose.writeSignature()
                    }
                }
            }
            Label {
                visible: compose.signatureShown && compose.sender.signature_missing === true
                Layout.fillWidth: true
                text: compose.sioul.text("compose-signature-picture-missing")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.muted
                font.pixelSize: 13
            }
            Link {
                objectName: "composeSignatureAdd"
                visible: compose.hasSignature && !compose.signatureBelow && (compose.sender.signature === "" || !body.text.includes("-- \n" + compose.sender.signature))
                theme: compose.theme
                text: compose.sioul.text("compose-signature-add")
                font.pixelSize: 13
                onActivated: compose.setSignature(true)
            }
            // then the message answered: it names its sender, plain text.
            Label {
                objectName: "composeBelow"
                visible: compose.originalSaid !== ""
                Layout.fillWidth: true
                text: compose.originalSaid
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.muted
                font.pixelSize: 13
            }
            // It may go elsewhere: in the text, attached whole, or back below.
            Link {
                id: originalLine

                objectName: "composeOriginal"
                visible: compose.originalSaid !== "" && compose.draft.original_moves === true
                theme: compose.theme
                text: compose.sioul.text("compose-original")
                font.pixelSize: 13
                onActivated: originalMenu.popup(originalLine, 0, originalLine.height)

                SioulMenu {
                    id: originalMenu

                    objectName: "composeOriginalMenu"

                    MenuItem {
                        objectName: "composeOriginalInText"
                        visible: compose.originalGoes !== "in-text"
                        height: visible ? implicitHeight : 0
                        text: compose.sioul.text("compose-original-in-text")
                        onTriggered: compose.quoteInText()
                    }
                    MenuItem {
                        objectName: "composeOriginalAttach"
                        visible: compose.draft !== null && compose.draft.kind === "forward" && compose.originalGoes !== "attached"
                        height: visible ? implicitHeight : 0
                        text: compose.sioul.text("compose-original-attach")
                        onTriggered: compose.setOriginal("attached")
                    }
                    MenuItem {
                        objectName: "composeOriginalBelow"
                        visible: compose.originalGoes !== "below"
                        height: visible ? implicitHeight : 0
                        text: compose.sioul.text("compose-original-below")
                        onTriggered: compose.setOriginal("below")
                    }
                }
            }

            // Attachments: those you added, and those a forward carries.
            Flow {
                id: attachmentsFlow

                Layout.fillWidth: true
                spacing: 6
                visible: attachments.count > 0

                Repeater {
                    id: attachments

                    model: []

                    delegate: Rectangle {
                        id: chip

                        required property var modelData

                        // As wide as its name, never wider than the window: a long name is cut in its middle.
                        width: Math.min(chipRow.implicitWidth + 16, attachmentsFlow.width)
                        height: chipRow.implicitHeight + 8
                        radius: compose.theme.radius
                        color: compose.theme.surface
                        border.color: compose.theme.line

                        RowLayout {
                            id: chipRow

                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            spacing: 6

                            Icon {
                                iconName: "mail-attachment"
                                size: 16
                            }
                            Label {
                                Layout.fillWidth: true
                                text: chip.modelData.name + (chip.modelData.size ? "  ·  " + chip.modelData.size : "")
                                textFormat: Text.PlainText
                                elide: Text.ElideMiddle
                                color: compose.theme.text
                                font.pixelSize: 13
                            }
                            RemoveButton {
                                what: compose.sioul.text("ui-remove")
                                // Taken off on the drafts' writer; the chips read again once written.
                                onClicked: compose.sioul.detach(compose.draftId, chip.modelData.index, !!chip.modelData.forwarded)
                            }
                        }
                    }
                }
            }

            // Signing and encrypting: there once you or they have a key, never in the way before.
            RowLayout {
                visible: compose.protection.can_sign || compose.protection.can_encrypt || encrypt.checked || compose.expired || compose.signNotHere !== ""
                Layout.fillWidth: true
                spacing: 8

                // A security key whose certificate expired still offers "Sign": ticked, it says why it cannot.
                // Ticked on another device where this one cannot sign (a phone): it can be unticked here.
                CheckBox {
                    id: sign

                    text: compose.sioul.text("ui-sign")
                    enabled: compose.protection.can_sign || compose.expired || sign.checked
                    checked: compose.draft !== null && compose.draft.sign
                    onToggled: autosave.restart()
                }
                CheckBox {
                    id: encrypt

                    text: compose.sioul.text("ui-encrypt")
                    enabled: compose.protection.can_encrypt || encrypt.checked
                    checked: compose.draft !== null && compose.draft.encrypt
                    onToggled: autosave.restart()
                }
                Label {
                    visible: compose.keysMissing !== "" && !compose.narrow
                    Layout.fillWidth: true
                    text: compose.keysMissing
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    // Squeezed to nothing, a text is drawn whole: never over the button.
                    clip: true
                    color: encrypt.checked ? compose.theme.warm : compose.theme.muted
                    font.pixelSize: 13
                }
                Button {
                    visible: compose.protection.missing.length > 0
                    flat: true
                    text: compose.sioul.text("ui-look-for-keys")
                    onClicked: {
                        compose.save()
                        compose.sioul.pgpLookup(compose.draftId)
                    }
                }
            }
            // On a narrow window, whose keys are missing on a line of their own, under the boxes.
            Label {
                visible: compose.narrow && compose.keysMissing !== "" && (compose.protection.can_sign || compose.protection.can_encrypt || encrypt.checked || compose.expired)
                Layout.fillWidth: true
                text: compose.keysMissing
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: encrypt.checked ? compose.theme.warm : compose.theme.muted
                font.pixelSize: 13
            }
            Label {
                objectName: "withSmime"
                visible: (sign.checked || encrypt.checked) && compose.withSmime !== ""
                Layout.fillWidth: true
                text: compose.withSmime
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.muted
                font.pixelSize: 13
            }
            // This device cannot sign with your security key yet (a phone): said under the boxes.
            Label {
                visible: compose.signNotHere !== ""
                Layout.fillWidth: true
                text: compose.signNotHere
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: sign.checked ? compose.theme.warm : compose.theme.muted
                font.pixelSize: 13
            }
            // Encrypted while your own key's certificate has expired: your sent copy would not open, said before Send.
            Label {
                visible: encrypt.checked && compose.selfCopy !== ""
                Layout.fillWidth: true
                text: compose.selfCopy
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.warm
                font.pixelSize: 13
            }
            // Encrypted with Bcc recipients: what the others can see, said before Send.
            Label {
                visible: encrypt.checked && compose.bccSeen !== ""
                Layout.fillWidth: true
                text: compose.bccSeen
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.muted
                font.pixelSize: 13
            }
            // The copy of the message answered or forwarded is encrypted: what unticking "Encrypt" does to it.
            Label {
                visible: !encrypt.checked && compose.sealedQuote !== ""
                Layout.fillWidth: true
                text: compose.sealedQuote
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.muted
                font.pixelSize: 13
            }
            // The security key that signs for this address has expired: when, and how to renew it,
            // said once you ask to sign, not in every message.
            Label {
                visible: sign.checked && compose.expired
                Layout.fillWidth: true
                text: compose.protection.expired || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: compose.theme.warm
                font.pixelSize: 13
            }

            // Your security key, asked at Send.
            SecurityKeyBand {
                id: keyBand

                Layout.fillWidth: true
                sioul: compose.sioul
                theme: compose.theme
                context: compose.draftId
                // Only opening the message answered, for its quote: no "Send unsigned".
                purpose: compose.keySigns ? "sign" : "open"
                onGo: pin => compose.sioul.signAndSend(compose.draftId, pin)
                onUnsigned: {
                    sign.checked = false
                    compose.send()
                }
                // Signed: the main window says "Sending…" with "Undo".
                onDone: {
                    compose.leaving = true
                    compose.close()
                }
            }

            // On a narrow window (a phone), or when it is longer than the room between the
            // buttons, the note on a line of its own above them: one line, or three when it
            // says what stops sending.
            Label {
                visible: !compose.saidBetween
                Layout.fillWidth: true
                text: compose.said
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                maximumLineCount: compose.problem ? 3 : 1
                elide: Text.ElideRight
                color: compose.problem ? compose.theme.warm : compose.theme.muted
                font.pixelSize: 13
            }

            // The buttons: one row, the note between them; on a narrow window two rows,
            // Attach, A paper and Preview, then Delete and Send on the right.
            GridLayout {
                Layout.fillWidth: true
                columns: compose.narrow ? 1 : 2
                columnSpacing: 8
                rowSpacing: 8

                RowLayout {
                    id: actions

                    spacing: 8

                    Button {
                        text: compose.sioul.text("ui-attach")
                        icon.name: "mail-attachment"
                        icon.color: compose.theme.text
                        onClicked: picker.open()
                    }
                    // A paper of the wallet, attached: an identity card, the last tax notice, a rent receipt.
                    Button {
                        id: paperButton

                        property var papers: []

                        text: compose.sioul.text("papers-attach")
                        onClicked: {
                            const shown = JSON.parse(compose.sioul.papers())
                            paperButton.papers = shown.families.reduce((all, f) => all.concat(f.papers || []), []).filter(p => p.file_there)
                            paperMenu.popup(paperButton, 0, paperButton.height)
                        }

                        SioulMenu {
                            id: paperMenu

                            // The sheet « How to communicate with me »: first to someone not known yet, last otherwise.
                            MenuItem {
                                objectName: "composeSheetFirst"
                                visible: phraseButton.first
                                height: visible ? implicitHeight : 0
                                text: compose.sioul.text("written-attach-sheet")
                                onTriggered: compose.attachSheet()
                            }
                            MenuItem {
                                visible: paperButton.papers.length === 0
                                height: visible ? implicitHeight : 0
                                enabled: false
                                text: compose.sioul.text("papers-none-to-attach")
                            }
                            // One list of lines: a Repeater's lines land out of order in a
                            // menu once their model changes, and it changes at each click.
                            Instantiator {
                                model: paperButton.papers

                                delegate: MenuItem {
                                    id: paperLine

                                    required property var modelData

                                    // An old one says so: "less than three months old" is often asked.
                                    // "&" marks a shortcut in a menu: "&&" is one.
                                    text: compose.theme.plain((paperLine.modelData.standing === "old" || paperLine.modelData.standing === "ended" ? paperLine.modelData.title + " — " + paperLine.modelData.line : paperLine.modelData.title).replace(/&/g, "&&"))
                                    // Its path made an address as the file dialog's are: "#", "%" in a
                                    // name stay in it, and Windows' "C:\…" is read back whole.
                                    onTriggered: compose.attach([compose.theme.fileUrl(paperLine.modelData.file)])
                                }
                                onObjectAdded: (index, object) => paperMenu.insertItem(index + 2, object)
                                onObjectRemoved: (index, object) => paperMenu.removeItem(object)
                            }
                            MenuItem {
                                objectName: "composeSheetLast"
                                visible: phraseButton.sheet && !phraseButton.first
                                height: visible ? implicitHeight : 0
                                text: compose.sioul.text("written-attach-sheet")
                                onTriggered: compose.attachSheet()
                            }
                        }
                    }
                    PhraseButton {
                        id: phraseButton

                        sioul: compose.sioul
                        theme: compose.theme
                        to: to.text
                        about: ({ draft: compose.draftId, account: compose.draft ? (compose.draft.accounts.length > 1 ? from.currentValue || "" : compose.draft.account) : "" })
                        enabled: !compose.previewing
                        // The draft as typed first: a sentence is filled from whom it is for and its ties.
                        onPressed: compose.save()
                        onPicked: (text, toFill) => {
                            phraseButton.put(body, text, toFill)
                            compose.note = toFill
                            compose.problem = false
                        }
                        onFailed: problem => {
                            compose.note = problem
                            compose.problem = true
                        }
                    }
                    Button {
                        flat: true
                        text: compose.previewing ? compose.sioul.text("ui-edit") : compose.sioul.text("ui-preview")
                        onClicked: compose.previewing = !compose.previewing
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    // Delete and Send on the right, the note being above.
                    Item {
                        visible: !compose.saidBetween
                        Layout.fillWidth: true
                    }
                    Label {
                        visible: compose.saidBetween
                        Layout.fillWidth: true
                        text: compose.said
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        // Squeezed to nothing, a text is drawn whole: never over the buttons.
                        clip: true
                        color: compose.problem ? compose.theme.warm : compose.theme.muted
                        font.pixelSize: 13
                    }
                    Button {
                        id: discardButton

                        flat: true
                        text: compose.sioul.text("ui-discard")
                        onClicked: compose.discard()
                    }
                    Button {
                        id: sendButton

                        text: compose.sioul.text("ui-send")
                        icon.name: "mail-send"
                        icon.color: compose.theme.accentText
                        highlighted: true
                        enabled: keyBand.said.state !== "working" && keyBand.said.state !== "touch"
                        onClicked: compose.send()
                    }
                }
            }
        }
    }
}
