// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An account that signs in with a password can always be given it again
// (Accounts ▸ Your accounts, AccountsPage.qml's ServiceBlock), whatever its
// status says: none yet, synced, its password refused, the server out of
// reach, a wait asked. Found on 9 December 2026: a Yahoo account said its
// password was refused, and its card offered no Password…, the button
// living in the status row and only while the window remembered the refusal.
// Wanted (refused, or none kept here), the button is prominent and, at a
// provider that takes app passwords only (Yahoo's, Google's), names the app
// password and opens the provider's page beside it; refused while the inbox
// still syncs (the sending server refused), a line says so. Google's and
// Microsoft's sign-ins are offered their own "Sign in again", never a
// password. Made-up accounts; nothing asks a server. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 2400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string accounts: "[]"
        readonly property string found: ""
        readonly property string scouted: ""
        readonly property bool scouting: false
        readonly property bool formBusy: false
        readonly property string formError: ""
        property string status: ""
        property var asked: []
        // What was put on the clipboard.
        property var copied: []

        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
        // What the backend's `accounts_view` says now, when another process changed it ("" none).
        property string fresh: ""

        signal bitwardenAnswered(int ticket, string answer)
        signal bitwardenLocked
        signal keysChanged
        signal securityKeyChanged(string context, string state)
        signal accountAdded
        signal phoneAccountChosen(string name, string kind)
        signal accountPasswordDone(string id, string problem)

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function viewFlag(name) {
            return false
        }
        function googleBuiltIn() {
            return false
        }
        function phoneAccounts() {
            return false
        }
        function historyWeeks() {
            return 2
        }
        // As the backend's app_password_for: Yahoo's servers take app passwords only.
        function appPasswordFor(host) {
            if (host === "imap.mail.yahoo.com")
                return JSON.stringify({ guide: "ui-yahoo-app-password-guide", field: "ui-yahoo-app-password-field", url: "https://login.yahoo.com/account/security" })
            return "{}"
        }
        function bitwardenState() {
            return "missing"
        }
        function settings(view) {
            return "[]"
        }
        function accountsNow() {
            return mock.fresh
        }
        function setAccountPassword(id, password) {
            mock.asked = mock.asked.concat([id])
        }
    }

    AccountsPage {
        id: page

        anchors.fill: parent
        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "Relogin"
        when: windowShown

        // An account as `view::accounts` gives it.
        function account(id, host, auth, status, error, wanted) {
            return {
                id: id, kind: "imap", address: id + "@example.org", url: null,
                rows: [{ label: "account-row-server", value: host }],
                status: status, status_error: error, priority: "average",
                google: auth === "google", microsoft: auth === "microsoft", microsoft_personal: auth === "microsoft",
                at_microsoft: host === "outlook.office365.com",
                host: host, login: id + "@example.org",
                password_based: auth === "" && host !== "outlook.office365.com",
                password_wanted: wanted && auth === "" && host !== "outlook.office365.com",
                sign_in_refused: wanted,
                name: "", signature: "", enabled: true, identity: id + "@example.org", service: "mail", tint: 0, colour: -1
            }
        }
        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                walk(children[i], test, found)
            if (item.contentItem && item.contentItem !== item && children.indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, found)
            return found
        }
        function named(within, name) {
            return walk(within, i => i.objectName === name, [])
        }
        // The visible items of a name, the cards' order.
        function shown(name) {
            return named(page, name).filter(i => i.visible)
        }

        // Every status the card may say, the password wanted or not.
        readonly property var statuses: [
            ["", false],
            ["Synced at 14:05", false],
            ["sync-error-app-password-yahoo", true],
            ["sync-error-login", true],
            ["sync-error-network", true],
            ["sync-error-wait", false]
        ]

        function show(list) {
            mock.accounts = JSON.stringify(list)
            page.openSettings(false, "")
            wait(50)
        }

        function test_a_password_account_offers_its_password_in_every_status() {
            for (const [status, error] of statuses) {
                for (const wanted of [false, true]) {
                    show([account("yahoo", "imap.mail.yahoo.com", "", status, error, wanted), account("home", "imap.example.org", "", status, error, wanted)])
                    const buttons = shown("passwordButton")
                    compare(buttons.length, 2, "one each, " + status + (wanted ? ", wanted" : ""))
                    for (const button of buttons) {
                        verify(button.enabled)
                        compare(button.highlighted, wanted, "prominent when wanted: " + status)
                    }
                    // Yahoo's, wanted: its app password, and Yahoo's page beside it.
                    compare(buttons[0].text, wanted ? "account-app-password" : "account-password")
                    compare(buttons[1].text, "account-password")
                    compare(shown("appPasswordPage").length, wanted ? 1 : 0, "Yahoo's page alone, when wanted")
                    // Refused though its line says nothing wrong: a line says so.
                    compare(shown("passwordRefusedLine").length, wanted && !error ? 2 : 0, status)
                }
            }
        }

        // An account's address, its server and its status select and copy (CopyText.qml,
        // 12 December 2026): Copy gives the server alone, not its service's word.
        function test_an_account_s_address_and_server_copy() {
            mock.copied = []
            show([account("home", "imap.example.org", "", "sync-error-network", true, false)])
            const identity = shown("accountIdentity")[0]
            compare([identity.kind, identity.text], ["email", "home@example.org"])
            verify(identity.readOnly && identity.selectByMouse)
            const server = shown("accountServer")[0]
            compare(server.copied, "imap.example.org")
            server.copy(server.copied)
            const status = shown("accountStatus")[0]
            status.copy(status.copied)
            compare(mock.copied, ["imap.example.org", "sync-error-network"])
            compare(mock.status, "ui-copied")
        }

        // A password refused by another process (the command line, a phone's background
        // service) or a send: the card shows it once the page shows again, without waiting
        // for the window's next views (the review of 9 December 2026).
        function test_a_refusal_met_elsewhere_shows_when_the_page_shows() {
            mock.fresh = ""
            show([account("yahoo", "imap.mail.yahoo.com", "", "Synced at 14:05", false, false)])
            compare(shown("passwordButton").length, 1)
            verify(!shown("passwordButton")[0].highlighted)
            mock.fresh = JSON.stringify([account("yahoo", "imap.mail.yahoo.com", "", "Synced at 14:05", false, true)])
            page.visible = false
            page.visible = true
            tryVerify(() => shown("passwordButton").length === 1 && shown("passwordButton")[0].highlighted, 2000, "prominent once the page shows again")
            compare(shown("passwordRefusedLine").length, 1, "and said, its line saying nothing wrong")
            compare(shown("appPasswordPage").length, 1)
            mock.fresh = ""
        }

        function test_the_button_asks_the_password_of_its_account() {
            show([account("yahoo", "imap.mail.yahoo.com", "", "sync-error-login", true, true)])
            const button = shown("passwordButton")[0]
            button.clicked()
            // Made by the page's loader, shown over the window.
            const loader = walk(page, i => i instanceof Loader && i.item instanceof AccountPassword, [])[0]
            verify(loader !== undefined, "the password's dialog")
            const dialog = loader.item
            tryCompare(dialog, "opened", true, 2000)
            compare(dialog.account.id, "yahoo")
            verify(dialog.appPassword, "Yahoo's guide and page in it")
            dialog.close()
            tryCompare(dialog, "visible", false, 2000)
        }

        function test_google_and_microsoft_are_never_offered_a_password() {
            for (const [status, error] of statuses) {
                show([account("gmail", "imap.gmail.com", "google", status, error, true), account("outlook", "outlook.office365.com", "microsoft", status, error, true), account("old", "outlook.office365.com", "", status, error, true)])
                compare(shown("passwordButton").length, 0, status)
                // Their own sign-in, refused: offered again, whatever their line says now.
                const again = walk(page, i => typeof i.clicked === "function" && i.visible && (i.text === "ui-google-again" || i.text === "ui-microsoft-again" || i.text === "ui-microsoft-sign-in"), [])
                compare(again.length, 3, "Google's, Microsoft's, and Microsoft's for a password it refuses: " + status)
            }
        }
    }
}
