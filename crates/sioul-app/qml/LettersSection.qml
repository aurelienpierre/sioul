// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Paper letters waiting, on the Letters page (LettersPage.qml): each scan
// read, as a card. Who sent it, what it is, how much, by when (legal delays
// counted into a date); a task for that date, its appointment in the agenda,
// its scan one click away; done, it is filed with its project. A scan linked
// where it is says so; one moved or deleted since says so, calmly. The
// page's bar adds and links scans (`addScan`, `linkScans`); a phone reads
// none (a computer does): it shows the cards alone.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

ColumnLayout {
    id: section

    required property var sioul
    required property var theme
    required property var window
    // The letters as `letters::view` gives them, read by the page.
    property var shown: ({ inbox: "", letters: [], filed: [], projects: [], missing: "", reader: "" })
    property string problem: ""

    // No folder for scans yet: the page's settings, where one is chosen.
    signal settingsWanted
    // A letter acted on: the page reads the letters again.
    signal changed
    // "Move…" on a card: the page asks where it goes (its state, a folder of the person's own).
    signal moveWanted(var letter)
    // A letter written in Sioul asked open in the letters' editor (LetterEditor.qml).
    signal writeWanted(string id)
    // A reply by letter to a received one asked: a new draft to its sender.
    signal replyWanted(var letter)

    // A scan chosen on this computer, copied into the folder (the New menu's
    // "A paper letter (scan)…" too); without a folder, where to choose one.
    function addScan() {
        section.withFolder(folder => {
            if (folder === "")
                section.settingsWanted()
            else
                scanPicker.open()
        })
    }

    // The folder scans arrive in, made if it is not there yet, "" without one: asked off the
    // window's thread (`actOff` "letters-folder"), given to `then`.
    function withFolder(then) {
        section.actsOff.act("letters-folder", {}, () => JSON.stringify({ folder: section.sioul.lettersFolder() }), answer => then(answer.folder || ""))
    }

    // Scans chosen here copied into the folder off the window's thread (`actOff` "letters-add":
    // a phone's document a cloud's app must fetch may take a while), the reading said meanwhile,
    // what happened said on the status line once done; `then` after.
    function addFiles(files, then) {
        section.sioul.status = section.sioul.text("import-reading")
        section.actsOff.act("letters-add", { files: files }, () => JSON.stringify({ said: section.sioul.lettersAdd(JSON.stringify(files)) }), answer => {
            section.sioul.status = answer.said || ""
            if (then)
                then()
        })
    }

    // Acts whose answer the section waits for, made off the window's thread (ActsOff.qml).
    readonly property ActsOff actsOff: ActsOff {
        sioul: section.sioul
    }

    // Scans kept elsewhere, linked where they are: never copied.
    function linkScans() {
        linkPicker.open()
    }

    function reload() {
        section.changed()
    }

    // A letter's persons chosen, written by the forms' thread (`personAct("letter-for")`, review
    // 63 R63-10): the letters read again on its answer, what went wrong said; another asker's
    // answer is not this section's.
    property string forAsked: ""
    property int forAsks: 0
    function letterFor(letter, persons) {
        section.forAsks += 1
        section.forAsked = "letter-for " + letter + " " + section.forAsks
        section.sioul.personAct(section.forAsked, "letter-for", JSON.stringify({ letter: letter, persons: JSON.stringify(persons) }))
    }
    function forHeard(token, text) {
        if (token === "" || token !== section.forAsked)
            return
        section.forAsked = ""
        section.problem = JSON.parse(text || "{}").problem || ""
        if (recordForm.form)
            recordForm.form.readWhom(section.problem)
        section.reload()
    }
    // A letter's task, its appointment and its Done, made by the forms' thread, never the
    // window's (`datedAct`, `dated::act`): each asked and not yet answered, by its token, its act
    // and its letter. A press while its own act is asked makes nothing more; the answer's
    // problem is said, and the letters are read again.
    property var datedPending: ({})
    function asking(act, id) {
        return Object.keys(section.datedPending).some(token => section.datedPending[token] === act + " " + id)
    }
    function datedAct(act, args) {
        if (section.asking(act, args.id))
            return
        const token = act + " " + args.id + " " + Date.now()
        const pending = Object.assign({}, section.datedPending)
        pending[token] = act + " " + args.id
        section.datedPending = pending
        section.sioul.datedAct(token, act, JSON.stringify(args))
    }
    function datedHeard(token, answer) {
        if (!Object.prototype.hasOwnProperty.call(section.datedPending, token))
            return
        const pending = Object.assign({}, section.datedPending)
        delete pending[token]
        section.datedPending = pending
        section.problem = JSON.parse(answer || "{}").problem || ""
        section.reload()
    }
    Connections {
        target: section.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            section.forHeard(token, answer)
            section.datedHeard(token, answer)
        }
    }

    // Who sent a received letter, for SenderButton.qml; null for one of your own.
    function senderOf(letter) {
        return (letter.state || "received") === "received" && letter.waiting !== true && (letter.sender || "") !== "" ? { letter: letter.id, tie: "sioul:letter/" + letter.id } : null
    }

    // A letter's tags changed on their own (TagsDialog.qml): its card has no form.
    function editTags(letter) {
        tagsDialog.now().edit(letter.sender, "letter", letter.tags || [], text => {
            const problem = section.sioul.setLetterTags(letter.id, text)
            if (problem === "")
                section.reload()
            return problem
        })
    }

    // « Correct… » (LetterRecordForm.qml): what a scan says, put right, on a card or a filed row.
    function correct(letter) {
        section.problem = ""
        recordForm.now().edit(letter.id)
    }

    spacing: 8

    Label {
        visible: section.problem !== ""
        Layout.fillWidth: true
        text: section.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: section.theme.warm
    }

    KeptRows {
        id: letterRows

        keyOf: letter => letter.id
        list: section.shown.letters

        delegate: Panel {
            id: card

            required property int rowKey
            readonly property var modelData: letterRows.entry(card.rowKey)
            // Known by it where the page keeps its place (ListPlace.qml).
            readonly property string placeKey: "waiting:" + card.modelData.id
            // Found by the page, to bring it into view (LettersPage.qml, `openLetter`).
            readonly property string letterId: card.modelData.id

            Layout.fillWidth: true
            theme: section.theme

            ColumnLayout {
                anchors.fill: parent
                spacing: 6

                // Never wider than the card: its title wraps (a phone's 412 points, review of 1017fa4, L3).
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Icon {
                        iconName: "mail-read"
                    }
                    // What the scan says (its letterhead, its words) is plain text; its
                    // width the row's room, never its words' (a phone's 412 points).
                    CopyText {
                        objectName: "letterSender"
                        sioul: section.sioul
                        theme: section.theme
                        // Copied alone: who sent it, without what it is.
                        value: card.modelData.sender
                        copyButton: false
                        Layout.fillWidth: true
                        Layout.preferredWidth: 0
                        text: card.modelData.sender + " · " + card.modelData.kind_label
                        wrapMode: Text.Wrap
                        font.pixelSize: 16
                        color: section.theme.text
                    }
                    Label {
                        text: card.modelData.received
                        textFormat: Text.PlainText
                        font.pixelSize: 12
                        color: section.theme.muted
                    }
                }
                // What it is about, as its record or its text says it.
                CopyText {
                    objectName: "letterSubject"
                    visible: text !== ""
                    sioul: section.sioul
                    theme: section.theme
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.modelData.subject || ""
                    wrapMode: Text.Wrap
                    color: section.theme.text
                }
                Repeater {
                    model: card.modelData.lines

                    // Its reference, its amount, its date asked: selected and copied (CopyText.qml).
                    delegate: CopyText {
                        required property string modelData

                        objectName: "letterLine"
                        sioul: section.sioul
                        theme: section.theme
                        copyButton: false
                        Layout.fillWidth: true
                        text: modelData
                        wrapMode: Text.Wrap
                        color: section.theme.text
                    }
                }
                Label {
                    visible: card.modelData.problem !== ""
                    Layout.fillWidth: true
                    text: section.sioul.textWith("letters-unread", "problem", card.modelData.problem)
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: section.theme.muted
                }
                // Its tags, each with its icon and colour if given (TagChip.qml, docs/looks.md).
                Loader {
                    active: (card.modelData.tags || []).length > 0
                    visible: active
                    Layout.fillWidth: true

                    sourceComponent: Component {
                        Flow {
                            objectName: "letterTags"
                            spacing: 6

                            Repeater {
                                model: card.modelData.tags

                                delegate: TagChip {
                                    required property string modelData

                                    theme: section.theme
                                    kind: "letter"
                                    name: modelData
                                    prefix: "#"
                                    framed: false
                                    quiet: true
                                    pixelSize: 12
                                }
                            }
                        }
                    }
                }
                // Linked where it is, not read yet, or no longer there: said calmly, once.
                Label {
                    visible: card.modelData.gone === true || card.modelData.waiting === true || card.modelData.linked === true
                    Layout.fillWidth: true
                    text: card.modelData.gone === true ? section.sioul.textWith("letters-gone", "file", card.modelData.file)
                        : card.modelData.waiting === true ? section.sioul.text("letters-waiting-read")
                        : section.sioul.textWith("letters-linked-here", "file", card.modelData.file)
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: section.theme.muted
                }
                // Its actions, on more lines where the card is narrow.
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "letterEdit"
                        visible: card.modelData.written === true
                        highlighted: true
                        text: section.sioul.text("letters-edit")
                        onClicked: section.writeWanted(card.modelData.id)
                    }
                    Button {
                        objectName: "letterReply"
                        visible: (card.modelData.state || "received") === "received"
                        flat: true
                        text: section.sioul.text("letters-reply")
                        onClicked: section.replyWanted(card.modelData)
                    }
                    // Who sent it, in your contacts, with the address its letterhead gives (SenderCard.qml).
                    SenderButton {
                        sioul: section.sioul
                        theme: section.theme
                        window: section.window
                        who: section.senderOf(card.modelData)
                    }
                    Button {
                        text: section.sioul.text("letters-scan")
                        // Its path made an address: a "#" or "%" in a scan's name stays in it; Windows' paths too.
                        onClicked: Qt.openUrlExternally(typeof section.sioul.openableUrl === "function" ? section.sioul.openableUrl(card.modelData.file) : section.theme.fileUrl(card.modelData.file))
                    }
                    Button {
                        objectName: "letterCorrect"
                        visible: card.modelData.corrects === true
                        flat: true
                        text: section.sioul.text("letters-correct")
                        onClicked: section.correct(card.modelData)
                    }
                    Button {
                        objectName: "letterTask"
                        width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                        visible: card.modelData.deadline !== "" && card.modelData.task === ""
                        highlighted: true
                        text: section.sioul.text("letters-task")
                        onClicked: section.datedAct("letter-task", { id: card.modelData.id })
                    }
                    Button {
                        visible: card.modelData.task !== ""
                        flat: true
                        text: section.sioul.text("letters-task-made")
                        onClicked: section.window.openTask(card.modelData.task)
                    }
                    Button {
                        objectName: "letterEvent"
                        visible: card.modelData.appointment
                        text: section.sioul.text("letters-event")
                        onClicked: section.datedAct("letter-event", { id: card.modelData.id })
                    }
                    Button {
                        text: section.sioul.text("payment-from")
                        onClicked: section.window.askPayment("letter", card.modelData.id, "")
                    }
                    Button {
                        objectName: "letterTagsEdit"
                        flat: true
                        text: section.sioul.text("letters-tags")
                        onClicked: section.editTags(card.modelData)
                    }
                    Button {
                        objectName: "letterMove"
                        flat: true
                        text: section.sioul.text("letters-move")
                        onClicked: section.moveWanted(card.modelData)
                    }
                    // Whom it is for (docs/persons.md): its address block read, or chosen here.
                    Button {
                        objectName: "letterFor"
                        visible: (section.shown.choices || []).length > 1
                        flat: true
                        text: section.sioul.text("letters-for")
                        onClicked: {
                            forMenu.letter = card.modelData
                            forMenu.popup()
                        }
                    }
                    PlainComboBox {
                        id: projectChoice

                        readonly property var choices: [{ id: "", title: section.sioul.text("letters-no-project") }].concat(section.shown.projects)

                        width: 170
                        model: choices.map(c => section.theme.plain(c.title))
                        currentIndex: Math.max(0, choices.findIndex(c => c.id === card.modelData.project))
                    }
                    Button {
                        objectName: "letterDone"
                        text: section.sioul.text("letters-done")
                        onClicked: section.datedAct("letter-done", { id: card.modelData.id, project: projectChoice.choices[projectChoice.currentIndex].id })
                    }
                }
            }
        }
    }

    // Scans chosen to be linked where they are (their addresses): linked, and
    // what happened said; those a phone cannot link there (`chosen::linkable`)
    // are offered as copies instead. Off the window's thread (`actOff` "letters-link").
    function linkChosen(urls) {
        // Their addresses as text: the dialog's own list is gone once it closes.
        const files = Array.from(urls, url => String(url))
        section.actsOff.act("letters-link", { files: files }, () => section.sioul.lettersLink(JSON.stringify(files)), done => {
            section.sioul.status = done.said || done.problem || ""
            section.changed()
            if ((done.add || []).length > 0) {
                const asking = addInstead.now()
                asking.files = done.add
                asking.ask(section.sioul.text("letters-link-add-title"), section.sioul.textCounted("letters-link-add-ask", done.add.length), section.sioul.textCounted("letters-link-add", done.add.length))
            }
        })
    }

    // A letter's tags, made the first time.
    Later {
        id: tagsDialog

        sourceComponent: Component {
            TagsDialog {
                sioul: section.sioul
                theme: section.theme
            }
        }
    }

    Later {
        id: recordForm

        sourceComponent: Component {
            LetterRecordForm {
                sioul: section.sioul
                theme: section.theme
                choosable: (section.shown.choices || []).length > 1
                onSaved: section.reload()
                onWhomWanted: letter => {
                    forMenu.letter = letter
                    forMenu.popup()
                }
                onRefused: why => section.problem = why
            }
        }
    }

    // A letter's persons: each ticked or not, saved at once.
    SioulMenu {
        id: forMenu

        property var letter: null

        Instantiator {
            model: section.shown.choices || []

            delegate: MenuItem {
                required property var modelData

                objectName: "letterForPerson-" + modelData.id
                checkable: true
                checked: forMenu.letter !== null && (forMenu.letter.persons || []).indexOf(modelData.id) >= 0
                text: section.theme.plain(modelData.name)
                onTriggered: section.letterFor(forMenu.letter.id, (forMenu.letter.persons || []).filter(id => id !== modelData.id).concat(checked ? [modelData.id] : []))
            }
            onObjectAdded: (index, object) => forMenu.insertItem(index, object)
            onObjectRemoved: (index, object) => forMenu.removeItem(object)
        }
    }

    // PDF and pictures, the kinds Sioul reads; several at once. Each copied,
    // the chosen file left where it was; what happened said on the status line.
    FileDialog {
        id: scanPicker

        title: section.sioul.text("letters-add-scan-title")
        fileMode: FileDialog.OpenFiles
        nameFilters: [section.sioul.text("letters-add-scan-filter") + " (*.pdf *.png *.jpg *.jpeg *.tif *.tiff *.webp)"]
        onAccepted: section.addFiles(Array.from(scanPicker.selectedFiles, f => f.toString()), null)
    }
    // The same kinds, linked where they are: recorded there, read there, never copied.
    // A phone's document Sioul could not read there later is said, and a copy offered instead.
    FileDialog {
        id: linkPicker

        title: section.sioul.text("letters-link-title")
        fileMode: FileDialog.OpenFiles
        nameFilters: [section.sioul.text("letters-add-scan-filter") + " (*.pdf *.png *.jpg *.jpeg *.tif *.tiff *.webp)"]
        onAccepted: section.linkChosen(Array.from(linkPicker.selectedFiles, f => f.toString()))
    }

    // Asked when a phone cannot link a scan where it is: a copy added instead, or nothing.
    Later {
        id: addInstead

        objectName: "lettersAddInstead"

        sourceComponent: Component {
            ConfirmDialog {
                id: asking

                property var files: []

                sioul: section.sioul
                theme: section.theme
                onConfirmed: section.addFiles(asking.files, () => section.changed())
            }
        }
    }
}
