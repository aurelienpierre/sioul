// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sharing with your other computers, on the Parameters page: what travels and
// how, the folder a sync carries, a passphrase typed once on each computer
// (twice on the first), then where things stand; what travels from this
// device, part by part; the versions kept before other devices' changes, to put back.
// Not shared yet: joining your other devices through your Nextcloud's own
// sign-in (JoinPanel.qml), beside the two ways. A phone sharing beside
// another phone: whether it replaces it, asked once. A computer that shares:
// what a new device needs ("Add a device"). Your devices themselves are
// listed in their own tab (DevicesTab.qml), one line here leading to it; the
// devices that no longer count and what waits to leave the server stay here,
// with "Remove its files" (RemovalAsked.qml). The notes folder, which the
// sharing carries notes and papers from, is the Notes page's: one line here
// says which it is, with a button to its row there.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

ColumnLayout {
    id: panel

    required property var sioul
    required property var theme

    // "What Sioul keeps here" asked for: Settings ▸ Sealing.
    signal storeAsked

    property var status: ({ on: false, folder: "", sealed: false, lines: [], problems: [], parts: [], vanished: [], withheld: [], gone_devices: [], backup: {} })
    // The other devices' files fetched from the server too: {shown, line, on, given, found}.
    readonly property var backup: panel.status.backup || ({})
    property string problem: ""
    // The acts below that wait for the exchange running, off the window's thread (ShareActs.qml).
    // Their problems are said in the status line, always in sight: the panel's one line is
    // often scrolled away from the control that asked, and the next answer would wipe it
    // (review 100 R100-1).
    readonly property ShareActs shareActs: ShareActs {
        sioul: panel.sioul
    }
    // An act's answer (what went wrong, said in the status line, or nothing): the panel read again.
    function acted(problem) {
        panel.reload()
    }
    // Parts switched and answered with no problem, by id: {on, reads}. The switch keeps the
    // value asked until a status read agrees, never flipping back for a read made before the
    // write (review 97 R97-12); a second read that still disagrees wins (changed elsewhere).
    property var partsHeld: ({})
    function partActed(id, on, problem) {
        if (problem === "") {
            const held = Object.assign({}, panel.partsHeld)
            held[id] = { on: on, reads: 0 }
            panel.partsHeld = held
        }
        panel.acted(problem)
    }
    function partsRead() {
        const held = {}
        for (const id of Object.keys(panel.partsHeld)) {
            const kept = panel.partsHeld[id], now = (panel.status.parts || []).find(p => p.id === id)
            if (now !== undefined && now.on !== kept.on && kept.reads < 1)
                held[id] = { on: kept.on, reads: kept.reads + 1 }
        }
        panel.partsHeld = held
    }
    // Notes or papers about to be switched on: what would travel, said first.
    property string asking: ""
    property string estimate: ""
    // The versions kept, shown on demand: part → file → versions; one being put back, said first.
    property bool showHistory: false
    property var history: []
    property string openFile: ""
    property var confirming: null
    property bool puttingBack: false
    // How this device reaches the folder: through a folder a sync app carries,
    // or Sioul keeping it in step with a Nextcloud itself, no sync app
    // (docs/database.md, "Kept in step by Sioul itself"); started off the window's thread.
    property bool byServer: false
    property bool starting: false
    // "Send everything again" pressed, its answer not read yet, and what it said before.
    property bool sending: false
    property string againBefore: ""
    // "Stop sharing" pressed: what stops and what stays, said first.
    property bool stopping: false
    // A sign-in through the server under way, or its result to read: the two ways wait meanwhile.
    readonly property bool joining: joinPanel.busy
    // Not shared yet, nothing joining: the two ways and their form.
    readonly property bool setting: !panel.status.on && !panel.joining
    // "Add a device" pressed: what a new device needs, said.
    property bool adding: false
    // "Put them back" pressed for held notes (their folder), its answer not come yet.
    property string bringingBack: ""
    // "Remove its files" pressed for a device (its id): what goes and what stays, said first ({text, live}).
    property string removing: ""
    property var removal: ({ text: "", live: false })
    // Where it was pressed: "" in the list of the devices that no longer count, "leaving" in what waits to leave the server.
    property string removingAt: ""

    function askRemoval(id, at) {
        panel.removal = JSON.parse(panel.sioul.deviceFiles(id) || "{}")
        panel.removing = id
        panel.removingAt = at || ""
    }
    // The sign-in's panel, for the window's pictures (main.qml's grabber).
    property alias join: joinPanel

    // The Porch's card ("Join your other devices"): Murena's sign-in, another
    // Nextcloud's address, or the folder of a sync app.
    function startJoin(how) {
        if (how === "folder") {
            panel.byServer = false
            folderField.forceActiveFocus()
            return
        }
        joinPanel.begin(how)
    }

    // "Send everything again", off the window's thread: what it did is read a few seconds later.
    function sendAgain() {
        panel.sending = true
        panel.againBefore = panel.status.again || ""
        sentAgain.tries = 0
        panel.sioul.shareSendAgain()
        sentAgain.restart()
    }

    function listHistory() {
        panel.sioul.shareHistory(historyFilter.text)
    }

    Connections {
        target: panel.sioul

        function onShareListed(versions) {
            panel.history = JSON.parse(versions || "[]")
        }
        function onSharePutBackDone(problem) {
            panel.puttingBack = false
            panel.confirming = null
            panel.problem = problem
            panel.listHistory()
            panel.reload()
        }
        function onShareWithheldBack(problem) {
            panel.bringingBack = ""
            panel.problem = problem
            panel.reload()
        }
        function onShareDaysTakenBack(said) {
            panel.problem = said
            panel.reload()
        }
        function onShareEstimated(estimate) {
            const counted = JSON.parse(estimate || "{}")
            if (counted.part === panel.asking)
                panel.estimate = counted.text || ""
        }
        function onShareStarted(problem) {
            panel.starting = false
            panel.problem = problem
            if (problem === "") {
                passphrase.clear()
                again.clear()
            }
            panel.reload()
        }
    }
    // Android: no folder dialog (it hands out content:// addresses, not paths);
    // the path typed, or one of the folders your other devices share through.
    readonly property bool android: Qt.platform.os === "android"
    property bool filesAccess: true
    property var candidates: []

    // Made off the window's thread (Asked.qml, issue #4): the state reads the sealed
    // folder and the keyring, the candidates walk your synced folders; the panel shows
    // at once, each when it comes.
    function reload() {
        panel.filesAccess = panel.sioul.filesAccess()
        statusAsked.args = folderField.text
        statusAsked.again()
    }
    readonly property Asked statusAsked: Asked {
        sioul: panel.sioul
        kind: "share-status"
        direct: () => panel.sioul.shareStatus(folderField.text)
        onArrived: text => {
            panel.status = JSON.parse(text)
            if (Object.keys(panel.partsHeld).length > 0)
                panel.partsRead()
            if (!folderField.activeFocus)
                folderField.text = panel.status.folder
            placeField.follow((panel.status.backup || {}).given || "")
            if (panel.status.on || !panel.filesAccess)
                panel.candidates = []
            else
                panel.candidatesAsked.again()
        }
    }
    readonly property Asked candidatesAsked: Asked {
        sioul: panel.sioul
        kind: "share-candidates"
        direct: () => panel.sioul.shareCandidates() || "[]"
        onArrived: text => panel.candidates = panel.status.on || !panel.filesAccess ? [] : JSON.parse(text).filter(c => c !== folderField.text)
    }

    // A folder typed or picked: what it holds is said at once.
    function choose(folder) {
        folderField.text = folder
        panel.reload()
    }

    spacing: 6
    onVisibleChanged: if (visible) panel.reload()
    Component.onCompleted: panel.reload()

    // While shown: news of the other computers as it comes.
    Timer {
        interval: 20000
        running: panel.visible
        repeat: true
        onTriggered: panel.reload()
    }

    ManualHeading {
        Layout.topMargin: 18
        sioul: panel.sioul
        theme: panel.theme
        text: panel.sioul.text("share-title")
        manual: "sharing#how-it-works"
        notes: [{ text: panel.sioul.text("share-help") }]
    }
    Label {
        Layout.fillWidth: true
        text: panel.sioul.text("share-help-short")
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: panel.theme.muted
    }
    // What Sioul keeps here is about this device, not about sharing: it has its own page,
    // Settings ▸ Sealing (StorePage.qml, 9 December 2026); one flat link to it here.
    Button {
        objectName: "shareStoreLink"
        // Its words' width, never more than the column's: a wider font or longer words never widen the page.
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        flat: true
        text: panel.sioul.text("share-store-link")
        icon.name: "go-next"
        icon.color: panel.theme.text
        onClicked: panel.storeAsked()
    }
    // The notes folder, where notes and papers travel from: said here, set on the Notes page alone.
    Label {
        objectName: "shareNotesFolder"
        readonly property var folder: panel.sioul.notesFolder ? JSON.parse(panel.sioul.notesFolder) : ({ state: "ready", path: "" })

        Layout.fillWidth: true
        Layout.topMargin: 6
        text: folder.state === "unset" ? panel.sioul.text("share-notes-folder-none") : panel.sioul.textWith("share-notes-folder", "path", folder.path || "")
        textFormat: Text.PlainText
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        color: panel.theme.text
    }
    // Folders of the notes that never travel (`share_never`, a setting that travels, so that
    // every device leaves the same folders out): one row each, with a word to let it travel
    // again, and a field to leave one out by its path from the notes folder.
    ColumnLayout {
        objectName: "shareNever"
        visible: panel.status.on === true
        Layout.fillWidth: true
        Layout.topMargin: 6
        spacing: 4

        ManualHeading {
            sioul: panel.sioul
            theme: panel.theme
            text: panel.sioul.text("share-never-title")
            minor: true
            notes: [{ text: panel.sioul.text("share-never-help") }]
        }
        Repeater {
            model: panel.status.never || []
            delegate: RowLayout {
                id: neverRow
                required property string modelData
                Layout.fillWidth: true
                Label {
                    Layout.fillWidth: true
                    text: neverRow.modelData
                    textFormat: Text.PlainText
                    elide: Text.ElideMiddle
                    color: panel.theme.text
                }
                Button {
                    objectName: "shareNeverTravel"
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    flat: true
                    // Its act waiting (an exchange runs): pressed once (review 97 R97-3).
                    enabled: !panel.shareActs.busy("never-remove", neverRow.modelData)
                    text: panel.sioul.text("share-never-travel-again")
                    // One folder taken out, applied on the worker to the list as it is then, so that
                    // an edit pressed meanwhile is never undone (review 97 R97-1).
                    onClicked: {
                        const folder = neverRow.modelData
                        panel.shareActs.act("never-remove", { folder: folder }, () => panel.sioul.setShareNever(JSON.stringify((panel.status.never || []).filter(f => f !== folder))), panel.acted)
                    }
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            TextField {
                id: neverField
                objectName: "shareNeverField"
                Layout.fillWidth: true
                placeholderText: panel.sioul.text("share-never-placeholder")
            }
            Button {
                objectName: "shareNeverAdd"
                implicitWidth: implicitContentWidth + leftPadding + rightPadding
                enabled: neverField.text.trim() !== "" && !panel.shareActs.busy("never-add", neverField.text.trim())
                text: panel.sioul.text("share-never-add")
                // One folder added, applied on the worker to the list as it is then (review 97 R97-1).
                onClicked: {
                    const folder = neverField.text.trim()
                    panel.shareActs.act("never-add", { folder: folder }, () => panel.sioul.setShareNever(JSON.stringify((panel.status.never || []).concat([folder]))), problem => {
                        if (problem === "" && neverField.text.trim() === folder)
                            neverField.text = ""
                        panel.acted(problem)
                    })
                }
            }
        }
    }
    // Where Sioul keeps its own lists (docs/notes-folder.md, "What lives where"): in the notes folder
    // until this device moved them, then in its own folder; the window of the move from here at any time.
    Label {
        objectName: "shareStorage"
        readonly property var view: panel.sioul.storageMove ? JSON.parse(panel.sioul.storageMove) : ({})

        Layout.fillWidth: true
        Layout.topMargin: 6
        // Where the lists are not known now (the state of the move lost): that, before anything.
        text: (view.lost || "") !== "" ? view.lost : (view.moved === true ? panel.sioul.textArgs("storage-line-moved", JSON.stringify({ papers: view.papers || "", letters: view.letters || "" })) : panel.sioul.text("storage-line-not"))
        textFormat: Text.PlainText
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        color: panel.theme.text
    }
    Button {
        objectName: "shareStorageOpen"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        implicitWidth: implicitContentWidth + leftPadding + rightPadding
        flat: true
        icon.name: "go-next"
        icon.color: panel.theme.text
        text: panel.sioul.text("storage-move-open")
        onClicked: panel.sioul.reminderOpened("storage-move", "", "")
    }
    // Sioul's old files, still in the notes folder after this device moved: never taken out by
    // themselves; one line with their count and "Take them out", greyed until every device
    // that counts has moved, naming those still to move; what the last press said.
    ColumnLayout {
        id: oldFiles

        readonly property var view: panel.sioul.storageMove ? JSON.parse(panel.sioul.storageMove) : ({})

        objectName: "shareOldFiles"
        visible: oldFiles.view.moved === true && (oldFiles.view.old_files || 0) > 0
        Layout.fillWidth: true
        spacing: 4

        Label {
            objectName: "shareOldFilesLine"
            Layout.fillWidth: true
            text: panel.sioul.textArgs("storage-old-files", JSON.stringify({ count: oldFiles.view.old_files || 0 }))
            textFormat: Text.PlainText
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            color: panel.theme.text
        }
        Label {
            objectName: "shareOldFilesWaiting"
            visible: (oldFiles.view.take_out_waiting || "") !== ""
            Layout.fillWidth: true
            text: oldFiles.view.take_out_waiting || ""
            textFormat: Text.PlainText
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            color: panel.theme.muted
        }
        Button {
            objectName: "shareOldFilesTakeOut"
            implicitWidth: implicitContentWidth + leftPadding + rightPadding
            enabled: oldFiles.view.take_out_open === true
            text: panel.sioul.text("storage-take-out")
            onClicked: panel.sioul.takeOutOldFiles()
        }
    }
    // What the last "Take them out" said, while the line shows or once it went.
    Label {
        objectName: "shareOldFilesTaken"
        readonly property var view: panel.sioul.storageMove ? JSON.parse(panel.sioul.storageMove) : ({})

        visible: (view.taken || "") !== ""
        Layout.fillWidth: true
        text: view.taken || ""
        textFormat: Text.PlainText
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        color: panel.theme.muted
    }
    Repeater {
        model: panel.status.lines

        // Where things stand, your other computers' names among it: plain text.
        delegate: Label {
            required property string modelData

            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: panel.theme.text
        }
    }
    Repeater {
        model: panel.status.problems

        delegate: Label {
            required property string modelData

            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: panel.theme.warm
        }
    }
    // On a phone sharing while another phone shares: whether this one replaces it, asked once.
    ManualHeading {
        visible: !!panel.status.replace
        Layout.topMargin: 6
        sioul: panel.sioul
        theme: panel.theme
        text: panel.status.replace ? panel.status.replace.ask : ""
        minor: true
        notes: [panel.status.replace ? { text: panel.sioul.text("join-replace-help") } : null]
    }
    Label {
        visible: !!panel.status.replace
        Layout.fillWidth: true
        text: panel.sioul.text("join-replace-help-short")
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: panel.theme.muted
    }
    Flow {
        visible: !!panel.status.replace
        Layout.fillWidth: true
        spacing: 8

        Button {
            text: panel.sioul.text("join-replace-yes")
            onClicked: {
                panel.problem = panel.sioul.joinReplace(panel.status.replace.id, true)
                panel.reload()
            }
        }
        Button {
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            flat: true
            text: panel.sioul.text("join-replace-no")
            onClicked: {
                panel.problem = panel.sioul.joinReplace(panel.status.replace.id, false)
                panel.reload()
            }
        }
    }
    // Not shared yet: joining through your Nextcloud's own sign-in (JoinPanel.qml);
    // its result stays to read once sharing is on.
    JoinPanel {
        id: joinPanel

        visible: !panel.status.on || joinPanel.busy
        Layout.topMargin: 6
        Layout.fillWidth: true
        sioul: panel.sioul
        theme: panel.theme
        onStepChanged: panel.reload()
    }
    // Android: the folder your sync app carries is read by its path, once Android allows it.
    Label {
        visible: panel.android && !panel.filesAccess && !panel.joining
        Layout.fillWidth: true
        text: panel.sioul.text("share-files-access")
        wrapMode: Text.Wrap
        color: panel.theme.text
    }
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: panel.android && !panel.filesAccess && !panel.joining
        text: panel.sioul.text("share-files-allow")
        onClicked: panel.sioul.askFilesAccess()
    }
    // The folders your other devices already share through: one tap.
    Label {
        visible: panel.candidates.length > 0 && !panel.byServer && !panel.joining
        Layout.fillWidth: true
        text: panel.sioul.text("share-found")
        wrapMode: Text.Wrap
        color: panel.theme.muted
    }
    Repeater {
        model: panel.byServer || panel.joining ? [] : panel.candidates

        delegate: Button {
            required property string modelData

            Layout.fillWidth: true
            flat: true
            text: panel.theme.plain(modelData)
            onClicked: panel.choose(modelData)
        }
    }
    // Not shared yet: how, the folder, and the passphrase.
    ColumnLayout {
        visible: panel.setting
        Layout.fillWidth: true
        spacing: 0

        RadioButton {
            Layout.fillWidth: true
            checked: !panel.byServer
            text: panel.sioul.text("share-mode-folder")
            onToggled: panel.byServer = !checked
        }
        RadioButton {
            Layout.fillWidth: true
            checked: panel.byServer
            text: panel.sioul.text("share-mode-server")
            onToggled: panel.byServer = checked
        }
        Label {
            visible: panel.byServer
            Layout.fillWidth: true
            text: panel.sioul.text((panel.status.servers || []).length > 0 ? "share-server-help" : "share-server-none")
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: panel.theme.muted
        }
    }
    GridLayout {
        visible: panel.setting
        Layout.fillWidth: true
        columns: 3
        columnSpacing: 8
        rowSpacing: 6

        Label {
            visible: !panel.byServer
            text: panel.sioul.text("share-folder")
            color: panel.theme.muted
        }
        TextField {
            id: folderField

            visible: !panel.byServer
            Layout.fillWidth: true
            placeholderText: panel.android ? "/storage/emulated/0/Documents/Sioul" : "~/Nextcloud/Sioul"
            onEditingFinished: panel.reload()
        }
        Button {
            visible: !panel.byServer
            text: panel.sioul.text("share-choose")
            onClicked: panel.android ? panel.browse() : folderPicker.open()
        }
        // Sioul keeping it itself: which account's server, and where among its files.
        Label {
            visible: panel.byServer
            text: panel.sioul.text("share-server-account")
            color: panel.theme.muted
        }
        PlainComboBox {
            id: accountBox

            visible: panel.byServer
            Layout.columnSpan: 2
            Layout.fillWidth: true
            model: (panel.status.servers || []).map(s => Object.assign({}, s, { label: panel.theme.plain(s.label) }))
            textRole: "label"
            valueRole: "id"
            Accessible.name: panel.sioul.text("share-server-account")
        }
        Label {
            visible: panel.byServer
            text: panel.sioul.text("share-server-place")
            color: panel.theme.muted
        }
        TextField {
            id: serverPlace

            visible: panel.byServer
            Layout.columnSpan: 2
            Layout.fillWidth: true
            // Typed by the person, never a name Sioul chooses: missing there, it is made under
            // this name (the hard rule of 3 December 2026). The example is a placeholder only.
            text: ""
            placeholderText: "Documents/Sioul"
            Accessible.name: panel.sioul.text("share-server-place")
        }
        Label {
            text: panel.sioul.text("share-passphrase")
            color: panel.theme.muted
        }
        PasswordField {
            id: passphrase

            Layout.columnSpan: 2
            Layout.fillWidth: true
            sioul: panel.sioul
        }
        Label {
            visible: panel.byServer || !panel.status.sealed
            text: panel.sioul.text("share-again")
            color: panel.theme.muted
        }
        PasswordField {
            id: again

            visible: panel.byServer || !panel.status.sealed
            Layout.columnSpan: 2
            Layout.fillWidth: true
            sioul: panel.sioul
        }
        Label {
            Layout.columnSpan: 3
            Layout.fillWidth: true
            text: panel.sioul.text(panel.byServer ? "share-server-passphrase-hint" : panel.status.sealed ? "share-passphrase-known" : "share-passphrase-hint")
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: panel.theme.muted
        }
    }
    Label {
        visible: panel.starting
        Layout.fillWidth: true
        text: panel.sioul.text("share-server-starting")
        wrapMode: Text.Wrap
        color: panel.theme.muted
    }
    Label {
        visible: panel.problem !== ""
        Layout.fillWidth: true
        text: panel.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: panel.theme.warm
    }
    // Start, exchange now, stop: on as many lines as a phone needs (OpenDyslexic's
    // « Échanger maintenant » and « Arrêter le partage » are 392 points side by side).
    Flow {
        Layout.fillWidth: true
        spacing: 8

        Button {
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            visible: panel.setting
            enabled: !panel.starting && (!panel.byServer || (panel.status.servers || []).length > 0)
            highlighted: true
            text: panel.sioul.text("share-start")
            onClicked: {
                // Sioul keeping it itself: the server asked off the window's thread, `shareStarted` brings the end.
                if (panel.byServer) {
                    panel.starting = true
                    panel.problem = ""
                    panel.sioul.startSharingOnServer(accountBox.currentValue || "", serverPlace.text, passphrase.text, again.text)
                    return
                }
                panel.problem = panel.sioul.startSharing(folderField.text, passphrase.text, again.text)
                if (panel.problem === "") {
                    passphrase.clear()
                    again.clear()
                }
                panel.reload()
            }
        }
        Button {
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            visible: panel.status.on
            text: panel.sioul.text("share-now")
            onClicked: {
                panel.sioul.shareNow()
                panel.reload()
            }
        }
        Button {
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            visible: panel.status.on && !panel.stopping
            enabled: !panel.shareActs.busy("stop")
            flat: true
            text: panel.sioul.text("share-stop")
            onClicked: panel.stopping = true
        }
    }
    // What stopping does, then a word: nothing goes until it is said.
    RowLayout {
        visible: panel.status.on && panel.stopping
        Layout.fillWidth: true
        spacing: 4

        Label {
            Layout.fillWidth: true
            text: panel.sioul.text("share-stop-ask-short")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: panel.theme.text
        }
        ManualButton {
            sioul: panel.sioul
            theme: panel.theme
            about: panel.sioul.text("share-stop")
            notes: [{ text: panel.sioul.text("share-stop-ask") }]
        }
    }
    Flow {
        visible: panel.status.on && panel.stopping
        Layout.fillWidth: true
        spacing: 8

        Button {
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
            enabled: !panel.shareActs.busy("stop")
            text: panel.sioul.text("share-stop-confirm")
            onClicked: {
                panel.stopping = false
                panel.shareActs.act("stop", {}, () => panel.sioul.stopSharing(), panel.acted)
            }
        }
        Button {
            flat: true
            text: panel.sioul.text("ui-cancel")
            onClicked: panel.stopping = false
        }
    }
    // Your devices have a tab of their own, the next one (DevicesTab.qml;
    // docs/database.md, "Devices"): what each is, when it last shared, what
    // it is for, and forgetting one. Nothing here says so again.
    // The devices that no longer count here (they left, you forgot them,
    // another replaces them) whose files are still in the folder: each with
    // "Remove its files".
    Label {
        visible: panel.status.on && (panel.status.gone_devices || []).length > 0
        Layout.topMargin: 12
        Layout.fillWidth: true
        text: panel.sioul.text("share-devices-gone")
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: panel.theme.text
    }
    Repeater {
        model: panel.status.on ? (panel.status.gone_devices || []) : []

        delegate: ColumnLayout {
            id: gone

            required property var modelData

            Layout.fillWidth: true
            spacing: 2

            Label {
                Layout.fillWidth: true
                text: gone.modelData.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: panel.theme.text
            }
            Label {
                Layout.fillWidth: true
                text: gone.modelData.state
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }
            Button {
                visible: panel.removing !== gone.modelData.id
                // Its removal waiting (an exchange runs): offered again once answered (review 97 R97-3).
                enabled: !panel.shareActs.busy("device-files", gone.modelData.id)
                flat: true
                text: panel.sioul.text("share-device-remove")
                onClicked: panel.askRemoval(gone.modelData.id)
            }
            RemovalAsked {
                visible: panel.removing === gone.modelData.id
                Layout.fillWidth: true
                host: panel
                deviceId: gone.modelData.id
            }
        }
    }
    // On a computer that shares: what a new device needs, in a few lines, on a press.
    Button {
        visible: (panel.status.add_device || []).length > 0
        Layout.topMargin: 6
        flat: true
        checkable: true
        checked: panel.adding
        text: panel.sioul.text("share-add-title")
        onToggled: panel.adding = checked
    }
    Repeater {
        model: panel.adding ? (panel.status.add_device || []) : []

        delegate: Label {
            required property string modelData

            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: panel.theme.text
        }
    }
    // This device's own build (docs/building.md, "Which build").
    Label {
        visible: (panel.status.build || "") !== ""
        Layout.topMargin: 6
        Layout.fillWidth: true
        text: panel.status.build || ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: panel.theme.muted
    }
    // The other devices' files fetched from the server too (docs/database.md,
    // "Fetched from the server too"): where it stands, this device's switch,
    // and the folder's place there, given by hand when it is not found.
    RowLayout {
        visible: panel.backup.shown === true
        Layout.topMargin: 12
        Layout.fillWidth: true
        spacing: 8

        Switch {
            Layout.alignment: Qt.AlignTop
            checked: panel.backup.on === true
            Accessible.name: panel.sioul.text("share-backup-switch")
            onToggled: {
                panel.problem = panel.sioul.setShareBackup(checked)
                panel.reload()
                lookAgain.restart()
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1

            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: panel.sioul.text("share-backup-switch")
                    wrapMode: Text.Wrap
                    color: panel.theme.text
                }
                ManualButton {
                    sioul: panel.sioul
                    theme: panel.theme
                    about: panel.sioul.text("share-backup-switch")
                    notes: [{ text: panel.sioul.text("share-backup-help") }]
                }
            }
            // From where, and since when; or why not, in words.
            Label {
                visible: text !== ""
                Layout.fillWidth: true
                text: panel.backup.line || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.text
            }
        }
    }
    Label {
        visible: placeRow.visible
        Layout.fillWidth: true
        text: panel.sioul.text("share-backup-place")
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: panel.theme.muted
    }
    RowLayout {
        id: placeRow

        visible: panel.backup.shown === true && panel.backup.on === true && (panel.backup.found !== true || (panel.backup.given || "") !== "")
        Layout.fillWidth: true
        spacing: 8

        TextField {
            id: placeField

            objectName: "shareBackupPlace"
            // The place Sioul last said: words typed over it and not looked for yet stay.
            property string said: ""
            function follow(given) {
                const untouched = placeField.text === placeField.said
                placeField.said = given
                if (untouched && !placeField.activeFocus)
                    placeField.text = given
            }

            Layout.fillWidth: true
            placeholderText: "Documents/Sioul"
            Accessible.name: panel.sioul.text("share-backup-place")
            onAccepted: lookThere.clicked()
        }
        Button {
            id: lookThere

            text: panel.sioul.text("share-backup-look")
            onClicked: {
                panel.problem = panel.sioul.shareBackupPlace(placeField.text)
                // Given: what Sioul makes of it is shown next.
                if (panel.problem === "")
                    placeField.said = placeField.text
                panel.reload()
                lookAgain.restart()
            }
        }
    }
    // Looked for off the window's thread: said a few seconds later.
    Timer {
        id: lookAgain

        interval: 4000
        onTriggered: panel.reload()
    }
    // This device's own files sent to that server too, beside the sync app
    // (docs/database.md, "Sent to the server too"): the switch, and where it stands.
    RowLayout {
        visible: panel.backup.shown === true && panel.backup.on === true
        Layout.fillWidth: true
        spacing: 8

        Switch {
            Layout.alignment: Qt.AlignTop
            checked: panel.backup.send === true
            Accessible.name: panel.backup.send_switch || ""
            onToggled: {
                panel.problem = panel.sioul.setShareSend(checked)
                panel.reload()
                lookAgain.restart()
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1

            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: panel.backup.send_switch || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: panel.theme.text
                }
                ManualButton {
                    sioul: panel.sioul
                    theme: panel.theme
                    about: panel.backup.send_switch || ""
                    notes: [{ text: panel.sioul.text("share-send-help") }]
                }
            }
            Label {
                visible: text !== ""
                Layout.fillWidth: true
                text: panel.backup.send_line || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.text
            }
        }
    }
    // "Send everything again": for a sync app late, or a server that lost
    // files; what it did, said under it once done.
    RowLayout {
        visible: panel.status.can_again === true
        Layout.fillWidth: true
        spacing: 8

        Button {
            id: sendAgain

            text: panel.sioul.text("share-send-again")
            onClicked: panel.sendAgain()
        }
        ManualButton {
            sioul: panel.sioul
            theme: panel.theme
            about: panel.sioul.text("share-send-again")
            notes: [{ text: panel.sioul.text("share-send-again-help") }]
        }
        Label {
            Layout.fillWidth: true
            text: panel.sending ? panel.sioul.text("share-send-again-sending") : ""
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: panel.theme.muted
        }
    }
    Label {
        visible: panel.status.can_again === true && text !== "" && !panel.sending
        Layout.fillWidth: true
        text: panel.status.again || ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: panel.theme.text
    }
    // Sent off the window's thread, after any send running: read again every
    // three seconds until its answer comes, a minute at most.
    Timer {
        id: sentAgain

        property int tries: 0

        interval: 3000
        repeat: true
        onTriggered: {
            sentAgain.tries += 1
            panel.reload()
            if ((panel.status.again || "") !== panel.againBefore || sentAgain.tries >= 20) {
                panel.sending = false
                sentAgain.stop()
            }
        }
    }
    // What travels from this device: each part's switch, what it carries, when it last exchanged.
    ManualHeading {
        Layout.topMargin: 12
        sioul: panel.sioul
        theme: panel.theme
        text: panel.sioul.text("share-parts")
        minor: true
        notes: [
            { text: panel.sioul.text("share-parts-help") },
            { text: panel.sioul.text("share-not-shared") }
        ]
    }
    Repeater {
        model: panel.status.parts || []

        delegate: RowLayout {
            id: part

            required property var modelData
            // Whether a sync app carries the notes folder: asked of the notes and papers alone.
            readonly property string carriedAsk: part.modelData.id === "clients" ? "" : panel.status.carried_ask || ""

            Layout.fillWidth: true
            spacing: 8

            Switch {
                objectName: "sharePart:" + part.modelData.id
                // While its act waits (an exchange runs), the value asked, never the status read
                // meanwhile; pressed again only once answered (review 97 R97-3). Answered with no
                // problem, still the value asked until a status read agrees (R97-12).
                readonly property var askedNow: panel.shareActs.asked("part", part.modelData.id)
                readonly property var heldNow: panel.partsHeld[part.modelData.id] || null

                Layout.alignment: Qt.AlignTop
                // What is said before it is switched on waits for its word: off until then.
                checked: panel.asking === part.modelData.id ? false : askedNow !== null ? askedNow.on === true : heldNow !== null ? heldNow.on === true : part.modelData.on
                // Refused here (a sync app carries the notes folder): it can only be switched off.
                enabled: (part.modelData.refused === "" || part.modelData.on) && askedNow === null
                Accessible.name: part.modelData.name
                onToggled: {
                    // Notes and papers: what would travel is said before they are switched on.
                    if (checked && (part.modelData.id === "notes" || part.modelData.id === "papers")) {
                        // Let go first: pressed again while it asks, the switch is read again, off.
                        panel.asking = ""
                        panel.asking = part.modelData.id
                        panel.estimate = ""
                        panel.sioul.shareEstimate(part.modelData.id)
                        panel.reload()
                    } else if (checked && part.modelData.id === "clients") {
                        // Clients' files: whose version stands is said first.
                        panel.asking = ""
                        panel.asking = "clients"
                        panel.estimate = panel.sioul.text("clients-share-again")
                        panel.reload()
                    } else {
                        const id = part.modelData.id, on = checked
                        panel.shareActs.act("part", { part: id, on: on }, () => panel.sioul.setSharePart(id, on), problem => panel.partActed(id, on, problem))
                    }
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Label {
                    Layout.fillWidth: true
                    text: part.modelData.name
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: panel.theme.text
                }
                Label {
                    Layout.fillWidth: true
                    text: part.modelData.carries
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: part.modelData.last
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: panel.theme.muted
                }
                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: part.modelData.refused
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.warm
                }
                // On a phone the refusal is a guess (Sioul cannot read the sync app's settings there): you say.
                Button {
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    visible: part.modelData.guessed === true
                    enabled: !panel.shareActs.busy("carried")
                    flat: true
                    text: panel.sioul.text("share-carried-wrong")
                    onClicked: panel.shareActs.act("carried", { carried: false }, () => panel.sioul.setNotesCarried(false), panel.acted)
                }
                // Switching notes or papers on: how much would travel, then a word.
                Label {
                    visible: panel.asking === part.modelData.id
                    Layout.fillWidth: true
                    text: panel.estimate !== "" ? panel.estimate : panel.sioul.text("share-estimating")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.text
                }
                // On a phone, asked first: does a sync app there carry the notes folder?
                Label {
                    visible: panel.asking === part.modelData.id && panel.estimate !== "" && part.carriedAsk !== ""
                    Layout.fillWidth: true
                    text: part.carriedAsk
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.text
                }
                Flow {
                    visible: panel.asking === part.modelData.id && panel.estimate !== ""
                    Layout.fillWidth: true
                    spacing: 8

                    Button {
                        width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                        highlighted: true
                        enabled: !panel.shareActs.busy("carried") && !panel.shareActs.busy("part", part.modelData.id)
                        text: panel.sioul.text(part.carriedAsk !== "" ? "share-carried-not" : "share-switch-on")
                        onClicked: {
                            const id = part.modelData.id
                            const switchOn = () => panel.shareActs.act("part", { part: id, on: true }, () => panel.sioul.setSharePart(id, true), problem => panel.partActed(id, true, problem))
                            if (part.carriedAsk !== "")
                                panel.shareActs.act("carried", { carried: false }, () => panel.sioul.setNotesCarried(false), problem => problem === "" ? switchOn() : panel.acted(problem))
                            else
                                switchOn()
                            panel.asking = ""
                        }
                    }
                    Button {
                        visible: part.carriedAsk !== ""
                        enabled: !panel.shareActs.busy("carried")
                        text: panel.sioul.text("share-carried-yes")
                        onClicked: {
                            panel.shareActs.act("carried", { carried: true }, () => panel.sioul.setNotesCarried(true), panel.acted)
                            panel.asking = ""
                        }
                    }
                    Button {
                        flat: true
                        text: panel.sioul.text("ui-cancel")
                        onClicked: panel.asking = ""
                    }
                }
            }
        }
    }
    // The health file's medicines gone though Sioul took none out, here or on
    // another device: held, said, taken out when asked (the check of 1b6795e, H5).
    Repeater {
        model: panel.status.medicines || []

        delegate: ColumnLayout {
            id: medicines

            required property var modelData

            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: medicines.modelData.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: panel.theme.warm
            }
            Button {
                enabled: !panel.shareActs.busy("medicines", medicines.modelData.file)
                text: panel.theme.plain(medicines.modelData.button)
                onClicked: {
                    const file = medicines.modelData.file
                    panel.shareActs.act("medicines", { file: file }, () => panel.sioul.shareTakeOutMedicines(file), panel.acted)
                }
            }
        }
    }
    // The days' file that does not read here: said, and taken back from the other devices on a
    // word, on a thread of its own (`shareSetAsideDays`, its answer by `shareDaysTakenBack`).
    Repeater {
        model: panel.status.days || []

        delegate: ColumnLayout {
            id: days

            required property var modelData

            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: days.modelData.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: panel.theme.warm
            }
            Button {
                objectName: "shareDaysTakeBack"
                text: panel.theme.plain(days.modelData.button)
                onClicked: panel.sioul.shareSetAsideDays()
            }
        }
    }
    // Notes or papers gone at once here: held, said, taken out everywhere on a word.
    Repeater {
        model: panel.status.vanished || []

        delegate: ColumnLayout {
            id: vanished

            required property var modelData

            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: vanished.modelData.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: panel.theme.warm
            }
            Button {
                enabled: !panel.shareActs.busy("gone", vanished.modelData.store)
                text: panel.sioul.text("share-vanished-confirm")
                onClicked: {
                    const store = vanished.modelData.store
                    panel.shareActs.act("gone", { store: store }, () => panel.sioul.shareConfirmGone(store), panel.acted)
                }
            }
        }
    }
    // Notes or papers gone many at once here, held until they leave your
    // other devices by themselves: said as long as it lasts, with what you
    // may do; nothing has to be pressed.
    Repeater {
        model: panel.status.withheld || []

        delegate: ColumnLayout {
            id: held

            required property var modelData

            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: held.modelData.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: panel.theme.text
            }
            Label {
                Layout.fillWidth: true
                text: held.modelData.leaves
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }
            Label {
                visible: text !== ""
                Layout.fillWidth: true
                text: held.modelData.size || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    enabled: panel.bringingBack === ""
                    text: panel.sioul.text(panel.bringingBack === held.modelData.store ? "porch-withheld-putting-back" : "porch-withheld-put-back")
                    onClicked: {
                        panel.problem = ""
                        panel.bringingBack = held.modelData.store
                        panel.sioul.sharePutBackWithheld(held.modelData.store)
                    }
                }
                Button {
                    enabled: panel.bringingBack === "" && !panel.shareActs.busy("withheld-out", held.modelData.store)
                    text: panel.sioul.text("porch-withheld-take-out")
                    onClicked: {
                        const store = held.modelData.store
                        panel.shareActs.act("withheld-out", { store: store }, () => panel.sioul.shareTakeOutWithheld(store), panel.acted)
                    }
                }
            }
        }
    }
    // The folder's weight here with the room left on its server, then what it
    // is made of, the largest first: sizes, never a file's name.
    Repeater {
        model: panel.status.space || []

        delegate: Label {
            required property int index
            required property string modelData

            objectName: "shareSpace" + index
            Layout.topMargin: index === 0 ? 12 : 0
            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: index === 0 ? panel.theme.text : panel.theme.muted
        }
    }
    // What this device takes out of the folder and its server, and why each
    // waits (docs/database.md, "Old contents go"): sizes, never a file's name;
    // a device it waits for named, with "Forget it and remove its files…".
    Label {
        visible: (panel.status.leaving || []).length > 0
        Layout.topMargin: 12
        Layout.fillWidth: true
        text: panel.sioul.text("share-leaving-title")
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: panel.theme.text
    }
    Repeater {
        model: panel.status.leaving || []

        delegate: ColumnLayout {
            id: leaving

            required property var modelData

            Layout.fillWidth: true
            spacing: 2

            Label {
                Layout.fillWidth: true
                text: leaving.modelData.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }
            Button {
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: leaving.modelData.device !== "" && panel.removing !== leaving.modelData.device
                enabled: !panel.shareActs.busy("device-files", leaving.modelData.device)
                flat: true
                text: panel.sioul.text("share-device-remove-live")
                onClicked: panel.askRemoval(leaving.modelData.device, "leaving")
            }
            RemovalAsked {
                visible: leaving.modelData.device !== "" && panel.removing === leaving.modelData.device && panel.removingAt === "leaving"
                Layout.fillWidth: true
                host: panel
                deviceId: leaving.modelData.device
            }
        }
    }

    // Earlier versions: what a file held before another device's change was
    // written into it, kept on this device; part, then file, then its versions.
    RowLayout {
        Layout.topMargin: 6
        spacing: 4

        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            flat: true
            text: panel.sioul.text(panel.showHistory ? "share-history-hide" : "share-history-show")
            onClicked: {
                panel.showHistory = !panel.showHistory
                if (panel.showHistory)
                    panel.listHistory()
            }
        }
        ManualButton {
            sioul: panel.sioul
            theme: panel.theme
            about: panel.sioul.text("share-history-show")
            notes: [{ text: panel.sioul.text("share-history-help") }]
        }
    }
    ColumnLayout {
        visible: panel.showHistory
        Layout.fillWidth: true
        spacing: 4

        // A part of a file's name: those that hold it.
        TextField {
            id: historyFilter

            Layout.fillWidth: true
            placeholderText: panel.sioul.text("share-history-filter")
            onTextEdited: filterTimer.restart()
        }
        Timer {
            id: filterTimer

            interval: 300
            onTriggered: panel.listHistory()
        }
        Label {
            visible: panel.history.length === 0
            Layout.fillWidth: true
            text: panel.sioul.text("share-history-empty")
            wrapMode: Text.Wrap
            color: panel.theme.muted
        }
        Repeater {
            model: panel.history

            delegate: ColumnLayout {
                id: keptPart

                required property var modelData

                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.topMargin: 6
                    Layout.fillWidth: true
                    text: keptPart.modelData.name
                    textFormat: Text.PlainText
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                    color: panel.theme.text
                }
                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: keptPart.modelData.more
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                Repeater {
                    model: keptPart.modelData.files

                    delegate: ColumnLayout {
                        id: keptFile

                        required property var modelData
                        readonly property string key: keptPart.modelData.part + "\u001f" + modelData.file

                        Layout.fillWidth: true
                        spacing: 2

                        // The file: its versions open beneath it.
                        ItemDelegate {
                            id: fileRow

                            Layout.fillWidth: true
                            text: keptFile.modelData.shown + "  ·  " + keptFile.modelData.count
                            Accessible.name: text
                            onClicked: panel.openFile = panel.openFile === keptFile.key ? "" : keptFile.key

                            contentItem: Label {
                                text: fileRow.text
                                textFormat: Text.PlainText
                                wrapMode: Text.WrapAnywhere
                                color: panel.theme.text
                            }
                        }
                        Repeater {
                            model: panel.openFile === keptFile.key ? keptFile.modelData.versions : []

                            delegate: ColumnLayout {
                                id: version

                                required property var modelData
                                readonly property bool asked: panel.confirming !== null && panel.confirming.stamp === modelData.stamp && panel.confirming.file === keptFile.modelData.file

                                Layout.fillWidth: true
                                Layout.leftMargin: 16
                                spacing: 4

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8

                                    Label {
                                        Layout.fillWidth: true
                                        text: version.modelData.when + "  ·  " + version.modelData.size
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: panel.theme.text
                                    }
                                    Button {
                                        visible: !version.asked
                                        enabled: !panel.puttingBack
                                        text: panel.sioul.text("share-put-back")
                                        onClicked: panel.confirming = { part: keptPart.modelData.part, file: keptFile.modelData.file, stamp: version.modelData.stamp, text: panel.sioul.sharePutBackPreview(keptPart.modelData.part, keptFile.modelData.file, version.modelData.stamp) }
                                    }
                                }
                                // What putting it back changes, then a word.
                                Label {
                                    visible: version.asked
                                    Layout.fillWidth: true
                                    text: version.asked ? panel.confirming.text : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: panel.theme.text
                                }
                                Flow {
                                    visible: version.asked
                                    Layout.fillWidth: true
                                    spacing: 8

                                    Button {
                                        highlighted: true
                                        enabled: !panel.puttingBack
                                        text: panel.sioul.text(panel.puttingBack ? "share-putting-back" : "share-put-back")
                                        onClicked: {
                                            panel.puttingBack = true
                                            panel.sioul.sharePutBack(panel.confirming.part, panel.confirming.file, panel.confirming.stamp)
                                        }
                                    }
                                    Button {
                                        flat: true
                                        enabled: !panel.puttingBack
                                        text: panel.sioul.text("ui-cancel")
                                        onClicked: panel.confirming = null
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // On Android, Sioul's own browser (FolderBrowser.qml): the system's picker
    // refuses the phone's storage. It opens in Documents, where Murena's eDrive
    // keeps what it syncs.
    function browse() {
        if (browser.item === null)
            browser.setSource("FolderBrowser.qml", { sioul: panel.sioul, theme: panel.theme })
        browser.made.begin(folderField.text !== "" ? folderField.text : "/storage/emulated/0/Documents")
    }

    Loader {
        id: browser

        // What it holds, once made.
        readonly property var made: browser.item
    }
    Connections {
        target: browser.item

        function onChosen(path) {
            panel.choose(path)
        }
    }

    FolderDialog {
        id: folderPicker

        // On Windows the address is file:///C:/…: its path is C:/…, not /C:/…;
        // on Android, a folder of the phone's storage (Theme.localPath).
        onAccepted: {
            const path = panel.theme.localPath(folderPicker.selectedFolder)
            if (path === "")
                panel.problem = panel.sioul.text("folder-not-on-device")
            else
                panel.choose(path)
        }
    }
}
