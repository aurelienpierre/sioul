// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A mail account's servers, corrected without removing the account: a name
// mistyped, a server the provider renamed, another port, another login. Its
// password is typed again (or taken from your Bitwarden vault, as in
// AccountPassword.qml): it goes to the servers named here. Both are signed in
// to before anything changes, and the mailbox there must be the one kept here
// (sioul_sync::servers); else nothing changes, and why is said here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    required property var sioul
    required property var theme
    // The account, as the Accounts page has it: id, address, login, and its servers.
    property var account: null
    property string problem: ""
    // Bitwarden: "missing" (no account set), "locked" or "unlocked".
    property string vault: "missing"
    // What asks a security key (VaultUnlock.qml's `keys`): the window's, none on a phone.
    property var keys: null
    // The page's keeper of fields holding a vault's password (VaultHeld.qml).
    property var held: null
    // The encryptions, in the order of the boxes.
    readonly property var ways: ["tls", "starttls"]
    readonly property bool ready: host.text.trim() !== "" && password.text !== "" && !dialog.sioul.formBusy

    function ask(account) {
        dialog.account = account
        dialog.problem = ""
        dialog.vault = dialog.sioul.bitwardenState()
        host.text = account.host || ""
        port.text = account.port > 0 ? String(account.port) : ""
        security.currentIndex = Math.max(0, dialog.ways.indexOf(account.security))
        login.text = account.login || account.address || ""
        smtpHost.text = account.smtp_host || ""
        smtpPort.text = account.smtp_port > 0 ? String(account.smtp_port) : ""
        smtpSecurity.currentIndex = Math.max(0, dialog.ways.indexOf(account.smtp_security))
        password.text = ""
        dialog.open()
        host.forceActiveFocus()
    }

    function keep() {
        if (!dialog.ready)
            return
        dialog.problem = ""
        dialog.sioul.setAccountServers(dialog.account.id, JSON.stringify({
            host: host.text,
            port: parseInt(port.text) || 0,
            security: dialog.ways[security.currentIndex],
            login: login.text,
            password: password.text,
            smtp_host: smtpHost.text,
            smtp_port: parseInt(smtpPort.text) || 0,
            smtp_security: dialog.ways[smtpSecurity.currentIndex]
        }))
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? dialog.roomWidth : 520) - 2 * dialog.theme.gap)
    title: dialog.theme.plain(dialog.account !== null ? dialog.sioul.textWith("account-servers-title", "account", dialog.account.address || dialog.account.id) : "")
    // Closed: emptied, and when the vault filled it, its undo and redo purged too (VaultHeld.qml).
    onClosed: {
        if (dialog.held)
            dialog.held.letGo(password)
        password.text = ""
    }

    Connections {
        target: dialog.sioul

        function onAccountServersDone(id, problem) {
            if (dialog.account === null || id !== dialog.account.id)
                return
            if (problem === "")
                dialog.close()
            else
                dialog.problem = problem
        }
    }

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    // A server's field labels, and its section's title.
    component Named: Label {
        color: dialog.theme.muted
    }
    component Section: Label {
        Layout.columnSpan: 2
        Layout.fillWidth: true
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: dialog.theme.text
    }
    component PortField: TextField {
        Layout.preferredWidth: 100
        validator: IntValidator {
            bottom: 1
            top: 65535
        }
    }
    component WayBox: PlainComboBox {
        Layout.fillWidth: true
        model: [dialog.sioul.text("security-tls"), dialog.sioul.text("security-starttls")]
    }

    contentItem: ScrollView {
        id: dialogScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: dialogScroll.availableWidth
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: dialog.sioul.text("account-servers-help")
                wrapMode: Text.Wrap
                color: dialog.theme.text
            }
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: dialog.theme.gap
                rowSpacing: 8

                Section {
                    text: dialog.sioul.text("account-servers-receiving")
                }
                Named {
                    text: dialog.sioul.text("ui-host")
                }
                TextField {
                    id: host

                    objectName: "serverHost"
                    Layout.fillWidth: true
                    inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                }
                Named {
                    text: dialog.sioul.text("ui-port")
                }
                PortField {
                    id: port

                    objectName: "serverPort"
                    placeholderText: security.currentIndex === 1 ? "143" : "993"
                }
                Named {
                    text: dialog.sioul.text("ui-security")
                }
                WayBox {
                    id: security

                    objectName: "serverSecurity"
                }
                Named {
                    text: dialog.sioul.text("ui-login")
                }
                TextField {
                    id: login

                    objectName: "serverLogin"
                    Layout.fillWidth: true
                    inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                }
                Section {
                    Layout.topMargin: 8
                    text: dialog.sioul.text("account-servers-sending")
                }
                Named {
                    text: dialog.sioul.text("ui-host")
                }
                TextField {
                    id: smtpHost

                    objectName: "sendingHost"
                    Layout.fillWidth: true
                    inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                }
                Label {
                    visible: smtpHost.text.trim() === ""
                    Layout.columnSpan: 2
                    Layout.fillWidth: true
                    text: dialog.sioul.text("account-servers-sending-empty")
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: dialog.theme.muted
                }
                Named {
                    visible: smtpHost.text.trim() !== ""
                    text: dialog.sioul.text("ui-port")
                }
                PortField {
                    id: smtpPort

                    objectName: "sendingPort"
                    visible: smtpHost.text.trim() !== ""
                    placeholderText: smtpSecurity.currentIndex === 1 ? "587" : "465"
                }
                Named {
                    visible: smtpHost.text.trim() !== ""
                    text: dialog.sioul.text("ui-security")
                }
                WayBox {
                    id: smtpSecurity

                    objectName: "sendingSecurity"
                    visible: smtpHost.text.trim() !== ""
                }
            }
            PasswordField {
                id: password

                objectName: "serversPassword"
                sioul: dialog.sioul
                Layout.fillWidth: true
                Layout.topMargin: 8
                placeholderText: dialog.theme.plain(dialog.sioul.text("ui-password"))
                onAccepted: dialog.keep()
            }
            VaultFill {
                sioul: dialog.sioul
                theme: dialog.theme
                keys: dialog.keys
                vault: dialog.vault
                site: host.text.trim() !== "" ? "https://" + host.text.trim() : ""
                user: login.text
                field: password
                held: dialog.held
                onProblem: text => dialog.problem = text
                onOpened: dialog.vault = dialog.sioul.bitwardenState()
            }
            Label {
                visible: dialog.sioul.formBusy
                Layout.fillWidth: true
                text: dialog.sioul.text("account-password-testing")
                wrapMode: Text.Wrap
                color: dialog.theme.muted
            }
            Label {
                objectName: "serversProblem"
                visible: dialog.problem !== ""
                Layout.fillWidth: true
                text: dialog.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.warm
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: dialog.sioul.text("account-servers-keep")
        mainEnabled: dialog.ready
        onAccepted: dialog.keep()
        onRejected: dialog.reject()
    }
}
