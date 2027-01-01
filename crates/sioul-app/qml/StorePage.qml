// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Sealing (docs/store.md, "Its settings";
// storesettings.rs): one page for what Sioul keeps on this device, sealed or
// in clear, on computers and phones. The calm view first: whether it is
// sealed, what is sealed and what stays in clear, how it opens, which ways
// back exist. Then each act, in a headed card of its own that says what
// happens: seal it or put it back in clear, the passphrase changed, added or
// taken out, a new recovery code, a security key as a way back, a copy in
// clear, the check. Every act runs away from the window, its progress on the
// page, one at a time; stopped half way (Sioul closed, the battery out), the
// next start goes on or rolls back, never leaves half of it.
//
// "How it opens" is a list of ways it opens, each with its card: today the
// keyring at the start of the session (Android's keystore on a phone), or a
// passphrase at each start where there is no keyring. A lock opened by a
// security key alone joins this list later, with a card of its own.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

ColumnLayout {
    id: store

    objectName: "storePage"

    required property var sioul
    required property var theme
    // What the page shows (`storePage`), read again while an act runs and after.
    property var page: ({})
    readonly property bool busy: (store.page.busy || "") !== "" || store.page.closing === true
    readonly property var ways: store.page.ways || []
    readonly property bool hasPassphrase: store.ways.some(w => w.kind === "passphrase")
    readonly property bool hasCode: store.ways.some(w => w.kind === "code")
    readonly property var cards: store.ways.filter(w => w.kind === "card")
    // What the last act said ({ok, said}), shown in the card that asked it, or on the page.
    readonly property var result: store.page.result || null

    function look() {
        store.page = typeof store.sioul.storePage === "function" ? JSON.parse(store.sioul.storePage() || "{}") : ({})
    }
    // A phone whose store did not open: a way back typed here (phonestore.rs, `open_again`).
    function openAgain(way, typed) {
        store.sioul.openAgainHere(way, typed)
        store.look()
    }
    // A way back's name, its words written out so that the messages' check finds each one.
    function wayName(kind) {
        switch (kind) {
        case "passphrase":
            return store.sioul.text("store-way-passphrase")
        case "code":
            return store.sioul.text("store-way-code")
        case "card":
            return store.sioul.text("store-way-card")
        }
        return kind
    }
    // What stays in clear, by name.
    function folderName(what) {
        switch (what) {
        case "notes":
            return store.sioul.text("store-folder-notes")
        case "papers":
            return store.sioul.text("store-folder-papers")
        case "letters":
            return store.sioul.text("store-folder-letters")
        }
        return what
    }
    // A way it opens: its name, its line, its card's paragraphs.
    function opensName(kind) {
        switch (kind) {
        case "keyring":
            return store.sioul.text("store-opens-keyring")
        case "keystore":
            return store.sioul.text("store-opens-keystore")
        case "passphrase-start":
            return store.sioul.text("store-opens-passphrase")
        }
        return kind
    }
    function opensAbout(kind) {
        switch (kind) {
        case "keyring":
            return store.sioul.text("store-opens-keyring-about")
        case "keystore":
            return store.sioul.text("store-opens-keystore-about")
        case "passphrase-start":
            return store.sioul.text("store-opens-passphrase-about")
        }
        return ""
    }
    function opensDetails(kind) {
        switch (kind) {
        case "keyring":
            return store.sioul.text("store-opens-keyring-details")
        case "keystore":
            return store.sioul.text("store-opens-keystore-details")
        case "passphrase-start":
            return store.sioul.text("store-opens-passphrase-details")
        }
        return ""
    }

    spacing: 14
    Component.onCompleted: store.look()

    Timer {
        interval: 500
        repeat: true
        // The logs of a profile in clear are looked at on a thread: asked again until it is done.
        running: store.busy || store.page.looking === true
        onTriggered: store.look()
        // The act ended: read once more, so that what it said shows.
        onRunningChanged: {
            if (!running)
                store.look()
        }
    }

    // The calm view: sealed or not, what is sealed, what stays in clear, how it opens, its ways back.
    Section {
        objectName: "storeNow"
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-now-title")
        sioul: store.sioul
        manual: "settings#sealing"
        notes: [
            store.page.lists_clear === true ? { text: store.sioul.text("store-lists-clear") } : null,
            store.page.lost === true ? { text: store.sioul.text("store-phone-lost") } : null
        ]
        body.spacing: 10

        Label {
            objectName: "storeState"
            Layout.fillWidth: true
            text: store.sioul.text(store.page.sealed ? "store-state-sealed" : "store-state-clear")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            font.bold: true
            color: store.theme.text
        }
        Label {
            Layout.fillWidth: true
            text: store.sioul.text(store.page.sealed ? "store-what-sealed" : "store-what-would-be-sealed")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        Label {
            Layout.fillWidth: true
            text: store.sioul.text("store-what-clear")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        Repeater {
            model: store.page.outside || []

            Label {
                required property var modelData

                Layout.fillWidth: true
                Layout.leftMargin: 12
                text: store.folderName(modelData.what) + " · " + modelData.path + (modelData.sealed ? " · " + store.sioul.text("store-folder-sealed-here") : "")
                textFormat: Text.PlainText
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                color: store.theme.muted
            }
        }
        // Sioul's lists still in the notes folder: in clear there until they move to Sioul's own folder.
        Label {
            objectName: "storeListsClear"
            visible: store.page.lists_clear === true
            Layout.fillWidth: true
            text: store.sioul.text("store-lists-clear-short")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.warm
        }
        // How it opens now, in a line; each way's card below.
        Label {
            objectName: "storeOpensNow"
            visible: (store.page.opens || []).length > 0
            Layout.fillWidth: true
            text: (store.page.opens || []).map(o => store.opensAbout(o.kind)).join(" ")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        // Its ways back in a line; none, what a lost keyring entry would cost, plainly.
        Label {
            objectName: "storeWaysNow"
            visible: store.page.sealed === true
            Layout.fillWidth: true
            text: store.ways.length === 0 ? store.sioul.text(store.page.sharing ? "store-ways-none" : "store-ways-none-alone") : store.sioul.text("store-ways-kept") + " " + store.ways.map(w => store.wayName(w.kind)).join(", ")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.ways.length === 0 ? store.theme.warm : store.theme.text
        }
        // A phone's code made before one was known to be shown whole: said until a new one is kept.
        Label {
            objectName: "storeCodeCut"
            visible: store.ways.some(w => w.kind === "code" && w.cut === true)
            Layout.fillWidth: true
            text: store.sioul.text("store-code-may-be-cut")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.warm
        }
        // An act under way, and what the last one said.
        Label {
            objectName: "storeProgress"
            visible: (store.page.line || "") !== ""
            Layout.fillWidth: true
            text: store.page.line || ""
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        ProgressBar {
            visible: (store.page.line || "") !== ""
            Layout.fillWidth: true
            indeterminate: true
        }
        Label {
            objectName: "storeSaid"
            visible: (store.page.said || "") !== "" && !store.busy
            Layout.fillWidth: true
            text: store.page.said || ""
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        // A sealing under way stops for now, between two turns of its move; one stopped goes on
        // where it stopped, as the next start does by itself (phonestore.rs).
        Button {
            objectName: "storeStop"
            visible: store.page.stoppable === true
            text: store.sioul.text("store-phone-note-stop")
            onClicked: {
                store.sioul.sealStop()
                store.look()
            }
        }
        Button {
            objectName: "storeGoOn"
            visible: store.page.go_on === true && !store.busy
            text: store.sioul.text("store-phone-go-on")
            onClicked: {
                store.sioul.sealGoOn()
                store.look()
            }
        }
        // A phone: why the sealing is not offered, or its key gone and starting again.
        Label {
            objectName: "storeWhy"
            visible: (store.page.why || "") !== ""
            Layout.fillWidth: true
            text: store.page.why || ""
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        Label {
            objectName: "storeLost"
            visible: store.page.lost === true
            Layout.fillWidth: true
            text: store.sioul.text("store-phone-lost-short")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        // A way back typed here, a phone having no screen before the window: what opens the store
        // again, or the reason why it does not. What was typed stays until it opens.
        ColumnLayout {
            objectName: "storeWayBack"
            visible: store.page.way_back === true
            Layout.fillWidth: true
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: store.sioul.text("store-phone-way-back")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            Label {
                Layout.fillWidth: true
                text: store.sioul.text("store-gate-code")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                font.bold: true
                color: store.theme.text
            }
            // The whole code in view, on as many lines as it takes.
            TextArea {
                id: backCode

                objectName: "storeBackCode"
                Layout.fillWidth: true
                font.family: "monospace"
                font.pixelSize: 18
                wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                Accessible.name: store.sioul.text("store-gate-code")
            }
            Button {
                objectName: "storeBackCodeOpen"
                enabled: backCode.text.trim() !== "" && !store.busy
                text: store.sioul.text("store-gate-use")
                onClicked: store.openAgain("code", backCode.text)
            }
            Label {
                visible: store.hasPassphrase
                Layout.fillWidth: true
                text: store.sioul.text("store-gate-passphrase")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                font.bold: true
                color: store.theme.text
            }
            PasswordField {
                id: backPassphrase

                objectName: "storeBackPassphrase"
                visible: store.hasPassphrase
                sioul: store.sioul
                Layout.fillWidth: true
                Accessible.name: store.sioul.text("store-gate-passphrase")
            }
            Button {
                objectName: "storeBackPassphraseOpen"
                visible: store.hasPassphrase
                enabled: backPassphrase.text !== "" && !store.busy
                text: store.sioul.text("store-gate-use")
                onClicked: store.openAgain("passphrase", backPassphrase.text)
            }
            Label {
                objectName: "storeBackSaid"
                visible: store.result !== null
                Layout.fillWidth: true
                text: store.result ? store.result.said : ""
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.warm
            }
        }
        Button {
            objectName: "storeStartAgain"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: store.page.lost === true
            text: store.sioul.text("store-phone-start-again")
            onClicked: againAsk.ask(store.sioul.text("store-phone-start-again-title"), store.sioul.text("store-phone-start-again-sentence"), store.sioul.text("store-gate-start-again-yes"))
        }
    }

    // Sealed or in clear: the one act that changes it, in its card.
    Section {
        objectName: "storeSealing"
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-sealing-title")
        body.spacing: 10

        Label {
            Layout.fillWidth: true
            text: store.sioul.text(store.page.sealed ? "store-unseal-help" : "store-seal-help")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.text
        }
        Button {
            objectName: "storeSealOpen"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: store.page.seal === true
            text: store.sioul.text("store-seal-open")
            onClicked: sealCard.begin()
        }
        Button {
            objectName: "storeUnsealOpen"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: store.page.unseal === true
            text: store.sioul.text("store-unseal-open")
            onClicked: unsealCard.open()
        }
    }

    // How it opens: a list of ways, each with its card.
    Section {
        objectName: "storeOpens"
        visible: (store.page.opens || []).length > 0
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-opens-title")
        body.spacing: 10

        Repeater {
            model: store.page.opens || []

            RowLayout {
                id: opensRow

                required property var modelData

                objectName: "storeOpens:" + opensRow.modelData.kind
                Layout.fillWidth: true
                spacing: 8

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        text: store.opensName(opensRow.modelData.kind)
                        textFormat: Text.PlainText
                        wrapMode: Text.WordWrap
                        font.bold: true
                        color: store.theme.text
                    }
                    Label {
                        Layout.fillWidth: true
                        text: store.opensAbout(opensRow.modelData.kind)
                        textFormat: Text.PlainText
                        wrapMode: Text.WordWrap
                        color: store.theme.muted
                    }
                }
                Button {
                    objectName: "storeOpensDetails"
                    text: store.sioul.text("store-details")
                    onClicked: opensCard.show(opensRow.modelData.kind)
                }
            }
        }
    }

    // The ways back: each kind, what it is, its acts.
    Section {
        objectName: "storeWays"
        visible: store.page.sealed === true
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-ways-title")
        sioul: store.sioul
        notes: [
            { text: store.sioul.text("store-ways-help") },
            { title: store.sioul.text("store-way-passphrase"), text: store.sioul.text("store-way-passphrase-help") },
            { title: store.sioul.text("store-way-code"), text: store.sioul.text("store-way-code-help") }
        ]
        body.spacing: 10


        // The passphrase.
        Label {
            Layout.fillWidth: true
            Layout.topMargin: 6
            text: store.sioul.text("store-way-passphrase")
            font.bold: true
            color: store.theme.text
        }
        Label {
            objectName: "storePassphraseState"
            Layout.fillWidth: true
            text: {
                const way = store.ways.find(w => w.kind === "passphrase")
                if (!way)
                    return store.sioul.text("store-way-none-yet")
                return store.sioul.textWith(way.sharing ? "store-way-passphrase-sharing-since" : "store-way-passphrase-since", "date", way.made || "")
            }
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.muted
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            WrapButton {
                objectName: "storePassphraseChange"
                // Never wider than the column: in a wider font (OpenDyslexic), its words take another line.
                width: Math.min(implicitWidth, parent.width)
                enabled: !store.busy
                text: store.sioul.text(store.hasPassphrase ? "store-passphrase-change" : "store-passphrase-add")
                onClicked: passphraseCard.begin()
            }
            WrapButton {
                objectName: "storePassphraseRemove"
                width: Math.min(implicitWidth, parent.width)
                visible: store.hasPassphrase
                enabled: !store.busy
                text: store.sioul.text("store-way-take-out")
                onClicked: removeCard.begin("passphrase", "")
            }
        }

        // The recovery code.
        Label {
            Layout.fillWidth: true
            Layout.topMargin: 6
            text: store.sioul.text("store-way-code")
            font.bold: true
            color: store.theme.text
        }
        Label {
            objectName: "storeCodeState"
            Layout.fillWidth: true
            text: {
                const way = store.ways.find(w => w.kind === "code")
                return way ? store.sioul.textWith("store-way-code-since", "date", way.made || "") : store.sioul.text("store-way-none-yet")
            }
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.muted
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            WrapButton {
                objectName: "storeCodeNew"
                width: Math.min(implicitWidth, parent.width)
                enabled: !store.busy
                text: store.sioul.text(store.hasCode ? "store-code-new" : "store-code-make")
                onClicked: codeCard.begin()
            }
            WrapButton {
                objectName: "storeCodeRemove"
                width: Math.min(implicitWidth, parent.width)
                visible: store.hasCode
                enabled: !store.busy
                text: store.sioul.text("store-way-take-out")
                onClicked: removeCard.begin("code", "")
            }
        }

        // Security keys: each kept, said stale once reset or renewed; the ones known here added.
        Label {
            Layout.fillWidth: true
            Layout.topMargin: 6
            text: store.sioul.text("store-way-card")
            font.bold: true
            color: store.theme.text
        }
        Label {
            visible: store.cards.length === 0
            Layout.fillWidth: true
            text: store.sioul.text("store-way-none-yet")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.muted
        }
        Repeater {
            model: store.cards

            RowLayout {
                id: cardRow

                required property var modelData

                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: store.sioul.textWith("store-way-card-one", "serial", cardRow.modelData.card || "") + (cardRow.modelData.stale ? " · " + store.sioul.text("store-way-card-stale-short") : "")
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    color: cardRow.modelData.stale ? store.theme.warm : store.theme.muted
                }
                Button {
                    objectName: "storeCardRemove"
                    enabled: !store.busy
                    text: store.sioul.text("store-way-take-out")
                    onClicked: removeCard.begin("card", cardRow.modelData.card || "")
                }
            }
        }
        Label {
            Layout.fillWidth: true
            text: store.sioul.text(store.page.cards_known > 0 ? "store-way-card-help" : "store-way-card-none-known")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.muted
        }
        WrapButton {
            objectName: "storeCardAdd"
            // Its words' width, never more than the column's: a wider font (OpenDyslexic) never
            // widens the page (15cc; SharePanel's link to Sealing does the same).
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: store.page.cards_known > 0
            enabled: !store.busy
            text: store.sioul.text(store.cards.length > 0 ? "store-way-card-again" : "store-way-card-add")
            onClicked: {
                store.sioul.addCardWays()
                store.look()
            }
        }
        // What the last change of a way said, here where it was asked.
        Label {
            objectName: "storeWaysSaid"
            visible: store.result !== null && !store.busy && !passphraseCard.opened && !removeCard.opened && !exportCard.opened
            Layout.fillWidth: true
            text: store.result ? store.result.said : ""
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.result && !store.result.ok ? store.theme.warm : store.theme.text
        }
    }

    // How many earlier versions of each file it keeps.
    Section {
        visible: store.page.sealed === true
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-versions-title")
        sioul: store.sioul
        notes: [{ text: store.sioul.text("store-versions-help") }]
        body.spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: store.sioul.text("store-versions")
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            SpinBox {
                objectName: "storeVersions"
                from: 0
                to: 20
                value: store.page.versions === undefined ? 2 : store.page.versions
                onValueModified: store.sioul.setVersionsKept(value)
            }
        }
        Button {
            objectName: "storeVersionsShow"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            text: store.sioul.text("store-versions-show")
            onClicked: versionsCard.begin()
        }
    }

    // A copy in clear, in a folder you choose.
    Section {
        objectName: "storeCopy"
        visible: store.page.sealed === true
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-copy-title")
        sioul: store.sioul
        notes: [{ text: store.sioul.text("store-copy-help") }]
        body.spacing: 8

        Button {
            objectName: "storeCopyOpen"
            enabled: !store.busy
            text: store.sioul.text("store-copy-open")
            onClicked: exportCard.begin()
        }
    }

    // The check: every piece of every file opened; mended behind a confirmation. In clear, only
    // while the rules' record lost lines (`mend`): the mending alone, there being no store to check.
    Section {
        objectName: "storeCheck"
        visible: store.page.sealed === true || store.page.mend === true
        Layout.fillWidth: true
        theme: store.theme
        title: store.sioul.text("store-check-title")
        sioul: store.sioul
        notes: (store.page.behind ? [{ text: store.page.behind }] : []).concat([{ text: store.sioul.text(store.page.sealed === true ? "store-check-help" : "store-mend-help") }])
        body.spacing: 8

        Flow {
            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "storeCheckNow"
                visible: store.page.sealed === true
                enabled: !store.busy
                text: store.sioul.text("store-check-now")
                onClicked: {
                    store.sioul.checkStore(false)
                    store.look()
                }
            }
            Button {
                objectName: "storeCheckRepair"
                enabled: !store.busy
                text: store.sioul.text("store-check-repair")
                onClicked: repairAsk.ask(store.sioul.text("store-check-repair-title"), store.sioul.text(store.page.sealed === true ? "store-check-repair-sentence" : "store-mend-sentence"), store.sioul.text("store-check-repair-go"))
            }
        }
    }

    ConfirmDialog {
        id: repairAsk

        sioul: store.sioul
        theme: store.theme
        onConfirmed: {
            store.sioul.checkStore(true)
            store.look()
        }
    }

    // Starting again on a phone: nothing there opens what was set aside.
    ConfirmDialog {
        id: againAsk

        objectName: "storeStartAgainAsk"
        sioul: store.sioul
        theme: store.theme
        onConfirmed: {
            store.sioul.startAgainHere()
            store.look()
        }
    }

    // A card's frame: headed, over the window, its sections one under the other, scrolled when long.
    component StoreCardFrame: SafeDialog {
        id: frame

        required property var sioul
        required property var theme
        default property alias sections: frameColumn.data

        parent: Overlay.overlay
        // A pop-up is no item of the layout it is written in.
        anchors.centerIn: parent // qmllint disable Quick.layout-positioning
        modal: true
        width: Math.min(560, frame.roomWidth - 2 * frame.theme.gap) // qmllint disable Quick.layout-positioning
        height: Math.min(frameColumn.implicitHeight + 140, frame.roomHeight - 2 * frame.theme.gap) // qmllint disable Quick.layout-positioning

        // Each card's title in the one head; each card sets its own foot (DialogFoot).
        header: DialogHead {
            sioul: frame.sioul
            theme: frame.theme
            title: frame.title
            closes: false
        }

        contentItem: ScrollView {
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                id: frameColumn

                width: parent ? parent.width : 0
                spacing: 14
            }
        }
    }

    // Seal it: what is sealed and what stays in clear, a recovery code made and said kept, a
    // passphrase if you like; nothing sealed, nothing written, before "Seal now".
    StoreCardFrame {
        id: sealCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeSealCard"
        property string code: ""
        property bool kept: false
        property string said: ""

        function begin() {
            sealCard.code = ""
            sealCard.kept = false
            sealCard.said = ""
            sealPassphrase.text = ""
            sealAgain.text = ""
            if (store.sioul.sealPrepare())
                sealCard.open()
        }

        title: store.sioul.text("store-seal-title")
        onRejected: store.sioul.sealDrop()
        // Nothing of a code or a passphrase stays in a closed card.
        onClosed: {
            sealCard.code = ""
            sealPassphrase.text = ""
            sealAgain.text = ""
        }

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-seal-step-what")
            sioul: store.sioul
            notes: [
                store.page.phone ? { text: store.sioul.text("store-phone-offer") } : null,
                store.page.phone ? null : { text: store.sioul.text("store-first-what") },
                store.page.phone ? null : { text: store.sioul.text("store-first-plain") }
            ]

            Label {
                Layout.fillWidth: true
                // A phone's own paragraph: Android's keystore, and what stays under Android's encryption alone.
                text: store.sioul.text(store.page.phone ? "store-phone-offer-short" : "store-first-short")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
        }
        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-seal-step-code")
            sioul: store.sioul
            notes: [{ text: store.sioul.text("store-way-code-help") }]

            Label {
                Layout.fillWidth: true
                text: store.sioul.text("store-way-code-help-short")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            // A phone: where the code is typed the day Android loses the key.
            Label {
                objectName: "storeSealPhoneCode"
                visible: store.page.phone === true
                Layout.fillWidth: true
                text: store.sioul.text("store-phone-code-note")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            Button {
                objectName: "storeSealCodeMake"
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                text: store.sioul.text(sealCard.code === "" ? "store-code-make" : "store-code-again")
                onClicked: {
                    sealCard.code = store.sioul.sealCode()
                    sealCard.kept = false
                }
            }
            RecoveryCode {
                id: sealShown

                Layout.fillWidth: true
                sioul: store.sioul
                theme: store.theme
                code: sealCard.code
            }
            WrapCheckBox {
                objectName: "storeSealCodeKept"
                visible: sealCard.code !== ""
                enabled: sealShown.proven
                checked: sealCard.kept
                Layout.fillWidth: true
                text: store.sioul.text("store-first-code-kept")
                onToggled: sealCard.kept = checked && sealShown.proven && store.sioul.sealConfirmCode()
            }
        }
        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-seal-step-passphrase")
            sioul: store.sioul
            notes: [{ text: store.sioul.text("store-way-passphrase-help") }]

            Label {
                Layout.fillWidth: true
                text: store.sioul.text("store-way-passphrase-help-short")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            PasswordField {
                id: sealPassphrase

                objectName: "storeSealPassphrase"
                sioul: store.sioul
                Layout.fillWidth: true
                placeholderText: store.sioul.text("store-way-passphrase-optional")
            }
            // Twice: a slip in one typed once would be found out only the day it is needed.
            PasswordField {
                id: sealAgain

                objectName: "storeSealPassphraseAgain"
                visible: sealPassphrase.text !== "" || sealAgain.text !== ""
                sioul: store.sioul
                Layout.fillWidth: true
                placeholderText: store.sioul.text("store-way-passphrase-again")
            }
            Label {
                objectName: "storeSealPassphraseMismatch"
                visible: sealAgain.text !== "" && sealAgain.text !== sealPassphrase.text
                Layout.fillWidth: true
                text: store.sioul.text("store-passphrase-mismatch")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.warm
            }
        }
        Label {
            visible: sealCard.said !== ""
            Layout.fillWidth: true
            text: sealCard.said
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.theme.warm
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            // What it does cannot be undone: pressed, never by Ctrl+Enter.
            finishes: false
            mainText: store.sioul.text("store-seal-now")
            mainEnabled: sealCard.kept && sealShown.proven && sealPassphrase.text === sealAgain.text
            onRejected: sealCard.reject()
            onAccepted: {
                sealCard.said = store.sioul.sealPassphrase(sealPassphrase.text, false)
                if (sealCard.said !== "")
                    return
                sealPassphrase.text = ""
                sealAgain.text = ""
                if (store.sioul.sealNow()) {
                    sealCard.code = ""
                    sealCard.close()
                    store.look()
                }
            }
        }
    }

    // Back in clear: what happens, then it runs on its own, its progress on the page.
    StoreCardFrame {
        id: unsealCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeUnsealCard"
        title: store.sioul.text("store-unseal-title")

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-unseal-what-title")

            Label {
                Layout.fillWidth: true
                text: store.sioul.text(store.page.phone ? "store-phone-unseal-help" : "store-unseal-what")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            // What it does cannot be undone: pressed, never by Ctrl+Enter.
            finishes: false
            mainText: store.sioul.text("store-unseal-go")
            onRejected: unsealCard.reject()
            onAccepted: {
                store.sioul.unsealStoreHere()
                unsealCard.close()
                store.look()
            }
        }
    }

    // The passphrase changed or added: the current one first, or your keyring's answer.
    StoreCardFrame {
        id: passphraseCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storePassphraseCard"
        // Waiting for what the change said.
        property bool asked: false

        function begin() {
            passphraseCurrent.text = ""
            passphraseNew.text = ""
            passphraseAgain.text = ""
            passphraseKeyring.checked = !store.hasPassphrase
            passphraseCard.asked = false
            passphraseCard.open()
        }
        onClosed: {
            passphraseCurrent.text = ""
            passphraseNew.text = ""
            passphraseAgain.text = ""
        }

        title: store.sioul.text(store.hasPassphrase ? "store-passphrase-change-title" : "store-passphrase-add-title")

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-proof-title")

            Label {
                Layout.fillWidth: true
                text: store.sioul.text(store.hasPassphrase ? "store-proof-help" : "store-proof-keyring-only")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            PasswordField {
                id: passphraseCurrent

                objectName: "storePassphraseCurrent"
                visible: store.hasPassphrase && !passphraseKeyring.checked
                sioul: store.sioul
                Layout.fillWidth: true
                placeholderText: store.sioul.text("store-passphrase-current")
            }
            WrapCheckBox {
                id: passphraseKeyring

                objectName: "storePassphraseKeyring"
                visible: store.hasPassphrase
                Layout.fillWidth: true
                text: store.sioul.text("store-proof-use-keyring")
            }
        }
        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-passphrase-new-title")
            sioul: store.sioul
            notes: [{ text: store.sioul.text("store-way-passphrase-help") }]

            Label {
                Layout.fillWidth: true
                text: store.sioul.text("store-way-passphrase-help-short")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            PasswordField {
                id: passphraseNew

                objectName: "storePassphraseNew"
                sioul: store.sioul
                Layout.fillWidth: true
                placeholderText: store.sioul.text("store-passphrase-new")
            }
            PasswordField {
                id: passphraseAgain

                objectName: "storePassphraseAgain"
                sioul: store.sioul
                Layout.fillWidth: true
                placeholderText: store.sioul.text("store-passphrase-again")
            }
            Label {
                objectName: "storePassphraseMismatch"
                visible: passphraseAgain.text !== "" && passphraseAgain.text !== passphraseNew.text
                Layout.fillWidth: true
                text: store.sioul.text("store-passphrase-mismatch")
                wrapMode: Text.WordWrap
                color: store.theme.warm
            }
            WrapCheckBox {
                id: passphraseSharing

                visible: store.page.sharing === true
                Layout.fillWidth: true
                text: store.sioul.text("store-way-passphrase-sharing")
            }
        }
        Label {
            objectName: "storePassphraseSaid"
            visible: passphraseCard.asked && (store.busy || store.result !== null)
            Layout.fillWidth: true
            text: store.busy ? (store.page.line || "") : (store.result ? store.result.said : "")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.result && !store.result.ok && !store.busy ? store.theme.warm : store.theme.text
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            mainText: store.sioul.text(passphraseCard.asked && store.result && store.result.ok && !store.busy ? "ui-close" : "ui-save")
            mainEnabled: !store.busy && (passphraseCard.asked && store.result && store.result.ok || passphraseNew.text !== "" && passphraseNew.text === passphraseAgain.text && (!store.hasPassphrase || passphraseKeyring.checked || passphraseCurrent.text !== ""))
            cancels: !(passphraseCard.asked && store.result && store.result.ok)
            onRejected: passphraseCard.reject()
            onAccepted: {
                if (passphraseCard.asked && store.result && store.result.ok && !store.busy) {
                    passphraseCard.close()
                    return
                }
                passphraseCard.asked = true
                store.sioul.changeStorePassphrase(passphraseKeyring.checked ? "" : passphraseCurrent.text, passphraseNew.text, passphraseSharing.checked)
                passphraseCurrent.text = ""
                passphraseNew.text = ""
                passphraseAgain.text = ""
                store.look()
            }
        }
    }

    // A way back taken out: the proof first; the last one only on your plain word.
    StoreCardFrame {
        id: removeCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeRemoveCard"
        property string kind: ""
        property string card: ""
        property bool asked: false
        // Taking this one out leaves none that opens (a stale security key opens nothing).
        readonly property bool last: store.ways.filter(w => !w.stale && !(w.kind === removeCard.kind && (removeCard.card === "" || w.card === removeCard.card))).length === 0

        function begin(kind, card) {
            removeCard.kind = kind
            removeCard.card = card
            removeCard.asked = false
            removeCurrent.text = ""
            removeKeyring.checked = !store.hasPassphrase
            removeAccept.checked = false
            removeCard.open()
        }
        onClosed: removeCurrent.text = ""

        title: store.sioul.text("store-remove-title") + " · " + store.wayName(removeCard.kind)

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-remove-what-title")

            Label {
                Layout.fillWidth: true
                text: store.sioul.text(removeCard.kind === "passphrase" ? "store-remove-passphrase" : removeCard.kind === "code" ? "store-remove-code" : "store-remove-card")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            // The last way back: what it costs, plainly, and your word that you accept it.
            Label {
                objectName: "storeRemoveLast"
                visible: removeCard.last
                Layout.fillWidth: true
                text: store.sioul.text(store.page.sharing ? "store-remove-last" : "store-remove-last-alone")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.warm
            }
            WrapCheckBox {
                id: removeAccept

                objectName: "storeRemoveAccept"
                visible: removeCard.last
                Layout.fillWidth: true
                text: store.sioul.text("store-remove-last-accept")
            }
        }
        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-proof-title")

            Label {
                Layout.fillWidth: true
                text: store.sioul.text(store.hasPassphrase ? "store-proof-help" : "store-proof-keyring-only")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            PasswordField {
                id: removeCurrent

                objectName: "storeRemoveCurrent"
                visible: store.hasPassphrase && !removeKeyring.checked
                sioul: store.sioul
                Layout.fillWidth: true
                placeholderText: store.sioul.text("store-passphrase-current")
            }
            WrapCheckBox {
                id: removeKeyring

                visible: store.hasPassphrase
                Layout.fillWidth: true
                text: store.sioul.text("store-proof-use-keyring")
            }
        }
        Label {
            objectName: "storeRemoveSaid"
            visible: removeCard.asked && (store.busy || store.result !== null)
            Layout.fillWidth: true
            text: store.busy ? (store.page.line || "") : (store.result ? store.result.said : "")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.result && !store.result.ok && !store.busy ? store.theme.warm : store.theme.text
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            // What it does cannot be undone: pressed, never by Ctrl+Enter.
            finishes: false
            mainText: store.sioul.text(removeCard.asked && store.result && store.result.ok && !store.busy ? "ui-close" : "store-way-take-out")
            mainEnabled: !store.busy && (removeCard.asked && store.result && store.result.ok || (!removeCard.last || removeAccept.checked) && (!store.hasPassphrase || removeKeyring.checked || removeCurrent.text !== ""))
            cancels: !(removeCard.asked && store.result && store.result.ok)
            onRejected: removeCard.reject()
            onAccepted: {
                if (removeCard.asked && store.result && store.result.ok && !store.busy) {
                    removeCard.close()
                    return
                }
                removeCard.asked = true
                store.sioul.removeStoreWay(removeCard.kind, removeCard.card, removeKeyring.checked ? "" : removeCurrent.text, removeCard.last && removeAccept.checked)
                removeCurrent.text = ""
                store.look()
            }
        }
    }

    // A new recovery code: shown once, kept nowhere until you tick that you kept it; only then
    // does the one before stop. Closed any other way (Cancel, Escape, Back), the new one is let go
    // and the one before still opens: never a moment where the only working code is one nobody saw.
    StoreCardFrame {
        id: codeCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeCodeCard"
        property string code: ""
        property bool kept: false

        function begin() {
            codeCard.code = ""
            codeCard.kept = false
            codeKept.checked = false
            codeCard.open()
        }

        title: store.sioul.text(store.hasCode ? "store-code-new-title" : "store-code-make-title")
        onClosed: {
            if (!codeCard.kept)
                store.sioul.dropNewRecoveryCode()
            codeCard.code = ""
            codeKept.checked = false
            store.look()
        }

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-way-code")
            sioul: store.sioul
            notes: [{ text: store.sioul.text("store-way-code-help") }]

            Label {
                objectName: "storeCodeOldStops"
                Layout.fillWidth: true
                text: store.sioul.text("store-way-code-help-short") + (store.hasCode ? "\n\n" + store.sioul.text("store-code-old-stops") : "")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
            RecoveryCode {
                id: newShown

                Layout.fillWidth: true
                sioul: store.sioul
                theme: store.theme
                code: codeCard.code
            }
            WrapCheckBox {
                id: codeKept

                objectName: "storeCodeKept"
                visible: codeCard.code !== ""
                enabled: newShown.proven
                Layout.fillWidth: true
                text: store.sioul.text("store-code-new-kept")
            }
            Label {
                visible: store.result !== null && store.result.ok === false
                Layout.fillWidth: true
                text: store.result ? store.result.said : ""
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.warm
            }
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            mainText: store.sioul.text(codeCard.code === "" ? "store-code-make" : "store-code-keep")
            mainEnabled: codeCard.code === "" || codeKept.checked && newShown.proven
            onRejected: codeCard.reject()
            onAccepted: {
                if (codeCard.code === "") {
                    codeCard.code = store.sioul.newRecoveryCode()
                    store.look()
                    return
                }
                if (store.sioul.keepNewRecoveryCode()) {
                    codeCard.kept = true
                    codeCard.close()
                }
                store.look()
            }
        }
    }

    // A copy in clear: a folder you choose (empty, outside Sioul's own), clients' files if you
    // tick them; a plain warning that the copy is not sealed; its progress, then its counts.
    StoreCardFrame {
        id: exportCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeCopyCard"
        property string folder: ""
        property bool asked: false

        function begin() {
            exportCard.folder = ""
            exportCard.asked = false
            exportClients.checked = false
            exportCard.open()
        }

        title: store.sioul.text("store-copy-title")

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-copy-where")
            sioul: store.sioul
            notes: [
                { text: store.sioul.text("store-copy-warning") },
                { text: store.sioul.text("store-copy-left-out") }
            ]

            Label {
                objectName: "storeCopyWarning"
                Layout.fillWidth: true
                text: store.sioul.text("store-copy-warning-short")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.warm
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    objectName: "storeCopyFolder"
                    Layout.fillWidth: true
                    text: exportCard.folder === "" ? store.sioul.text("store-copy-no-folder") : store.theme.localPath(exportCard.folder)
                    textFormat: Text.PlainText
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    color: exportCard.folder === "" ? store.theme.muted : store.theme.text
                }
                Button {
                    objectName: "storeCopyChoose"
                    text: store.sioul.text("store-copy-choose")
                    onClicked: folderDialog.open()
                }
            }
            WrapCheckBox {
                id: exportClients

                objectName: "storeCopyClients"
                Layout.fillWidth: true
                text: store.sioul.text("store-copy-clients")
            }
        }
        Label {
            objectName: "storeCopySaid"
            visible: exportCard.asked && (store.busy || store.result !== null)
            Layout.fillWidth: true
            text: store.busy ? (store.page.line || "") : (store.result ? store.result.said : "")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: store.result && !store.result.ok && !store.busy ? store.theme.warm : store.theme.text
        }
        ProgressBar {
            visible: exportCard.asked && store.busy && store.page.busy === "exporting"
            Layout.fillWidth: true
            indeterminate: true
        }

        FolderDialog {
            id: folderDialog

            onAccepted: exportCard.folder = folderDialog.selectedFolder.toString()
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            mainText: store.sioul.text(exportCard.asked && !store.busy && store.result && store.result.ok ? "ui-close" : "store-copy-go")
            mainEnabled: !store.busy && (exportCard.asked && store.result && store.result.ok || exportCard.folder !== "")
            cancels: !(exportCard.asked && store.result && store.result.ok)
            onRejected: exportCard.reject()
            onAccepted: {
                if (exportCard.asked && store.result && store.result.ok && !store.busy) {
                    exportCard.close()
                    return
                }
                exportCard.asked = true
                store.sioul.exportStoreCopy(exportCard.folder, exportClients.checked)
                store.look()
            }
        }
    }

    // The files with an earlier version, the last written first, found by a part of their name; under
    // one, its versions: read before one is put back. Read off the window's thread
    // (`actOff` "store-versions", `storesettings::versions`).
    StoreCardFrame {
        id: versionsCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeVersionsCard"
        property var files: []
        property string more: ""
        property bool read: false
        property string openPath: ""
        property var versions: []
        // The version read, and its words.
        property string openVersion: ""
        property string words: ""
        property string said: ""
        property bool failed: false

        readonly property ActsOff acts: ActsOff {
            sioul: store.sioul
        }

        function ask(args, then) {
            versionsCard.acts.act("store-versions", args, () => store.sioul.storeVersions(JSON.stringify(args)), answer => {
                if ((answer.problem || "") !== "") {
                    versionsCard.said = answer.problem
                    versionsCard.failed = true
                    return
                }
                then(answer)
            })
        }
        function list() {
            versionsCard.ask({ verb: "list", filter: versionsFilter.text }, answer => {
                versionsCard.files = answer.files || []
                versionsCard.more = answer.more || ""
                versionsCard.read = true
            })
        }
        function begin() {
            versionsFilter.text = ""
            versionsCard.files = []
            versionsCard.more = ""
            versionsCard.read = false
            versionsCard.said = ""
            versionsCard.failed = false
            versionsCard.show("")
            versionsCard.list()
            versionsCard.open()
        }
        // One file's versions; pressed again, folded.
        function show(path) {
            versionsCard.openPath = path === versionsCard.openPath ? "" : path
            versionsCard.versions = []
            versionsCard.openVersion = ""
            versionsCard.words = ""
            if (versionsCard.openPath === "")
                return
            const wanted = versionsCard.openPath
            versionsCard.ask({ verb: "versions", path: wanted }, answer => {
                if (versionsCard.openPath === wanted)
                    versionsCard.versions = answer.versions || []
            })
        }
        function see(id) {
            versionsCard.words = ""
            versionsCard.openVersion = id === versionsCard.openVersion ? "" : id
            if (versionsCard.openVersion === "")
                return
            versionsCard.ask({ verb: "read", path: versionsCard.openPath, id: id }, answer => {
                if (versionsCard.openVersion === id)
                    versionsCard.words = answer.text || store.sioul.text("store-versions-no-words")
            })
        }
        function putBack(id) {
            const path = versionsCard.openPath
            versionsCard.ask({ verb: "restore", path: path, id: id }, answer => {
                versionsCard.said = answer.said || ""
                versionsCard.failed = false
                versionsCard.openPath = ""
                versionsCard.show(path)
                versionsCard.list()
            })
        }

        title: store.sioul.text("store-versions-title")

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-versions-files")
            sioul: store.sioul
            notes: [{ text: store.sioul.text("store-versions-card-help") }]
            body.spacing: 6

            // A part of a file's name or folder: those that hold it.
            TextField {
                id: versionsFilter

                objectName: "storeVersionsFilter"
                Layout.fillWidth: true
                placeholderText: store.sioul.text("share-history-filter")
                Accessible.name: placeholderText
                onTextEdited: versionsTimer.restart()
            }
            Timer {
                id: versionsTimer

                interval: 300
                onTriggered: versionsCard.list()
            }
            Label {
                objectName: "storeVersionsSaid"
                visible: versionsCard.said !== ""
                Layout.fillWidth: true
                text: versionsCard.said
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: versionsCard.failed ? store.theme.warm : store.theme.text
            }
            Label {
                visible: versionsCard.read && versionsCard.files.length === 0
                Layout.fillWidth: true
                text: store.sioul.text("share-history-empty")
                wrapMode: Text.Wrap
                color: store.theme.muted
            }
            Repeater {
                model: versionsCard.files

                delegate: ColumnLayout {
                    id: keptFile

                    required property var modelData
                    readonly property bool opened: versionsCard.openPath === keptFile.modelData.path

                    Layout.fillWidth: true
                    spacing: 2

                    ItemDelegate {
                        id: fileRow

                        objectName: "storeVersionsFile"
                        Layout.fillWidth: true
                        text: keptFile.modelData.name
                        Accessible.name: text + ", " + where.text
                        onClicked: versionsCard.show(keptFile.modelData.path)

                        contentItem: ColumnLayout {
                            spacing: 0

                            Label {
                                Layout.fillWidth: true
                                text: fileRow.text
                                textFormat: Text.PlainText
                                wrapMode: Text.WrapAnywhere
                                color: store.theme.text
                            }
                            Label {
                                id: where

                                Layout.fillWidth: true
                                text: [keptFile.modelData.folder, keptFile.modelData.when, keptFile.modelData.count].concat(keptFile.modelData.there ? [] : [store.sioul.text("store-versions-gone")]).join(" · ")
                                textFormat: Text.PlainText
                                wrapMode: Text.WrapAnywhere
                                font.pixelSize: 13
                                color: store.theme.muted
                            }
                        }
                    }
                    Repeater {
                        model: keptFile.opened ? versionsCard.versions : []

                        delegate: ColumnLayout {
                            id: keptVersion

                            required property var modelData

                            Layout.fillWidth: true
                            Layout.leftMargin: 16
                            spacing: 4

                            Flow {
                                Layout.fillWidth: true
                                spacing: 8

                                Label {
                                    height: seeIt.height
                                    verticalAlignment: Text.AlignVCenter
                                    text: keptVersion.modelData.when + " · " + keptVersion.modelData.size
                                    textFormat: Text.PlainText
                                    color: store.theme.text
                                }
                                Button {
                                    id: seeIt

                                    objectName: "storeVersionsSee"
                                    text: store.sioul.text(versionsCard.openVersion === keptVersion.modelData.id ? "store-versions-hide" : "store-versions-see")
                                    onClicked: versionsCard.see(keptVersion.modelData.id)
                                }
                                Button {
                                    objectName: "storeVersionsBack"
                                    text: store.sioul.text("share-put-back")
                                    onClicked: versionsCard.putBack(keptVersion.modelData.id)
                                }
                            }
                            // Its words, to know it by before it is put back: selected and copied.
                            CopyText {
                                objectName: "storeVersionsWords"
                                visible: versionsCard.openVersion === keptVersion.modelData.id && versionsCard.words !== ""
                                sioul: store.sioul
                                theme: store.theme
                                copyButton: false
                                Layout.fillWidth: true
                                text: visible ? versionsCard.words : ""
                                wrapMode: TextEdit.WrapAnywhere
                                font.pixelSize: 13
                                color: store.theme.text
                            }
                        }
                    }
                }
            }
            Label {
                visible: versionsCard.more !== ""
                Layout.fillWidth: true
                text: versionsCard.more
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: store.theme.muted
            }
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            mainText: store.sioul.text("ui-close")
            cancels: false
            onAccepted: versionsCard.close()
        }
    }

    // A way it opens, in its card: what it is, what it protects against, what it cannot.
    StoreCardFrame {
        id: opensCard

        sioul: store.sioul
        theme: store.theme

        objectName: "storeOpensCard"
        property string kind: ""

        function show(kind) {
            opensCard.kind = kind
            opensCard.open()
        }

        title: store.opensName(opensCard.kind)

        Section {
            Layout.fillWidth: true
            theme: store.theme
            title: store.sioul.text("store-opens-how")

            Label {
                Layout.fillWidth: true
                text: store.opensDetails(opensCard.kind)
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: store.theme.text
            }
        }

        footer: DialogFoot {
            sioul: store.sioul
            theme: store.theme
            mainText: store.sioul.text("ui-close")
            cancels: false
            onAccepted: opensCard.close()
        }
    }
}
