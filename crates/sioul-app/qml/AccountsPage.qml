// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Accounts, in three tabs. Yours: one card per address, each of its services
// (mail, calendars and contacts, Google) with its server, what its watcher
// last said, a switch to turn it off (kept, neither synced nor shown), and,
// for mail, what it is for, its shield, its rank, how far back and how often,
// your name and signature; "What this server offers" asks the server what
// else it has (mail beside calendars, a Nextcloud's apps). Adding one: mail
// (address, then the server found, then the password, tested before
// anything is kept), contacts and calendars on a CalDAV/CardDAV server, or
// Google (signed in on Google's page); Microsoft's mail signs in on
// Microsoft's page (MicrosoftMail.qml). Encryption: your keys. At the top of
// Yours, the password manager's card (VaultCard.qml), Bitwarden's one place:
// its account added and changed there, open or locked, the lock after a
// time; every password field of the forms takes a password from it
// (VaultFill.qml). Who may reach you, and when, is Settings ▸ What
// reaches you's (ReachesTab.qml). Sites are not accounts: they are on the
// Sites page.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    // The window (main.qml), for what it holds for every page: Bitwarden's page that asks a security key.
    property var window: null
    // What asks a security key for the vault's dialogs (VaultUnlock.qml's `keys`): the window's, none on a phone.
    readonly property var vaultKeys: page.window ? page.window.vaultKeys : null
    // Bitwarden on this device, "missing", "locked" or "unlocked": read again as the page
    // shows and when the card changes it, for the forms' "From Bitwarden…".
    property string vault: "missing"

    function readVault() {
        page.vault = page.sioul.bitwardenState()
        vaultHeld.follow(page.vault)
    }

    // The forms' fields holding a password taken from the vault (VaultHeld.qml):
    // emptied as the vault locks, as the page or Add an account is left, and once
    // the account is added.
    VaultHeld {
        id: vaultHeld

        sioul: page.sioul
    }
    Connections {
        target: tabs

        function onCurrentIndexChanged() {
            if (tabs.currentIndex !== 1)
                vaultHeld.release()
        }
    }
    // The password manager's card, once Your accounts made it.
    property VaultCard vaultCard: null

    onVisibleChanged: {
        if (page.visible) {
            page.readVault()
            page.readShared()
            page.readAccounts()
        } else {
            vaultHeld.release()
        }
    }
    Component.onCompleted: {
        page.readVault()
        page.readShared()
        page.readAccounts()
    }

    // The password manager's card in view, at the top of Your accounts (a link by key:
    // SettingDoor.qml); with the vault's own key, its vault opened when it is locked.
    function openSettings(open, key) {
        tabs.currentIndex = 0
        yoursScroll.positionViewAtBeginning()
        if (open && key === "bitwarden_vault" && page.vaultCard !== null)
            page.vaultCard.unlock()
    }

    // What every address shares (`settings::for_view("accounts")`): how often mail is
    // fetched, at the top of Your accounts; the AI's key, under the cards. Read again as
    // the page shows and as the accounts change, so that a change made on another device
    // (`fetch_minutes` travels with the settings) shows here.
    // Made off the window's thread (Asked.qml): it reads the keyring for the AI's key,
    // and every task list; on Windows such reads held the window grey (issue #4).
    property var sharedRows: []

    // `said`: asked after a write this page waits on: the reading comes even unchanged.
    function readShared(said) {
        sharedAsked.again(said === true)
    }
    readonly property Asked sharedAsked: Asked {
        sioul: page.sioul
        kind: "settings-accounts"
        direct: () => page.sioul.settings("accounts") || "[]"
        onArrived: text => {
            page.sharedRows = JSON.parse(text)
            // A value written that this reading does not hold: one more reading, at once (R12-5).
            if (page.pendingSettings.arrived(page.sharedRows, true))
                page.readShared(true)
        }
    }

    // What this page asked and has not read back yet, shared rows and each address's alike:
    // they show it meanwhile, never the old value (PendingSettings.qml).
    readonly property PendingSettings pendingSettings: PendingSettings {}

    // Written by the settings' writer: read again once written (`onSettingWritten`); a
    // problem is said on the status line by the writer.
    // A setting written by the settings' writer: what shows settings here read again.
    signal settingsWritten
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            // One of this page's, another of its changes still on its way or refused: nothing to read yet.
            if (page.pendingSettings.holds(key) && !page.pendingSettings.heard(key, problem))
                return
            if (!page.visible)
                return
            page.readShared(true)
            page.settingsWritten()
        }
    }

    // A setting of the page (shared by every address, or one address's own), shown as asked at once.
    function saveShared(key, value, shown) {
        page.pendingSettings.asked(key, value)
        const problem = page.sioul.changeSetting(key, JSON.stringify(shown), JSON.stringify(value))
        if (problem !== "") {
            page.pendingSettings.forget(key)
            page.sioul.status = problem
        }
    }

    // Your accounts: the window's list once the Porch was made; before it, the page's
    // own, read from the configuration alone (`accounts_view`). Neither yet: "Reading your
    // accounts…", never "No account yet" (issue #6: said while three accounts synced).
    // Asked again each time the page shows: a password refused meanwhile by another
    // process (the command line, a phone's background service) stands out on its card
    // without waiting for the window's next views. The newer of the two answers is shown.
    property string accountsLatest: ""
    readonly property string accountsText: page.accountsLatest !== "" ? page.accountsLatest : (page.sioul.accounts ? page.sioul.accounts : accountsAsked.text)
    readonly property bool accountsKnown: page.accountsText !== ""
    readonly property var accounts: page.accountsKnown ? JSON.parse(page.accountsText) : []
    readonly property Asked accountsAsked: Asked {
        sioul: page.sioul
        kind: "accounts"
        // A stand-in for Sioul without `ask` (the window's tests) gives its own.
        direct: () => typeof page.sioul.accountsNow === "function" ? page.sioul.accountsNow() : ""
        onArrived: text => page.accountsLatest = text
    }
    readonly property Connections accountsHeard: Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onAccountsChanged() {
            if (page.sioul.accounts)
                page.accountsLatest = page.sioul.accounts
        }
    }
    function readAccounts() {
        accountsAsked.again()
        refusedAsked.again()
    }
    // How many lines of "did not reach its server" each account holds, by its id (refused.rs's `counts_json`).
    property var refusedCounts: ({})
    readonly property Asked refusedAsked: Asked {
        sioul: page.sioul
        kind: "refused-counts"
        direct: () => typeof page.sioul.refusedCounts === "function" ? page.sioul.refusedCounts() : ""
        onArrived: text => page.refusedCounts = JSON.parse(text) || ({})
    }
    readonly property var found: page.sioul.found ? JSON.parse(page.sioul.found) : null
    // Google's or Microsoft's mail: never its password, its own sign-in (or Google's app password).
    readonly property bool oauthFound: page.found !== null && (page.found.google === true || page.found.microsoft === true)
    readonly property var scouted: page.sioul.scouted ? JSON.parse(page.sioul.scouted) : null
    property string removing: ""
    // One card per address: its services together.
    readonly property var identities: {
        const out = []
        for (const account of page.accounts) {
            let identity = out.find(i => i.identity === account.identity)
            if (!identity) {
                identity = { identity: account.identity, services: [] }
                out.push(identity)
            }
            identity.services.push(account)
        }
        return out
    }

    // For the window's images: your accounts in view, or another tab.
    function openFirstSettings() {
        tabs.currentIndex = 0
    }

    function showTab(index) {
        tabs.currentIndex = index
    }

    // The Google panel, its steps unfolded (for captures).
    function showGoogle() {
        tabs.currentIndex = 1
        page.googleStepsShown = true
        addTab.made.showGoogle()
    }

    // Android: an account the phone has, chosen in its own list. Its address
    // fills the forms; Google's goes to Google's sign-in.
    Connections {
        target: page.sioul

        function onPhoneAccountChosen(name, kind) {
            if (name.indexOf("@") < 0)
                return
            tabs.currentIndex = 1
            if (kind === "com.google") {
                // Its calendars' form and its mail's, whose server is Google's:
                // an app password or Google's page, never the account's password.
                addTab.made.googleFor(name)
                page.addMailFor(name)
            } else {
                addTab.made.davFor(name, false)
                page.addMailFor(name)
            }
        }

        // An address added, changed or taken out, here or by the sharing: what they share read again.
        function onAccountsChanged() {
            page.readShared()
        }
    }

    // Adding the mail of an address whose calendars are here, with another password: the form, filled.
    function addMailFor(address) {
        tabs.currentIndex = 1
        addTab.made.mailFor(address)
        page.lastForm = "mail"
        page.sioul.discover(address)
    }

    function addDavFor(address) {
        tabs.currentIndex = 1
        addTab.made.davFor(address, true)
    }

    // A mail account signed in with Google or Microsoft, signed in again (or,
    // Google's, given an app password instead; or added with a password at
    // Microsoft's server, switched to Microsoft's sign-in): the mail form, its
    // address, the provider's own form.
    function mailAgain(account) {
        tabs.currentIndex = 1
        addTab.made.mailFor(account.address)
        page.againId = account.id
        page.lastForm = "mail"
        page.sioul.discover(account.address)
    }

    // The account being removed, as its card shows it.
    readonly property var removingAccount: page.accounts.find(a => a.id === page.removing) || null

    // An account's password, given on this device (AccountPassword.qml): made the first time.
    function askPassword(account) {
        if (passwordDialog.item === null)
            passwordDialog.setSource("AccountPassword.qml", { sioul: page.sioul, theme: page.theme, keys: page.vaultKeys, held: vaultHeld })
        passwordDialog.made.ask(account)
    }

    // A mail account's servers corrected (AccountServers.qml): made the first time.
    function askServers(account) {
        if (serversDialog.item === null)
            serversDialog.setSource("AccountServers.qml", { sioul: page.sioul, theme: page.theme, keys: page.vaultKeys, held: vaultHeld })
        serversDialog.made.ask(account)
    }

    Loader {
        id: serversDialog

        // What it holds, once made.
        readonly property AccountServers made: serversDialog.item as AccountServers
    }
    Loader {
        id: passwordDialog

        // What it holds, once made.
        readonly property var made: passwordDialog.item
    }

    // A key's file: imported once its passphrase, if it has one, is typed.
    FileDialog {
        id: keyPicker

        title: page.sioul.text("ui-import-key")
        nameFilters: ["OpenPGP (*.asc *.gpg *.pgp *.key)", page.sioul.text("ui-all-files") + " (*)"]
        onAccepted: {
            page.importing = keyPicker.selectedFile.toString()
            page.passphraseWanted()
        }
    }

    // S/MIME certificates, someone's or an authority's, kept from a file.
    FileDialog {
        id: smimePicker

        title: page.sioul.text("smime-import")
        nameFilters: [page.sioul.text("smime-import-files") + " (*.p12 *.pfx *.crt *.cer *.pem *.der *.p7c *.p7b)", page.sioul.text("ui-all-files") + " (*)"]
        onAccepted: {
            page.smimeProblem = ""
            page.importCertificate(smimePicker.selectedFile.toString(), "")
        }
    }

    // A security key's certificate, from `gpg --export`: imported for the key
    // the setup read ("" ) or for a key Sioul knows (its identifier).
    FileDialog {
        id: certificatePicker

        property string forKey: ""

        title: page.sioul.text("seckey-import-file")
        nameFilters: ["OpenPGP (*.asc *.gpg *.pgp *.key)", page.sioul.text("ui-all-files") + " (*)"]
        onAccepted: page.sioul.importSecurityKeyCertificate(certificatePicker.forKey, certificatePicker.selectedFile.toString())
    }

    // Your security keys, read again when keys change; what the setup says now;
    // the key a lookup is for ("" for the one the setup read).
    property var securityKeys: ({ cards: [] })
    property var keySetup: ({ state: "", line: "", tries: "", warm: false, action: "", fingerprint: "", ident: "", commands: [] })
    property string lookingFor: ""
    // The key "Send it to keys.openpgp.org" is about, once its sentence is shown.
    property string publishing: ""

    function lookFor(ident) {
        page.lookingFor = ident
        page.sioul.findSecurityKeyCertificate(ident)
    }

    // "Send it to keys.openpgp.org": first what goes public, in a sentence; sent on "Send it" only.
    function askToSend(ident) {
        page.publishing = ident
        page.keySetup = { state: "publish", line: page.sioul.text("seckey-send-tells"), tries: "", warm: false, action: "", fingerprint: "", ident: ident, commands: [] }
    }

    // Your OpenPGP keys and others', read again when they change.
    property var keys: ({ keys: [], without_key: [] })
    property bool othersShown: false
    // An S/MIME certificate's file being read, and what went wrong with it.
    property bool smimeReading: false
    // A file whose password is wanted (a .p12, with its key): its address.
    property string smimeAsking: ""
    property string smimeProblem: ""

    // A certificate's file read and kept, off the window's thread; its password asked when it has one.
    function importCertificate(url, password, kept) {
        page.smimeReading = true
        page.smimeAuthorities = ({ url: "", names: "", own: "" })
        page.actsOff.act("smime-import", { url: url, password: password, answer: kept || "" }, () => "{}", answer => {
            page.smimeReading = false
            page.smimeProblem = answer.problem || ""
            page.smimeAsking = answer.ask ? url : ""
            if (answer.authorities)
                page.smimeAuthorities = { url: url, names: answer.authorities, own: answer.own || "" }
        })
    }
    // A file of authorities alone: whoever they vouch for would be believed, so it is asked first.
    // `own`: the question for one that may be someone's own, kept for their address alone instead.
    property var smimeAuthorities: ({ url: "", names: "", own: "" })
    property string importing: ""
    // A key's file being read off the window's thread (`actOff` "pgp-import"): its button waits.
    property bool keyReading: false
    // Acts whose answer the page waits for, made off the window's thread (ActsOff.qml).
    readonly property ActsOff actsOff: ActsOff {
        sioul: page.sioul
    }
    // The key's passphrase field, in its tab, takes the focus.
    signal passphraseWanted

    // Which form a message from the backend is about: "mail", "dav" or "google".
    property string lastForm: "mail"
    // The form an account is being added from ("scout": an address's card, no form).
    property string addingFrom: "mail"
    onLastFormChanged: {
        // Another form begun while one's answer is awaited: that answer empties the form sent.
        if (page.lastForm !== "pgp" && !page.sioul.formBusy)
            page.addingFrom = page.lastForm
    }
    // The mail form signs this account in again (Google's mail), rather than adding one.
    property string againId: ""
    property bool davServerShown: false
    // The mail form's sending server, unfolded: empty, it is found by itself.
    property bool smtpServerShown: false
    property bool googleStepsShown: false
    // Microsoft's form with "What your administrator does" unfolded (for captures).
    property bool microsoftAdminUnfolded: false
    // Microsoft's form asking what its sign-in asks when only another login's mailbox opened (for captures).
    property string microsoftAsked: ""
    // Sioul's own Google key in this build, and whether you would rather use yours.
    readonly property bool googleBuiltIn: page.sioul.googleBuiltIn()
    property bool ownGoogleKey: false

    // Let go after a while unseen (PageKeeper.qml): never while a security key is being set up,
    // a key imported, looked for or sent, or an account removed; made again, at the same tab.
    readonly property bool keepMade: page.keySetup.state !== "" || page.importing !== "" || page.smimeAsking !== "" || page.smimeAuthorities.url !== "" || page.lookingFor !== "" || page.publishing !== "" || page.removing !== ""
    function keptState() {
        return { tab: tabs.currentIndex, others: page.othersShown, list: yoursKept.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        tabs.currentIndex = state.tab || 0
        page.othersShown = state.others === true
        yoursKept.restore(state.list)
    }
    // The place in your accounts' list, given back as above (in memory only).
    KeptScroll {
        id: yoursKept

        sioul: page.sioul
        writes: false
        view: yoursScroll
    }

    // A new discovery fills the fields again, even those edited by hand.
    Connections {
        target: page.sioul

        function onKeysChanged() {
            page.keys = JSON.parse(page.sioul.pgpKeys() || "{\"keys\": [], \"without_key\": []}")
            page.securityKeys = JSON.parse(page.sioul.securityKeys() || "{\"cards\": []}")
        }

        // What the security key's setup says now.
        function onSecurityKeyChanged(context, state) {
            if (context === "setup")
                page.keySetup = JSON.parse(state)
        }

        // A form sent: its answer is this one's.
        function onFormBusyChanged() {
            if (page.sioul.formBusy && page.lastForm !== "pgp")
                page.addingFrom = page.lastForm
        }

        function onFoundChanged() {
            if (page.found && addTab.made)
                addTab.made.fillFound(page.found)
        }

        function onAccountAdded() {
            vaultHeld.release()
            if (addTab.made)
                addTab.made.clear(page.addingFrom)
            tabs.currentIndex = 0
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: page.sioul.text("ui-accounts")
                font.pixelSize: 22
                color: page.theme.text
            }
            ManualButton {
                visible: !page.theme.compact
                sioul: page.sioul
                theme: page.theme
                about: page.sioul.text("ui-accounts")
                place: "accounts#in-short"
            }
        }
        // The tabs, across the page (Tabs.qml).
        Tabs {
            id: tabs

            readonly property var ids: ["yours", "add", "keys"]
            property int currentIndex: 0
            // The tabs made so far: each the first time it is shown.
            property var made: ({ 0: true })

            onCurrentIndexChanged: {
                const made = Object.assign({}, tabs.made)
                made[tabs.currentIndex] = true
                tabs.made = made
            }

            objectName: "accountTabs"
            name: page.sioul.text("ui-accounts")
            Layout.fillWidth: true
            theme: page.theme
            model: [{ id: "yours", text: page.sioul.text("accounts-tab-yours") }, { id: "add", text: page.sioul.text("accounts-tab-add") }, { id: "keys", text: page.sioul.text("accounts-tab-keys") }]
            current: tabs.ids[tabs.currentIndex]
            onChosen: id => tabs.currentIndex = tabs.ids.indexOf(id)
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: tabs.currentIndex

            // Your accounts: one card per address.
            // One card per address, made as it comes into view (a phone builds one at a time).
            // An address added or taken out, a service switched: the cards keep their place
            // (ListPlace.qml); opened, the list is at its top, as before.
            ListPlace {
                id: yoursPlace

                view: yoursScroll
                source: page.identities
                key: "identity"
            }
            // A card stays while the accounts are read again: what is typed in it with it.
            RowKeeper {
                id: cards

                view: yoursScroll
                list: yoursPlace.rows
                keyOf: card => card.identity
            }
            ListView {
                id: yoursScroll

                clip: true
                spacing: page.theme.gap
                model: cards.model
                // No card chosen: the list opens on its top, the header in view.
                currentIndex: -1
                // Cards made once are kept (made again at each pass, they cost a stutter).
                cacheBuffer: 4000
                ScrollBar.vertical: ScrollBar {}
                // Scrolled by hand: the list stays where it was put.
                property bool moved: false
                onMovementStarted: yoursScroll.moved = true

                header: ColumnLayout {
                    width: yoursScroll.width
                    spacing: page.theme.gap
                    // Grown once laid out (the history's line wraps on a phone): a ListView keeps its
                    // first card where it was, which put the header's top above the view; the top again.
                    onHeightChanged: {
                        if (!yoursScroll.moved)
                            Qt.callLater(yoursScroll.positionViewAtBeginning)
                    }

                    // Your password manager first: one vault for the whole app (VaultCard.qml).
                    VaultCard {
                        id: vaultCard

                        Layout.fillWidth: true
                        sioul: page.sioul
                        theme: page.theme
                        keys: page.vaultKeys
                        onChanged: page.readVault()
                        // For the page's doors (`openSettings`).
                        Component.onCompleted: page.vaultCard = vaultCard
                    }

                    Label {
                        objectName: "accountsReading"
                        visible: !page.accountsKnown
                        Layout.fillWidth: true
                        text: page.sioul.text("ui-accounts-reading")
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }
                    Label {
                        objectName: "noAccounts"
                        visible: page.accountsKnown && page.accounts.length === 0
                        Layout.fillWidth: true
                        text: page.sioul.text("ui-no-accounts")
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }

                    // How far back mail and the agenda reach: the choice below the words
                    // when the screen is narrow (a phone), what it means under both.
                    Flow {
                        Layout.fillWidth: true
                            spacing: page.theme.gap

                        Label {
                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                            height: Math.max(implicitHeight, history.height)
                            verticalAlignment: Text.AlignVCenter
                            wrapMode: Text.Wrap
                            text: page.sioul.text("ui-history")
                            color: page.theme.text
                        }
                        PlainComboBox {
                            id: history

                            readonly property var weeks: [1, 2, 4, 13, 26, 52, 0]

                            width: 200
                            model: weeks.map(w => page.sioul.text("history-" + w))
                            currentIndex: Math.max(0, weeks.indexOf(page.sioul.historyWeeks()))
                            onActivated: index => page.sioul.setHistory(weeks[index])
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: page.sioul.text("ui-history-note")
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                        font.pixelSize: 13
                    }
                    // How often mail is fetched, beside how far back: what every address follows
                    // unless its card says its own (its one place, 24 November 2026: Mail ⚙ had it).
                    KeptRows {
                        id: fetchSettings

                        keyOf: setting => setting.key
                        list: page.sharedRows.filter(r => r.key === "fetch_minutes")

                        delegate: SettingRow {
                            required property int rowKey
                            readonly property var modelData: fetchSettings.entry(rowKey)

                            objectName: "setting:fetch_minutes"
                            Layout.fillWidth: true
                            setting: modelData
                            pending: page.pendingSettings.values
                            sioul: page.sioul
                            theme: page.theme
                            onSave: (key, value, shown) => page.saveShared(key, value, shown)
                        }
                    }

                    Item {
                    Layout.preferredHeight: 1
                    }
                }

                delegate: Panel {
                    id: card

                    required property int rowKey
                    readonly property var modelData: cards.entry(card.rowKey)
                    readonly property var scout: page.scouted !== null && page.scouted.address === card.modelData.identity ? page.scouted : null

                    width: yoursScroll.width
                    theme: page.theme

                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 10

                        // Who it is, whole; what its server offers beside it, or
                        // below it on a narrow screen (a phone).
                        GridLayout {
                            readonly property bool narrow: card.width < 520

                            Layout.fillWidth: true
                            columns: narrow ? 2 : 3
                            columnSpacing: page.theme.gap
                            rowSpacing: 4

                            Icon {
                                iconName: "user-identity"
                            }
                            // Selected and copied (CopyText.qml), as its servers below.
                            CopyText {
                                objectName: "accountIdentity"
                                Layout.fillWidth: true
                                sioul: page.sioul
                                theme: page.theme
                                kind: card.modelData.identity.indexOf("@") > 0 ? "email" : "plain"
                                text: card.modelData.identity
                                font.pixelSize: 17
                                font.weight: Font.DemiBold
                                // An address has no space to break at: anywhere, rather than cut.
                                wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                            }
                            Button {
                                Layout.fillWidth: true
                                Layout.maximumWidth: implicitWidth
                                Layout.columnSpan: parent.narrow ? 2 : 1
                                visible: card.modelData.identity.indexOf("@") > 0
                                flat: true
                                enabled: !page.sioul.scouting
                                icon.name: "system-search"
                                text: page.sioul.scouting && card.scout === null ? page.sioul.text("scout-asking") : page.sioul.text("scout-button")
                                onClicked: page.sioul.scoutAccount(card.modelData.identity)
                            }
                        }

                        KeptRows {
                            id: serviceRows

                            list: card.modelData.services
                            keyOf: service => service.id

                            delegate: ServiceBlock {
                                required property int rowKey

                                modelData: serviceRows.entry(rowKey)
                                Layout.fillWidth: true
                            }
                        }

                        // What the server says it offers besides.
                        ColumnLayout {
                            visible: card.scout !== null
                            Layout.fillWidth: true
                            spacing: 6

                            Label {
                                Layout.fillWidth: true
                                text: card.scout === null ? "" : page.sioul.textWith("scout-title", "server", card.scout.nextcloud ? card.scout.nextcloud.server.replace("https://", "") : card.modelData.identity.split("@")[1])
                                textFormat: Text.PlainText
                                font.weight: Font.DemiBold
                                wrapMode: Text.Wrap
                                color: page.theme.text
                            }
                            // Mail.
                            RowLayout {
                                visible: card.scout !== null && card.scout.mail !== null
                                Layout.fillWidth: true
                                spacing: 8

                                // What a server says of itself is plain text: a "<" opens no tag.
                                Label {
                                    Layout.fillWidth: true
                                    text: card.scout && card.scout.mail ? page.sioul.textWith("scout-mail", "server", card.scout.mail.line) + (card.scout.mail.have ? "  ·  " + page.sioul.text("scout-have") : "") : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.text
                                }
                            }
                            Flow {
                                visible: card.scout !== null && card.scout.mail !== null && !card.scout.mail.have
                                Layout.fillWidth: true
                                spacing: 8

                                Button {
                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                    visible: card.scout !== null && card.scout.dav_password
                                    enabled: !page.sioul.formBusy
                                    highlighted: true
                                    text: page.sioul.text("scout-mail-add")
                                    onClicked: {
                                        page.lastForm = "scout"
                                        page.sioul.addMailLike(card.modelData.identity, card.scout.mail.host, card.scout.mail.port, card.scout.mail.security, card.scout.mail.login)
                                    }
                                }
                                Button {
                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                    flat: true
                                    text: page.sioul.text("scout-mail-add-other")
                                    onClicked: page.addMailFor(card.modelData.identity)
                                }
                            }
                            // Calendars, tasks and contacts.
                            RowLayout {
                                visible: card.scout !== null && card.scout.dav !== null
                                Layout.fillWidth: true
                                spacing: 8

                                Label {
                                    Layout.fillWidth: true
                                    text: card.scout && card.scout.dav ? page.sioul.textWith("scout-dav", "server", card.scout.dav.url.replace("https://", "")) + (card.scout.dav.have ? "  ·  " + page.sioul.text("scout-have") : "") : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.text
                                }
                                Button {
                                    visible: card.scout !== null && card.scout.dav !== null && !card.scout.dav.have
                                    flat: true
                                    text: page.sioul.text("scout-dav-add")
                                    onClicked: page.addDavFor(card.modelData.identity)
                                }
                            }
                            // A Nextcloud, its apps.
                            Label {
                                visible: card.scout !== null && card.scout.nextcloud !== null
                                Layout.fillWidth: true
                                text: card.scout && card.scout.nextcloud ? page.sioul.textArgs("scout-nextcloud", JSON.stringify({ product: card.scout.nextcloud.product, version: card.scout.nextcloud.version })) + "  ·  " + (card.scout.nextcloud.asked ? page.sioul.text("scout-apps") : page.sioul.text("scout-apps-unasked")) : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: page.theme.text
                            }
                            Repeater {
                                model: card.scout && card.scout.nextcloud ? card.scout.nextcloud.apps : []

                                delegate: Label {
                                    required property var modelData

                                    Layout.fillWidth: true
                                    Layout.leftMargin: 12
                                    text: "·  " + modelData.title + "  —  " + page.sioul.text(modelData.in_sioul ? "scout-in-sioul" : "scout-not-in-sioul")
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: modelData.in_sioul ? page.theme.text : page.theme.muted
                                }
                            }
                            Label {
                                visible: card.scout !== null && card.scout.mail === null && card.scout.dav === null && card.scout.nextcloud === null
                                Layout.fillWidth: true
                                text: page.sioul.text("scout-nothing")
                                color: page.theme.muted
                            }
                            Label {
                                visible: page.sioul.formError !== "" && page.lastForm === "scout"
                                Layout.fillWidth: true
                                text: page.sioul.formError
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: page.theme.forged
                            }
                        }
                    }
                }

                footer: ColumnLayout {
                    width: yoursScroll.width
                    spacing: page.theme.gap

                    // What all addresses share, under them: the key for the AI that reads hostile mail,
                    // when one allows it (how often they are fetched is at the top, beside how far back).
                    KeptRows {
                        id: shared

                        keyOf: setting => setting.key
                        list: page.sharedRows.filter(r => r.key !== "fetch_minutes")

                        delegate: SettingRow {
                            required property int rowKey
                            readonly property var modelData: shared.entry(rowKey)

                            Layout.fillWidth: true
                            Layout.topMargin: page.theme.gap
                            setting: modelData
                            pending: page.pendingSettings.values
                            sioul: page.sioul
                            theme: page.theme
                            onSave: (key, value, shown) => page.saveShared(key, value, shown)
                        }
                    }
                    Item {
                        Layout.preferredHeight: page.theme.gap
                    }
                }
            }

            // Adding one.
            // Made the first time it is shown.
            Loader {
                id: addTab

                // What it holds, once made.
                readonly property var made: addTab.item

                active: tabs.made[1] === true
                sourceComponent: Component {
                    ScrollView {
                        id: addScroll

                        objectName: "addAccountTab"
                        contentWidth: availableWidth
                        clip: true

                            // What the page asks of this tab once it is made (`addTab.item`).
                            function fillFound(found) {
                                host.text = found.host
                                port.text = String(found.port)
                                security.currentIndex = found.security === "starttls" ? 1 : 0
                                login.text = found.login
                                password.text = ""
                                smtpHost.text = ""
                                smtpPort.text = ""
                                smtpSecurity.currentIndex = 0
                                page.smtpServerShown = false
                                // Once the found address's own bindings (its key kept) have followed.
                                Qt.callLater(() => {
                                    if (googleMail.made)
                                        googleMail.made.reset()
                                })
                                // Typed in another form meanwhile: the keyboard stays where it is.
                                const field = addScroll.Window.activeFocusItem
                                if (field !== null && field !== addressField && field.cursorPosition !== undefined)
                                    return
                                // Google's and Microsoft's mail ask no account password: their own forms instead.
                                // Nothing found: the server's name is typed first.
                                if (found.unfound === true)
                                    host.forceActiveFocus()
                                else if (!found.google && !found.microsoft)
                                    password.forceActiveFocus()
                            }
                            // The form an account was added from, emptied; what is typed in the two others stays.
                            function clear(form) {
                                if (form === "dav")
                                    addScroll.clearDav()
                                else if (form === "google")
                                    addScroll.clearGoogle()
                                else if (form === "mail")
                                    addScroll.clearMail()
                            }
                            function clearMail() {
                                addressField.text = ""
                                password.text = ""
                                smtpHost.text = ""
                                smtpPort.text = ""
                                smtpSecurity.currentIndex = 0
                                page.smtpServerShown = false
                                page.againId = ""
                                if (googleMail.made)
                                    googleMail.made.reset()
                            }
                            function clearDav() {
                                davAddress.text = ""
                                davPassword.text = ""
                                davUrl.text = ""
                                davLogin.text = ""
                            }
                            function clearGoogle() {
                                googleAddress.text = ""
                                googleId.text = ""
                                googleSecret.text = ""
                            }
                            function mailFor(address) {
                                addressField.text = address
                            }
                            function davFor(address, focus) {
                                davAddress.text = address
                                if (focus)
                                    davPassword.forceActiveFocus()
                            }
                            function googleFor(address) {
                                googleAddress.text = address
                            }
                            function showGoogle() {
                                Qt.callLater(() => addScroll.contentItem.contentY = Math.max(0, googlePanel.y - page.theme.gap))
                            }

                        ColumnLayout {
                            width: addScroll.availableWidth
                            spacing: page.theme.gap

                            // Android: the phone's own accounts, its addresses without their passwords.
                            ColumnLayout {
                                visible: page.sioul.phoneAccounts()
                                Layout.fillWidth: true
                                spacing: 4

                                Button {
                                    text: page.sioul.text("ui-phone-account")
                                    icon.name: "user-identity"
                                    icon.color: page.theme.text
                                    onClicked: page.sioul.choosePhoneAccount()
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: page.sioul.text("ui-phone-account-note")
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 13
                                    color: page.theme.muted
                                }
                            }

                            // Adding a mail account.
                            Panel {
                                Layout.fillWidth: true
                                                        theme: page.theme

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 10

                                    Label {
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        text: page.sioul.text("ui-add-account")
                                        font.pixelSize: 18
                                        color: page.theme.text
                                    }
                                    RowLayout {
                                        spacing: page.theme.gap

                                        TextField {
                                            id: addressField

                                            objectName: "mailAddress"
                                            Layout.fillWidth: true
                                            placeholderText: page.sioul.text("ui-address")
                                            inputMethodHints: Qt.ImhEmailCharactersOnly | Qt.ImhNoAutoUppercase
                                            onAccepted: if (find.enabled) find.clicked()
                                        }
                                        Button {
                                            id: find

                                            text: page.sioul.formBusy && page.found === null ? page.sioul.text("ui-finding") : page.sioul.text("ui-find-server")
                                            enabled: addressField.text.indexOf("@") > 0 && !page.sioul.formBusy
                                            onClicked: {
                                                page.lastForm = "mail"
                                                page.againId = ""
                                                page.sioul.discover(addressField.text)
                                            }
                                        }
                                    }

                                    // What was found, said before any password is typed.
                                    ColumnLayout {
                                        visible: page.found !== null
                                        Layout.fillWidth: true
                                        spacing: 10

                                        Label {
                                            Layout.fillWidth: true
                                            text: page.found ? page.found.by : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            color: page.theme.text
                                        }
                                        Label {
                                            visible: !page.oauthFound
                                            Layout.fillWidth: true
                                            text: page.found ? page.found.hint : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            color: page.theme.warm
                                        }
                                        Button {
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: implicitWidth
                                            visible: page.found !== null && !!page.found.help_url && !page.oauthFound
                                            text: page.sioul.text("ui-app-passwords")
                                            onClicked: Qt.openUrlExternally(page.found.help_url)
                                        }
                                        // Google's mail: an app password or Google's page (GoogleMail.qml),
                                        // made the first time an address is Google's.
                                        Loader {
                                            id: googleMail

                                            // What it holds, once made.
                                            readonly property var made: googleMail.item

                                            active: page.found !== null && page.found.google === true
                                            visible: active
                                            Layout.fillWidth: true
                                            sourceComponent: GoogleMail {
                                                sioul: page.sioul
                                                theme: page.theme
                                                keys: page.vaultKeys
                                                vault: page.vault
                                                held: vaultHeld
                                                address: addressField.text
                                                found: page.found
                                                againId: page.againId
                                                onStarted: page.lastForm = "mail"
                                                onDone: {
                                                    addTab.made.clear("mail")
                                                    page.sioul.found = ""
                                                    tabs.currentIndex = 0
                                                }
                                            }
                                        }
                                        // Microsoft's mail: Microsoft's page alone (MicrosoftMail.qml),
                                        // made the first time an address is Microsoft's; its fields
                                        // emptied by itself when another address is found.
                                        Loader {
                                            id: microsoftMail

                                            active: page.found !== null && page.found.microsoft === true
                                            visible: active
                                            Layout.fillWidth: true
                                            sourceComponent: MicrosoftMail {
                                                sioul: page.sioul
                                                theme: page.theme
                                                address: addressField.text
                                                found: page.found
                                                againId: page.againId
                                                unfoldAdmin: page.microsoftAdminUnfolded
                                                asked: page.microsoftAsked
                                                onStarted: page.lastForm = "mail"
                                            }
                                        }
                                        GridLayout {
                                            visible: !page.oauthFound
                                            Layout.fillWidth: true
                                            columns: 2
                                            columnSpacing: page.theme.gap
                                            rowSpacing: 8

                                            Label {
                                                text: page.sioul.text("ui-host")
                                                color: page.theme.muted
                                            }
                                            TextField {
                                                id: host
                                                Layout.fillWidth: true
                                            }
                                            Label {
                                                text: page.sioul.text("ui-port")
                                                color: page.theme.muted
                                            }
                                            TextField {
                                                id: port
                                                Layout.preferredWidth: 100
                                                validator: IntValidator {
                                                    bottom: 1
                                                    top: 65535
                                                }
                                            }
                                            Label {
                                                text: page.sioul.text("ui-security")
                                                color: page.theme.muted
                                            }
                                            PlainComboBox {
                                                id: security
                                                Layout.fillWidth: true
                                                model: [page.sioul.text("security-tls"), page.sioul.text("security-starttls")]
                                            }
                                            Label {
                                                text: page.sioul.text("ui-login")
                                                color: page.theme.muted
                                            }
                                            TextField {
                                                id: login
                                                Layout.fillWidth: true
                                            }
                                            Label {
                                                text: page.sioul.text("ui-password")
                                                color: page.theme.muted
                                            }
                                            PasswordField {
                                                id: password
                                                Layout.fillWidth: true
                                                sioul: page.sioul
                                                onAccepted: if (connect.enabled) connect.clicked()
                                            }
                                            Item {
                                                visible: mailVault.visible
                                                Layout.preferredWidth: 1
                                            }
                                            // Its password taken from your vault, found by the name it logs in with.
                                            VaultFill {
                                                id: mailVault

                                                sioul: page.sioul
                                                theme: page.theme
                                                keys: page.vaultKeys
                                                vault: page.vault
                                                site: host.text !== "" ? "https://" + host.text : ""
                                                user: login.text !== "" ? login.text : addressField.text
                                                field: password
                                                held: vaultHeld
                                                onProblem: text => page.sioul.status = text
                                                onOpened: page.readVault()
                                            }
                                        }
                                        // The sending server, when it is not the one Sioul would find:
                                        // folded; empty, it is found at the first message sent.
                                        RowLayout {
                                            visible: !page.oauthFound
                                            spacing: 4

                                            BareButton {
                                                Layout.fillWidth: true
                                                Layout.maximumWidth: implicitWidth
                                                flat: true
                                                text: (page.smtpServerShown ? "▾  " : "▸  ") + page.sioul.text("ui-smtp-server")
                                                onClicked: page.smtpServerShown = !page.smtpServerShown
                                            }
                                            ManualButton {
                                                sioul: page.sioul
                                                theme: page.theme
                                                about: page.sioul.text("ui-smtp-server")
                                                notes: [{ text: page.sioul.text("ui-smtp-server-note") }]
                                            }
                                        }
                                        GridLayout {
                                            visible: !page.oauthFound && page.smtpServerShown
                                            Layout.fillWidth: true
                                            columns: 2
                                            columnSpacing: page.theme.gap
                                            rowSpacing: 8

                                            Label {
                                                text: page.sioul.text("ui-host")
                                                color: page.theme.muted
                                            }
                                            TextField {
                                                id: smtpHost
                                                Layout.fillWidth: true
                                                inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                                            }
                                            Label {
                                                text: page.sioul.text("ui-port")
                                                color: page.theme.muted
                                            }
                                            TextField {
                                                id: smtpPort
                                                Layout.preferredWidth: 100
                                                placeholderText: smtpSecurity.currentIndex === 1 ? "587" : "465"
                                                validator: IntValidator {
                                                    bottom: 1
                                                    top: 65535
                                                }
                                            }
                                            Label {
                                                text: page.sioul.text("ui-security")
                                                color: page.theme.muted
                                            }
                                            PlainComboBox {
                                                id: smtpSecurity
                                                Layout.fillWidth: true
                                                model: [page.sioul.text("security-tls"), page.sioul.text("security-starttls")]
                                            }
                                        }
                                        Label {
                                            visible: !page.oauthFound
                                            Layout.fillWidth: true
                                            text: page.sioul.text("ui-password-note")
                                            wrapMode: Text.Wrap
                                            color: page.theme.muted
                                        }
                                        Button {
                                            id: connect

                                            visible: !page.oauthFound
                                            text: page.sioul.formBusy ? page.sioul.text("ui-connecting") : page.sioul.text("ui-connect")
                                            enabled: !page.sioul.formBusy && password.text.length > 0 && host.text.length > 0
                                            onClicked: {
                                                page.lastForm = "mail"
                                                page.sioul.addMailAccount(JSON.stringify({
                                                    address: addressField.text,
                                                    host: host.text,
                                                    port: parseInt(port.text) || 0,
                                                    security: security.currentIndex === 1 ? "starttls" : "tls",
                                                    login: login.text,
                                                    password: password.text,
                                                    smtp_host: smtpHost.text,
                                                    smtp_port: parseInt(smtpPort.text) || 0,
                                                    smtp_security: smtpSecurity.currentIndex === 1 ? "starttls" : "tls"
                                                }))
                                            }
                                        }
                                    }

                                    Label {
                                        visible: page.sioul.formError !== "" && page.lastForm === "mail"
                                        Layout.fillWidth: true
                                        text: page.sioul.formError
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.forged
                                    }
                                    // Nothing found: a Microsoft 365 address whose mail first goes
                                    // through another service is not recognised by its domain.
                                    Button {
                                        id: atMicrosoft

                                        visible: (page.found === null ? page.sioul.formError !== "" : page.found.unfound === true) && page.lastForm === "mail" && !page.sioul.formBusy && addressField.text.indexOf("@") > 0
                                        Layout.fillWidth: true
                                        flat: true
                                        text: page.sioul.text("ui-at-microsoft")
                                        contentItem: Label {
                                            text: atMicrosoft.text
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            color: page.theme.text
                                        }
                                        onClicked: page.sioul.discoverAtMicrosoft(addressField.text)
                                    }
                                }
                            }

                            // Adding contacts and calendars (CardDAV, CalDAV).
                            Panel {
                                Layout.fillWidth: true
                                theme: page.theme

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 10

                                    ManualHeading {
                                        sioul: page.sioul
                                        theme: page.theme
                                        text: page.sioul.text("ui-add-dav")
                                        notes: [{ text: page.sioul.text("ui-add-dav-note") }]
                                    }
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: 2
                                        columnSpacing: page.theme.gap
                                        rowSpacing: 8

                                        Label {
                                            text: page.sioul.text("ui-address")
                                            color: page.theme.muted
                                        }
                                        TextField {
                                            id: davAddress

                                            objectName: "davAddress"
                                            Layout.fillWidth: true
                                            inputMethodHints: Qt.ImhEmailCharactersOnly | Qt.ImhNoAutoUppercase
                                        }
                                        Label {
                                            text: page.sioul.text("ui-password")
                                            color: page.theme.muted
                                        }
                                        PasswordField {
                                            id: davPassword

                                            objectName: "davPassword"
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                        }
                                        Item {
                                            visible: davVault.visible
                                            Layout.preferredWidth: 1
                                        }
                                        VaultFill {
                                            id: davVault

                                            sioul: page.sioul
                                            theme: page.theme
                                            keys: page.vaultKeys
                                            vault: page.vault
                                            site: davUrl.text
                                            user: davLogin.text !== "" ? davLogin.text : davAddress.text
                                            field: davPassword
                                            held: vaultHeld
                                            onProblem: text => page.sioul.status = text
                                            onOpened: page.readVault()
                                        }
                                    }
                                    // Where the server is, when it cannot be found from the address.
                                    BareButton {
                                        Layout.fillWidth: true
                                        Layout.maximumWidth: implicitWidth
                                        flat: true
                                        text: (page.davServerShown ? "▾  " : "▸  ") + page.sioul.text("ui-dav-server")
                                        onClicked: page.davServerShown = !page.davServerShown
                                    }
                                    GridLayout {
                                        visible: page.davServerShown
                                        Layout.fillWidth: true
                                        columns: 2
                                        columnSpacing: page.theme.gap
                                        rowSpacing: 8

                                        Label {
                                            text: page.sioul.text("ui-host")
                                            color: page.theme.muted
                                        }
                                        TextField {
                                            id: davUrl

                                            Layout.fillWidth: true
                                            placeholderText: "https://…"
                                        }
                                        Label {
                                            text: page.sioul.text("ui-login")
                                            color: page.theme.muted
                                        }
                                        TextField {
                                            id: davLogin

                                            Layout.fillWidth: true
                                        }
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        text: page.sioul.text("ui-password-note")
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                    Button {
                                        text: page.sioul.formBusy && page.lastForm === "dav" ? page.sioul.text("ui-connecting") : page.sioul.text("ui-connect")
                                        enabled: !page.sioul.formBusy && davAddress.text.indexOf("@") > 0 && davPassword.text.length > 0
                                        onClicked: {
                                            page.lastForm = "dav"
                                            page.sioul.addDav(davAddress.text, davUrl.text, davLogin.text, davPassword.text)
                                        }
                                    }
                                    Label {
                                        visible: page.sioul.formError !== "" && page.lastForm === "dav"
                                        Layout.fillWidth: true
                                        text: page.sioul.formError
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.forged
                                    }
                                }
                            }

                            // Google's calendars and contacts: signed in on Google's page, with your own key.
                            Panel {
                                id: googlePanel

                                Layout.fillWidth: true
                                theme: page.theme

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 10

                                    Label {
                                        Layout.fillWidth: true
                                        wrapMode: Text.Wrap
                                        text: page.sioul.text("ui-add-google")
                                        font.pixelSize: 18
                                        color: page.theme.text
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        text: page.sioul.text(page.googleBuiltIn && !page.ownGoogleKey ? "ui-add-google-built-in" : "ui-add-google-note")
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                    // Sioul's own key in this build: your own only if you want it.
                                    WrapCheckBox {
                                        Layout.fillWidth: true
                                        visible: page.googleBuiltIn
                                        text: page.sioul.text("ui-google-own-key")
                                        checked: page.ownGoogleKey
                                        onToggled: page.ownGoogleKey = checked
                                    }
                                    // Its sentence wraps: on one line, it was wider than a phone.
                                    BareButton {
                                        id: googleStepsButton

                                        visible: !page.googleBuiltIn || page.ownGoogleKey
                                        Layout.fillWidth: true
                                        flat: true
                                        text: (page.googleStepsShown ? "▾  " : "▸  ") + page.sioul.text("ui-google-steps")
                                        // The arrow drawn from Sioul's arrows, never a font (Caret.qml); `text` keeps it.
                                        contentItem: RowLayout {
                                            spacing: 6

                                            Caret {
                                                visible: googleStepsButton.caret !== null
                                                Layout.alignment: Qt.AlignTop
                                                text: googleStepsButton.caret !== null ? (page.googleStepsShown ? "▾" : "▸") : ""
                                                font: googleStepsButton.font
                                                color: page.theme.text
                                            }
                                            Label {
                                                Layout.fillWidth: true
                                                text: googleStepsButton.caret !== null ? googleStepsButton.caret.rest : googleStepsButton.text
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                color: page.theme.text
                                            }
                                        }
                                        onClicked: page.googleStepsShown = !page.googleStepsShown
                                    }
                                    Label {
                                        visible: page.googleStepsShown
                                        Layout.fillWidth: true
                                        text: page.sioul.text("ui-google-steps-text")
                                        textFormat: Text.MarkdownText
                                        wrapMode: Text.Wrap
                                        color: page.theme.text
                                        onLinkActivated: link => Qt.openUrlExternally(link)
                                    }
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: 2
                                        columnSpacing: page.theme.gap
                                        rowSpacing: 8

                                        Label {
                                            text: page.sioul.text("ui-address")
                                            color: page.theme.muted
                                        }
                                        TextField {
                                            id: googleAddress

                                            Layout.fillWidth: true
                                            inputMethodHints: Qt.ImhEmailCharactersOnly | Qt.ImhNoAutoUppercase
                                        }
                                        Label {
                                            visible: !page.googleBuiltIn || page.ownGoogleKey
                                            text: page.sioul.text("ui-google-client-id")
                                            color: page.theme.muted
                                        }
                                        TextField {
                                            id: googleId

                                            visible: !page.googleBuiltIn || page.ownGoogleKey

                                            Layout.fillWidth: true
                                            placeholderText: "….apps.googleusercontent.com"
                                        }
                                        Label {
                                            visible: !page.googleBuiltIn || page.ownGoogleKey
                                            text: page.sioul.text("ui-google-client-secret")
                                            color: page.theme.muted
                                        }
                                        PasswordField {
                                            id: googleSecret

                                            visible: !page.googleBuiltIn || page.ownGoogleKey

                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                        }
                                        Item {
                                            visible: googleVault.visible
                                            Layout.preferredWidth: 1
                                        }
                                        // The key's secret, kept in your vault for Google's console.
                                        VaultFill {
                                            id: googleVault

                                            visible: page.vault !== "missing" && googleSecret.visible
                                            sioul: page.sioul
                                            theme: page.theme
                                            keys: page.vaultKeys
                                            vault: page.vault
                                            site: "https://console.cloud.google.com"
                                            user: googleId.text
                                            field: googleSecret
                                            held: vaultHeld
                                            onProblem: text => page.sioul.status = text
                                            onOpened: page.readVault()
                                        }
                                    }
                                    RowLayout {
                                        spacing: 8

                                        Button {
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: implicitWidth
                                            text: page.sioul.text("ui-google-sign-in")
                                            enabled: !page.sioul.formBusy && googleAddress.text.indexOf("@") > 0 && ((page.googleBuiltIn && !page.ownGoogleKey) || (googleId.text.trim().length > 0 && googleSecret.text.trim().length > 0))
                                            onClicked: {
                                                page.lastForm = "google"
                                                page.sioul.addGoogle(googleAddress.text, page.googleBuiltIn && !page.ownGoogleKey ? "" : googleId.text, page.googleBuiltIn && !page.ownGoogleKey ? "" : googleSecret.text, "")
                                            }
                                        }
                                        Button {
                                            visible: page.sioul.formBusy && page.lastForm === "google"
                                            flat: true
                                            text: page.sioul.text("ui-cancel")
                                            onClicked: page.sioul.cancelGoogle()
                                        }
                                    }
                                    Label {
                                        visible: page.sioul.formBusy && page.lastForm === "google"
                                        Layout.fillWidth: true
                                        text: page.sioul.text("ui-google-waiting")
                                        wrapMode: Text.Wrap
                                        color: page.theme.text
                                    }
                                    Label {
                                        visible: page.sioul.formError !== "" && page.lastForm === "google"
                                        Layout.fillWidth: true
                                        text: page.sioul.formError
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.forged
                                    }
                                }
                            }

                            Item {
                                Layout.preferredHeight: page.theme.gap
                            }
                        }
                    }
                }
            }

            // Encryption.
            // Made the first time it is shown: its rows cost seconds on a phone.
            Loader {
                active: tabs.made[2] === true
                sourceComponent: Component {
                    ScrollView {
                        id: keysScroll

                        contentWidth: availableWidth
                        clip: true
                        Component.onCompleted: {
                            page.keys = JSON.parse(page.sioul.pgpKeys() || "{\"keys\": [], \"without_key\": []}")
                            page.securityKeys = JSON.parse(page.sioul.securityKeys() || "{\"cards\": []}")
                        }

                            Connections {
                                target: page

                                // A passphrase, a password is its own file's.
                                function onImportingChanged() {
                                    keyPassphrase.text = ""
                                }
                                function onSmimeAskingChanged() {
                                    smimePassword.text = ""
                                }
                                function onPassphraseWanted() {
                                    keyPassphrase.forceActiveFocus()
                                }
                            }

                        ColumnLayout {
                            width: keysScroll.availableWidth
                            spacing: page.theme.gap

                            // Your security key: its private keys stay on it; Sioul keeps their public part.
                            Panel {
                                Layout.fillWidth: true
                                theme: page.theme

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 10

                                    ManualHeading {
                                        sioul: page.sioul
                                        theme: page.theme
                                        text: page.sioul.text("seckey-section")
                                        notes: [{ text: page.sioul.text("seckey-intro") }]
                                    }
                                    // The keys Sioul knows: what each signs for, its touch, its certificate.
                                    Repeater {
                                        model: page.securityKeys.cards

                                        delegate: ColumnLayout {
                                            id: knownKey

                                            required property var modelData

                                            Layout.fillWidth: true
                                            spacing: 2

                                            RowLayout {
                                                Layout.fillWidth: true
                                                spacing: 8

                                                Icon {
                                                    iconName: "dialog-password"
                                                }
                                                Label {
                                                    Layout.fillWidth: true
                                                    text: knownKey.modelData.title
                                                    textFormat: Text.PlainText
                                                    elide: Text.ElideRight
                                                    color: page.theme.text
                                                }
                                            }
                                            Repeater {
                                                model: [knownKey.modelData.signs_for, knownKey.modelData.touch, knownKey.modelData.source]

                                                delegate: Label {
                                                    required property string modelData

                                                    Layout.fillWidth: true
                                                    text: modelData
                                                    textFormat: Text.PlainText
                                                    wrapMode: Text.Wrap
                                                    color: page.theme.muted
                                                    font.pixelSize: 13
                                                }
                                            }
                                            Label {
                                                visible: knownKey.modelData.expiry !== ""
                                                Layout.fillWidth: true
                                                text: knownKey.modelData.expiry
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                color: knownKey.modelData.late ? page.theme.warm : page.theme.muted
                                                font.pixelSize: 13
                                            }
                                            Flow {
                                                Layout.fillWidth: true
                                                Layout.topMargin: 4
                                                spacing: 8

                                                // Expired or expiring, GnuPG here able to: its own pinentry asks the PIN.
                                                Button {
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    visible: knownKey.modelData.renewable === true
                                                    highlighted: true
                                                    text: page.sioul.text("seckey-renew")
                                                    onClicked: page.sioul.renewSecurityKey(knownKey.modelData.ident)
                                                }
                                                Button {
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    text: page.sioul.text("seckey-newer")
                                                    onClicked: page.lookFor(knownKey.modelData.ident)
                                                }
                                                Button {
                                                    flat: true
                                                    text: page.sioul.text("seckey-import-gnupg")
                                                    onClicked: page.sioul.importSecurityKeyFromGnupg(knownKey.modelData.ident)
                                                }
                                                Button {
                                                    flat: true
                                                    text: page.sioul.text("seckey-import-file")
                                                    onClicked: {
                                                        certificatePicker.forKey = knownKey.modelData.ident
                                                        certificatePicker.open()
                                                    }
                                                }
                                                Button {
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    flat: true
                                                    text: page.sioul.text("seckey-send")
                                                    onClicked: page.askToSend(knownKey.modelData.ident)
                                                }
                                                Button {
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    visible: knownKey.modelData.pin_held
                                                    flat: true
                                                    text: page.sioul.text("seckey-forget-pin")
                                                    onClicked: page.sioul.forgetSecurityKeyPin()
                                                }
                                                Button {
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    visible: knownKey.modelData.stoppable !== false
                                                    flat: true
                                                    text: page.sioul.text("seckey-stop")
                                                    onClicked: page.sioul.stopUsingSecurityKey(knownKey.modelData.ident)
                                                }
                                            }
                                            // The same by hand, each command to copy.
                                            CommandText {
                                                visible: (knownKey.modelData.by_hand || []).length > 0
                                                Layout.fillWidth: true
                                                Layout.topMargin: 2
                                                sioul: page.sioul
                                                theme: page.theme
                                                text: page.sioul.text("seckey-by-hand") + " " + (knownKey.modelData.by_hand || []).map(c => "`" + c + "`").join(" ")
                                                color: page.theme.muted
                                                pixelSize: 13
                                            }
                                        }
                                    }
                                    // The setup: what the key says, then where its public part comes from.
                                    RowLayout {
                                        visible: page.keySetup.state !== ""
                                        Layout.fillWidth: true
                                        spacing: 8

                                        BusyIndicator {
                                            visible: page.keySetup.state === "working"
                                            running: visible
                                            implicitWidth: 18
                                            implicitHeight: 18
                                        }
                                        // Its commands, if any, to copy (no smart card service, a locked key).
                                        CommandText {
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            theme: page.theme
                                            text: page.keySetup.line || ""
                                            color: page.keySetup.warm ? page.theme.warm : page.theme.text
                                        }
                                    }
                                    Label {
                                        visible: page.keySetup.state === "found"
                                        Layout.fillWidth: true
                                        text: page.sioul.text("seckey-lookup-tells")
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                        font.pixelSize: 13
                                    }
                                    Flow {
                                        visible: page.keySetup.state === "found" || page.keySetup.state === "missing" || page.keySetup.state === "problem" || page.keySetup.state === "plug" || page.keySetup.state === "publish" || page.keySetup.action === "publish" || page.keySetup.action === "renew-offer"
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Button {
                                            visible: page.keySetup.state === "found"
                                            highlighted: true
                                            text: page.sioul.text("seckey-look-for-it")
                                            onClicked: page.lookFor("")
                                        }
                                        // Also after GnuPG could not: once it can, or from a file written by hand.
                                        Button {
                                            visible: page.keySetup.state === "found" || page.keySetup.state === "missing" || (page.keySetup.state === "problem" && !!page.keySetup.fingerprint)
                                            text: page.sioul.text("seckey-import-gnupg")
                                            onClicked: page.sioul.importSecurityKeyFromGnupg(page.lookingFor)
                                        }
                                        Button {
                                            visible: page.keySetup.state === "found" || page.keySetup.state === "missing" || (page.keySetup.state === "problem" && !!page.keySetup.fingerprint)
                                            text: page.sioul.text("seckey-import-file")
                                            onClicked: {
                                                certificatePicker.forKey = page.lookingFor
                                                certificatePicker.open()
                                            }
                                        }
                                        // What goes public was said: sent on this press only.
                                        Button {
                                            visible: page.keySetup.state === "publish"
                                            highlighted: true
                                            text: page.sioul.text("seckey-send-confirm")
                                            onClicked: page.sioul.sendSecurityKeyToKeysOpenpgp(page.publishing)
                                        }
                                        // A part of the key expired: renewed from here, each subkey named.
                                        Button {
                                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                            visible: page.keySetup.action === "renew-offer"
                                            highlighted: true
                                            text: page.sioul.text("seckey-renew")
                                            onClicked: page.sioul.renewSecurityKey(page.keySetup.ident)
                                        }
                                        // Renewed: others have the new date once it is sent.
                                        Button {
                                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                            visible: page.keySetup.action === "publish"
                                            text: page.sioul.text("seckey-send")
                                            onClicked: page.askToSend(page.keySetup.ident)
                                        }
                                        Button {
                                            visible: page.keySetup.action === "release"
                                            highlighted: true
                                            text: page.sioul.text("seckey-release")
                                            onClicked: {
                                                const answer = JSON.parse(page.sioul.letGnupgRelease() || "{}")
                                                page.keySetup = { state: answer.done ? "working" : "problem", line: answer.line || "", tries: "", warm: !answer.done, action: answer.done ? "" : "retry", fingerprint: "", ident: "", commands: [] }
                                                if (answer.done)
                                                    page.sioul.readSecurityKey()
                                            }
                                        }
                                        // A phone whose NFC is off: Android's own switch.
                                        Button {
                                            visible: page.keySetup.action === "nfc-settings"
                                            highlighted: true
                                            text: page.sioul.text("seckey-nfc-settings")
                                            onClicked: page.sioul.openNfcSettings()
                                        }
                                        // A touch missed while GnuPG renewed the key: renewed again on this press.
                                        Button {
                                            visible: page.keySetup.action === "retry" || page.keySetup.action === "release" || page.keySetup.action === "lookup" || page.keySetup.action === "renew" || page.keySetup.action === "nfc-settings"
                                            text: page.sioul.text("seckey-try-again")
                                            onClicked: {
                                                if (page.keySetup.action === "lookup")
                                                    page.lookFor(page.lookingFor)
                                                else if (page.keySetup.action === "renew")
                                                    page.sioul.renewSecurityKey(page.keySetup.ident)
                                                else
                                                    page.sioul.readSecurityKey()
                                            }
                                        }
                                        Button {
                                            flat: true
                                            text: page.sioul.text("seckey-not-now")
                                            onClicked: {
                                                // A phone waiting for the key held to it stops.
                                                page.sioul.securityKeyNotNow("setup")
                                                page.keySetup = { state: "", line: "", tries: "", warm: false, action: "", fingerprint: "", ident: "", commands: [] }
                                            }
                                        }
                                    }
                                    // What the buttons do, by hand, each command to copy.
                                    CommandText {
                                        visible: (page.keySetup.commands || []).length > 0 && page.keySetup.state !== "working"
                                        Layout.fillWidth: true
                                        sioul: page.sioul
                                        theme: page.theme
                                        text: page.sioul.text("seckey-by-hand") + " " + (page.keySetup.commands || []).map(c => "`" + c + "`").join(" ")
                                        color: page.theme.muted
                                        pixelSize: 13
                                    }
                                    Button {
                                        Layout.fillWidth: true
                                        Layout.maximumWidth: implicitWidth
                                        visible: page.keySetup.state === "" || page.keySetup.state === "done"
                                        text: page.sioul.text("seckey-use")
                                        onClicked: {
                                            page.lookingFor = ""
                                            page.sioul.readSecurityKey()
                                        }
                                    }
                                }
                            }

                            // Encryption: your keys, made here or imported; others' keys folded.
                            Panel {
                                Layout.fillWidth: true
                                theme: page.theme

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 10

                                    ManualHeading {
                                        sioul: page.sioul
                                        theme: page.theme
                                        text: page.sioul.text("ui-encryption")
                                        notes: [{ text: page.sioul.text("ui-encryption-note") }]
                                    }
                                    Repeater {
                                        model: page.keys.keys.filter(k => k.own)

                                        // Narrow (a phone), its buttons wrap under its names: beside them they
                                        // laid the whole page wider than the screen.
                                        delegate: GridLayout {
                                            id: ownKey

                                            required property var modelData
                                            // Read on the page's width, never on its own: beside its names, its
                                            // buttons widen it, and it would never be narrow again.
                                            readonly property bool narrow: page.width < 600

                                            objectName: "ownKey"
                                            Layout.fillWidth: true
                                            columns: ownKey.narrow ? 2 : 3
                                            columnSpacing: 8
                                            rowSpacing: 4

                                            Icon {
                                                iconName: "document-encrypt"
                                            }
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 0

                                                Label {
                                                    Layout.fillWidth: true
                                                    text: ownKey.modelData.names.join(", ")
                                                    textFormat: Text.PlainText
                                                    elide: Text.ElideRight
                                                    color: page.theme.text
                                                }
                                                Label {
                                                    Layout.fillWidth: true
                                                    text: ownKey.modelData.fingerprint.match(/.{1,4}/g).join(" ") + (ownKey.modelData.expires ? "  ·  " + page.sioul.textWith("pgp-expires", "date", ownKey.modelData.expires) : "")
                                                    textFormat: Text.PlainText
                                                    objectName: "ownKeyFingerprint"
                                                    font.family: page.theme.mono
                                                    font.pixelSize: 12
                                                    wrapMode: Text.Wrap
                                                    color: page.theme.muted
                                                }
                                            }
                                            Flow {
                                                objectName: "ownKeyActs"
                                                Layout.columnSpan: ownKey.narrow ? 2 : 1
                                                Layout.fillWidth: ownKey.narrow
                                                spacing: 8

                                                Button {
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    text: page.sioul.text("ui-export-key")
                                                    onClicked: page.sioul.pgpExport(ownKey.modelData.fingerprint)
                                                }
                                                // Made here: its revocation certificate, kept beside it, to copy somewhere safe.
                                                Button {
                                                    visible: ownKey.modelData.revocation === true
                                                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                    text: page.sioul.text("ui-save-revocation")
                                                    onClicked: page.sioul.pgpSaveRevocation(ownKey.modelData.fingerprint)
                                                }
                                            }
                                        }
                                    }
                                    // Copies kept beside drafts waiting for a certificate of yours to be
                                    // encrypted again: one quiet line, nothing to press.
                                    Label {
                                        visible: (page.keys.copies_waiting || "") !== ""
                                        Layout.fillWidth: true
                                        text: page.keys.copies_waiting || ""
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                        font.pixelSize: 13
                                    }
                                    Repeater {
                                        model: page.keys.without_key

                                        delegate: Button {
                                            id: makeKey

                                            required property string modelData

                                            // A long address never widens the page: cut short at its edge.
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: implicitWidth
                                            text: page.theme.plain(page.sioul.textWith("ui-make-key", "address", makeKey.modelData))
                                            onClicked: page.sioul.pgpGenerate(makeKey.modelData)
                                        }
                                    }
                                    // On a computer, an address your security key serves, read on
                                    // another computer of yours: read it here, never a second key.
                                    Repeater {
                                        model: page.keys.read_here || []

                                        delegate: ColumnLayout {
                                            id: readHere

                                            required property string modelData

                                            Layout.fillWidth: true
                                            spacing: 4

                                            Label {
                                                Layout.fillWidth: true
                                                text: readHere.modelData
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                color: page.theme.muted
                                                font.pixelSize: 13
                                            }
                                            Button {
                                                Layout.fillWidth: true
                                                Layout.maximumWidth: implicitWidth
                                                text: page.sioul.text("seckey-use")
                                                onClicked: {
                                                    page.lookingFor = ""
                                                    page.sioul.readSecurityKey()
                                                }
                                            }
                                        }
                                    }
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Button {
                                            text: page.sioul.text("ui-import-key")
                                            onClicked: keyPicker.open()
                                        }
                                        PasswordField {
                                            id: keyPassphrase

                                            objectName: "keyPassphrase"
                                            visible: page.importing !== ""
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            placeholderText: page.sioul.text("ui-key-passphrase")
                                            onAccepted: importNow.clicked()
                                        }
                                        Button {
                                            id: importNow

                                            objectName: "pgpImportNow"
                                            visible: page.importing !== ""
                                            enabled: !page.keyReading
                                            text: page.sioul.text(page.keyReading ? "import-reading" : "ui-import")
                                            // The file read and its keys taken off the window's thread; the
                                            // passphrase goes with the act and is not kept here.
                                            onClicked: {
                                                if (page.keyReading)
                                                    return
                                                page.keyReading = true
                                                page.lastForm = "pgp"
                                                const url = page.importing
                                                const passphrase = keyPassphrase.text
                                                page.actsOff.act("pgp-import", { url: url, passphrase: passphrase }, () => JSON.stringify({ problem: page.sioul.pgpImport(url, passphrase) }), answer => {
                                                    page.keyReading = false
                                                    if (answer.problem) {
                                                        keyError.text = answer.problem
                                                        return
                                                    }
                                                    keyError.text = ""
                                                    // Another file chosen meanwhile: its passphrase is still asked.
                                                    if (page.importing === url)
                                                        page.importing = ""
                                                })
                                            }
                                        }
                                    }
                                    Label {
                                        id: keyError

                                        visible: text !== ""
                                        Layout.fillWidth: true
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.forged
                                    }
                                    BareButton {
                                        visible: page.keys.keys.some(k => !k.own)
                                        flat: true
                                        text: (page.othersShown ? "▾  " : "▸  ") + page.sioul.text("ui-others-keys")
                                        onClicked: page.othersShown = !page.othersShown
                                    }
                                    Repeater {
                                        model: page.othersShown ? page.keys.keys.filter(k => !k.own) : []

                                        delegate: RowLayout {
                                            id: otherKey

                                            required property var modelData

                                            Layout.fillWidth: true
                                            Layout.leftMargin: 12
                                            spacing: 8

                                            // Their names come with their mail (Autocrypt): plain text.
                                            Label {
                                                Layout.fillWidth: true
                                                text: otherKey.modelData.names.join(", ")
                                                textFormat: Text.PlainText
                                                elide: Text.ElideRight
                                                color: page.theme.text
                                            }
                                            Button {
                                                flat: true
                                                text: page.sioul.text("ui-remove")
                                                onClicked: page.sioul.pgpRemove(otherKey.modelData.fingerprint)
                                            }
                                        }
                                    }
                                }
                            }

                            // Mail signed with a certificate (S/MIME): the certificates kept.
                            Panel {
                                Layout.fillWidth: true
                                theme: page.theme

                                ColumnLayout {
                                    anchors.fill: parent
                                    spacing: 10

                                    ManualHeading {
                                        sioul: page.sioul
                                        theme: page.theme
                                        text: page.sioul.text("smime-title")
                                        notes: [{ text: page.sioul.text("smime-help") }]
                                    }
                                    Label {
                                        visible: (page.keys.certificates || []).length === 0
                                        Layout.fillWidth: true
                                        text: page.sioul.text("smime-none")
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                    Repeater {
                                        model: page.keys.certificates || []

                                        delegate: CertificateDetails {
                                            required property var modelData

                                            objectName: "smimeCertificate"
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            theme: page.theme
                                            title: modelData.holder
                                            certificates: [modelData]
                                        }
                                    }
                                    Label {
                                        visible: page.smimeAsking !== ""
                                        Layout.fillWidth: true
                                        text: page.sioul.text("smime-import-asks")
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                    RowLayout {
                                        visible: page.smimeAsking !== ""
                                        Layout.fillWidth: true
                                        spacing: 8

                                        PasswordField {
                                            id: smimePassword

                                            objectName: "smimePassword"
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            placeholderText: page.sioul.text("smime-import-password")
                                            onAccepted: smimeImportNow.clicked()
                                        }
                                        Button {
                                            id: smimeImportNow

                                            objectName: "smimeImportNow"
                                            enabled: !page.smimeReading
                                            text: page.sioul.text(page.smimeReading ? "import-reading" : "ui-import")
                                            onClicked: {
                                                if (page.smimeReading)
                                                    return
                                                const password = smimePassword.text
                                                smimePassword.text = ""
                                                page.importCertificate(page.smimeAsking, password)
                                            }
                                        }
                                    }
                                    Label {
                                        visible: page.smimeAuthorities.url !== ""
                                        Layout.fillWidth: true
                                        text: page.smimeAuthorities.own ? page.smimeAuthorities.own : page.sioul.textWith("smime-authority-asks", "names", page.smimeAuthorities.names)
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.warm
                                    }
                                    Flow {
                                        visible: page.smimeAuthorities.url !== ""
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Button {
                                            text: page.sioul.text("ui-cancel")
                                            onClicked: page.smimeAuthorities = ({ url: "", names: "", own: "" })
                                        }
                                        Button {
                                            objectName: "smimeKeepOwn"
                                            visible: !!page.smimeAuthorities.own
                                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                            enabled: !page.smimeReading
                                            text: page.sioul.text("smime-own-keep")
                                            onClicked: page.importCertificate(page.smimeAuthorities.url, "", "own")
                                        }
                                        Button {
                                            objectName: "smimeRecognise"
                                            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                            enabled: !page.smimeReading
                                            text: page.sioul.text("smime-authority-recognise")
                                            onClicked: page.importCertificate(page.smimeAuthorities.url, "", "authority")
                                        }
                                    }
                                    Button {
                                        objectName: "smimeImport"
                                        enabled: !page.smimeReading
                                        text: page.sioul.text(page.smimeReading ? "import-reading" : "smime-import")
                                        onClicked: smimePicker.open()
                                    }
                                    Label {
                                        visible: page.smimeProblem !== ""
                                        Layout.fillWidth: true
                                        text: page.smimeProblem
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.warm
                                    }
                                }
                            }

                        }
                    }
                }
            }
        }
    }

    // One service of an address: its server, its switch, what its watcher
    // said; for mail, its own settings in full.
    component ServiceBlock: ColumnLayout {
        id: service

        required property var modelData
        // Mail's own settings, read when unfolded (`settingsShown`).
        readonly property bool hasSettings: service.modelData.service === "mail" && service.modelData.enabled
        property var settings: []
        property bool settingsShown: false
        property bool detailsShown: false
        // Read again once a setting is written (`page.settingsWritten`), while shown.
        readonly property Connections settingsFollow: Connections {
            target: page
            function onSettingsWritten() {
                if (service.settingsShown)
                    service.settingsAsked.againSaid()
            }
        }
        // Its settings, made off the window's thread (Asked.qml, issue #4).
        readonly property Asked settingsAsked: Asked {
            sioul: page.sioul
            kind: "settings-account:" + service.modelData.id
            direct: () => page.sioul.settings("account:" + service.modelData.id) || "[]"
            onArrived: text => {
                service.settings = JSON.parse(text)
                // A value written that this reading does not hold: one more reading, at once (R12-5).
                if (page.pendingSettings.arrived(service.settings, true))
                    service.settingsAsked.againSaid()
            }
        }

        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: page.theme.gap

            Icon {
                iconName: service.modelData.service === "mail" ? "internet-mail" : "view-calendar"
            }
            // Copy gives its server alone (CopyText.qml).
            CopyText {
                objectName: "accountServer"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                kind: "url"
                value: service.modelData.rows.length > 0 ? service.modelData.rows[0].value : ""
                text: page.sioul.text("account-service-" + service.modelData.service) + (service.modelData.rows.length > 0 ? "  ·  " + service.modelData.rows[0].value : "")
                font.weight: Font.DemiBold
                // Its server, on a second line rather than cut, on a narrow screen.
                wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                color: service.modelData.enabled ? page.theme.text : page.theme.muted
            }
            Switch {
                id: serviceSwitch

                checked: service.modelData.enabled
                Accessible.name: page.sioul.text("account-service-" + service.modelData.service)
                ToolTip.visible: hovered
                ToolTip.text: page.sioul.text("account-switch-help")
                ToolTip.delay: 500
                onToggled: {
                    const problem = page.sioul.setAccountEnabled(service.modelData.id, checked)
                    if (problem !== "") {
                        page.sioul.status = problem
                        // Not changed: the switch says so again.
                        serviceSwitch.checked = Qt.binding(() => service.modelData.enabled)
                    }
                }
            }
            Button {
                flat: true
                text: page.sioul.text("ui-remove")
                onClicked: {
                    page.removing = service.modelData.id
                    confirm.now().open()
                }
            }
        }
        RowLayout {
            visible: service.modelData.status !== ""
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: 8

            // A problem in the warm colour of its words, not Breeze's orange alarm.
            Icon {
                iconName: service.modelData.status_error ? "dialog-warning" : "dialog-ok-apply"
                color: service.modelData.status_error ? page.theme.warm : page.theme.text
                size: 16
            }
            // Copied whole, to send to whoever looks after the server.
            CopyText {
                objectName: "accountStatus"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                text: service.modelData.status
                wrapMode: TextEdit.Wrap
                color: service.modelData.status_error ? page.theme.warm : page.theme.text
            }
            // Google ended the access: its page again, with the key kept.
            Button {
                visible: service.modelData.google && service.modelData.service !== "mail" && (service.modelData.status_error || service.modelData.sign_in_refused)
                enabled: !page.sioul.formBusy
                text: page.sioul.text("ui-google-again")
                onClicked: {
                    page.lastForm = "google"
                    page.sioul.addGoogle(service.modelData.address, "", "", service.modelData.id)
                }
            }
        }
        // Its items that did not reach this server, item by item (RefusedLog.qml): a quiet
        // line, no count, read as the card is made.
        RowLayout {
            id: refusedLine

            // Counted off the window's thread (`refusedAsked`): the whole log, each line made, was read here per card.
            readonly property bool holds: service.modelData.service !== "mail" && (page.refusedCounts[service.modelData.id] || 0) > 0

            objectName: "accountRefused"
            visible: refusedLine.holds
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: page.sioul.text("refused-account-line")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.text
            }
            Button {
                objectName: "accountRefusedOpen"
                // Narrow, cut short rather than laying the card wider than the screen.
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                flat: true
                text: page.sioul.text("refused-open-log")
                onClicked: refusedLog.now().show(service.modelData.id)
            }
        }
        // Its password, given again whatever its status says, so that nobody is
        // ever locked out (9 December 2026: a Yahoo account said its password was
        // refused, and nothing here let it be given again). Prominent when it is
        // wanted (refused, by any of its servers, or none kept on this device),
        // with the provider's page for an app password (Yahoo's, Google's);
        // quiet otherwise. Never for Google's or Microsoft's sign-in, nor at
        // Microsoft's server, which takes none. Below the line, to fit a phone.
        Flow {
            id: signIn

            // The provider's words and page when its server takes app passwords only, else {}.
            readonly property var appWords: service.modelData.password_based ? JSON.parse(page.sioul.appPasswordFor(service.modelData.host || "") || "{}") : ({})
            readonly property bool wanted: service.modelData.password_wanted

            objectName: "signIn"
            visible: service.modelData.password_based
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: 8

            // Refused while its last sync went through (its sending server, a search):
            // said here, since its line says nothing of it.
            Label {
                objectName: "passwordRefusedLine"
                visible: signIn.wanted && !service.modelData.status_error
                width: signIn.width
                text: page.sioul.text("account-password-refused-line")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }
            Button {
                objectName: "passwordButton"
                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                highlighted: signIn.wanted
                flat: !signIn.wanted
                enabled: !page.sioul.formBusy
                text: page.sioul.text(signIn.wanted && signIn.appWords.url ? "account-app-password" : "account-password")
                onClicked: page.askPassword(service.modelData)
            }
            // Its servers and its login, corrected without removing the account.
            Button {
                objectName: "serversButton"
                visible: service.modelData.service === "mail"
                flat: true
                enabled: !page.sioul.formBusy
                text: page.sioul.text("account-servers")
                onClicked: page.askServers(service.modelData)
            }
            // Where the provider makes the app password, in the system's browser.
            Button {
                objectName: "appPasswordPage"
                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                visible: signIn.wanted && !!signIn.appWords.url
                flat: true
                text: page.sioul.text("ui-app-passwords")
                icon.name: "internet-web-browser"
                icon.color: page.theme.text
                onClicked: Qt.openUrlExternally(signIn.appWords.url)
            }
        }
        // Microsoft's mail: its access ended (or never given on this device), or
        // added with a password Microsoft no longer takes: Microsoft's page.
        // Never a password. Below the line, to fit a phone.
        Flow {
            visible: service.modelData.service === "mail" && ((service.modelData.microsoft && (service.modelData.status_error || service.modelData.sign_in_refused)) || (service.modelData.at_microsoft && !service.modelData.microsoft))
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: 8

            Button {
                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                enabled: !page.sioul.formBusy
                text: page.sioul.text(service.modelData.microsoft ? "ui-microsoft-again" : "ui-microsoft-sign-in")
                onClicked: page.mailAgain(service.modelData)
            }
        }
        // Google's mail signed in with Google, its access ended (or never given on
        // this device): Google's page again, or an app password instead; never
        // the account's password. Below the line, to fit a phone.
        Flow {
            visible: service.modelData.google && service.modelData.service === "mail" && (service.modelData.status_error || service.modelData.sign_in_refused)
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: 8

            Button {
                enabled: !page.sioul.formBusy
                text: page.sioul.text("ui-google-again")
                onClicked: page.mailAgain(service.modelData)
            }
            Button {
                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                enabled: !page.sioul.formBusy
                text: page.sioul.text("ui-gmail-again-app-password")
                onClicked: page.askPassword(service.modelData)
            }
        }
        // Mail: what it is for, its shield, how far back, how often: folded, made
        // when unfolded (a card with them all took half a second on a phone).
        BareButton {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: service.hasSettings
            Layout.leftMargin: 20
            flat: true
            text: (service.settingsShown ? "▾  " : "▸  ") + page.sioul.text("account-settings")
            onClicked: {
                if (!service.settingsShown)
                    service.settingsAsked.again()
                service.settingsShown = !service.settingsShown
            }
        }
        Loader {
            active: service.settingsShown
            visible: active
            Layout.fillWidth: true
            Layout.leftMargin: 28

            sourceComponent: ColumnLayout {
                spacing: 6

                KeptRows {
                    id: settingRows

                    keyOf: setting => setting.key
                    list: service.settings

                    delegate: SettingRow {
                        required property int rowKey
                        readonly property var modelData: settingRows.entry(rowKey)

                        Layout.fillWidth: true
                        setting: modelData
                        sioul: page.sioul
                        theme: page.theme
                        pending: page.pendingSettings.values
                        onSave: (key, value, shown) => page.saveShared(key, value, shown)
                    }
                }
            }
        }
        // Its rank, then your name and signature: below one another when the screen is narrow.
        Flow {
            visible: service.modelData.service === "mail" && service.modelData.enabled
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: page.theme.gap

            Label {
                height: priority.height
                verticalAlignment: Text.AlignVCenter
                text: page.sioul.text("account-row-priority")
                color: page.theme.muted
            }
            PlainComboBox {
                id: priority

                readonly property var levels: ["above", "average", "below"]

                width: 220
                model: levels.map(level => page.sioul.text("priority-" + level))
                currentIndex: levels.indexOf(service.modelData.priority)
                onActivated: index => page.sioul.setPriority(service.modelData.id, levels[index])
            }
            Button {
                flat: true
                text: page.sioul.text("ui-writing")
                onClicked: writing.now().edit(service.modelData)
            }
        }
        // Its colour in the mailbox (the unified mailbox's part 4): its mark's tint and
        // the accent on the left edge of its rows, one of eight, or as its rank gives
        // it; carried with your settings to your other devices. With a single address
        // there is no mark at all.
        Flow {
            objectName: "accountColour"
            visible: service.modelData.service === "mail" && service.modelData.enabled && page.accounts.filter(a => a.service === "mail" && a.enabled).length > 1
            Layout.fillWidth: true
            Layout.leftMargin: 28
            spacing: 6

            Label {
                height: 26
                verticalAlignment: Text.AlignVCenter
                rightPadding: 4
                text: page.sioul.text("account-colour")
                color: page.theme.muted
            }
            Repeater {
                model: page.theme.tints.length

                delegate: AbstractButton {
                    id: swatch

                    required property int index
                    readonly property bool chosen: service.modelData.tint === swatch.index

                    objectName: "colour:" + swatch.index
                    implicitWidth: 26
                    implicitHeight: 26
                    focusPolicy: Qt.StrongFocus
                    Accessible.name: page.sioul.textWith("account-colour-n", "n", String(swatch.index + 1))
                    Accessible.checked: swatch.chosen
                    onClicked: page.sioul.setAccountColour(service.modelData.id, swatch.index)

                    background: Rectangle {
                        radius: 6
                        color: page.theme.tints[swatch.index]
                        border.width: swatch.chosen || swatch.visualFocus ? 2 : 1
                        border.color: swatch.visualFocus ? page.theme.focus : swatch.chosen ? page.theme.text : page.theme.line
                    }
                    contentItem: Label {
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        text: swatch.chosen ? "✓" : ""
                        color: page.theme.text
                    }
                    // Its accent, as the left edge of its rows shows it.
                    Rectangle {
                        x: 3
                        y: 4
                        width: 4
                        height: swatch.height - 8
                        radius: 2
                        color: page.theme.accents[swatch.index]
                    }
                }
            }
            Button {
                visible: service.modelData.colour >= 0
                flat: true
                text: page.sioul.text("account-colour-auto")
                onClicked: page.sioul.setAccountColour(service.modelData.id, -1)
            }
        }
        // Server, sender checks, where things are kept: folded.
        BareButton {
            visible: service.modelData.rows.length > 0
            Layout.leftMargin: 20
            flat: true
            text: (service.detailsShown ? "▾  " : "▸  ") + page.sioul.text("account-details")
            onClicked: service.detailsShown = !service.detailsShown
        }
        // Made when unfolded.
        Loader {
            active: service.detailsShown
            visible: active
            Layout.fillWidth: true
            Layout.leftMargin: 28

            sourceComponent: GridLayout {
                columns: 2
                columnSpacing: page.theme.gap
                rowSpacing: 2

                Repeater {
                    model: service.modelData.rows.reduce((all, r) => all.concat([r.label, r.value]), [])

                    delegate: Label {
                        id: cell

                        required property string modelData
                        required property int index

                        Layout.fillWidth: cell.index % 2 === 1
                        text: cell.modelData
                        textFormat: Text.PlainText
                        // A folder's path has no space to break at: anywhere, then.
                        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                        font.pixelSize: 13
                        color: cell.index % 2 === 0 ? page.theme.muted : page.theme.text
                    }
                }
            }
        }
    }

    // What did not reach an account's server, item by item (RefusedLog.qml).
    Later {
        id: refusedLog

        sourceComponent: Component {
            RefusedLog {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // Your name as recipients see it, and your signature, for one account (SignatureForm.qml).
    Later {
        id: writing

        sourceComponent: Component {
            SignatureForm {
                sioul: page.sioul
                theme: page.theme
                room: page.width
            }
        }
    }

    Later {
        id: confirm

        sourceComponent: Component {
            SafeDialog {
                id: confirmForm

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(480, Math.min(page.width, confirmForm.roomWidth) - 2 * page.theme.gap)
                // A Microsoft account's mail kept here: deleted unless unticked (Microsoft's terms).
                readonly property bool microsoft: page.removingAccount !== null && page.removingAccount.microsoft === true
                onAboutToShow: deleteMail.checked = true
                onAccepted: page.sioul.removeAccount(page.removing, confirmForm.microsoft && deleteMail.checked)

                contentItem: ScrollView {
                    id: confirmFormScroll

                    contentWidth: availableWidth
                    clip: true

                    ColumnLayout {
                        width: confirmFormScroll.availableWidth
                        spacing: 10

                        Label {
                            Layout.fillWidth: true
                            text: page.sioul.textWith(confirmForm.microsoft ? "ui-remove-confirm-microsoft" : "ui-remove-confirm", "id", page.removing)
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.text
                        }
                        WrapCheckBox {
                            id: deleteMail

                            visible: confirmForm.microsoft
                            Layout.fillWidth: true
                            text: page.sioul.text("ui-remove-microsoft-mail")
                            checked: true
                        }
                    }
                }

                footer: DialogFoot {
                    sioul: page.sioul
                    theme: page.theme
                    mainText: page.sioul.text("ui-remove")
                    cautious: true
                    onAccepted: confirmForm.accept()
                    onRejected: confirmForm.reject()
                }
            }
        }
    }
}
