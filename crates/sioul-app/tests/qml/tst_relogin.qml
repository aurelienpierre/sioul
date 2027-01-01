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

        // A test's own, to hear what is asked; none: each act goes through its old door.
        property var actOff: undefined
        property string accounts: "[]"
        property string found: ""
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
        signal accountPasswordServer(string id, string named)
        signal accountServersDone(string id, string problem)
        // The servers asked for, as sent: [id, fields].
        property var servers: []
        function setAccountServers(id, fields) {
            mock.servers = mock.servers.concat([[id, JSON.parse(fields)]])
        }
        // What each OK confirmed (the servers its dialog named).
        property var confirmed: []

        // Words longer than a phone's line for the keys named (a test of narrow widths), else the key.
        property var long: ({})
        function text(key) {
            return mock.long[key] !== undefined ? mock.long[key] : key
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
        function setAccountPassword(id, password, confirmed) {
            mock.asked = mock.asked.concat([id])
            mock.confirmed = mock.confirmed.concat([confirmed])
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
                port: 993, security: "tls", smtp_host: "", smtp_port: 0, smtp_security: "tls",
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

        // Typed in the calendars' form while a mail server is looked for, and while the mail account
        // is added: the keyboard and the words stay there; the mail form alone is emptied.
        function test_what_is_typed_in_a_form_stays_in_it() {
            page.showTab(1)
            tryVerify(() => named(page, "davPassword").length === 1)
            page.lastForm = "mail"
            named(page, "mailAddress")[0].text = "camille@example.org"
            named(page, "davAddress")[0].text = "camille@example.net"
            const typed = named(page, "davPassword")[0]
            typed.forceActiveFocus()
            keyClick(Qt.Key_A)
            mock.found = JSON.stringify({ by: "", host: "imap.example.org", port: 993, security: "tls", login: "camille@example.org" })
            wait(20)
            keyClick(Qt.Key_B)
            compare(typed.text, "ab")
            mock.accountAdded()
            compare([named(page, "mailAddress")[0].text, named(page, "davAddress")[0].text, typed.text], ["", "camille@example.net", "ab"])
            page.lastForm = "dav"
            mock.accountAdded()
            compare([named(page, "davAddress")[0].text, typed.text], ["", ""])
            page.lastForm = "mail"
            mock.found = ""
            page.showTab(0)
        }

        // A passphrase typed for a key's file is never the next file's.
        function test_a_passphrase_is_its_own_file_s() {
            page.showTab(2)
            tryVerify(() => named(page, "keyPassphrase").length === 1)
            page.importing = "file:///one.asc"
            named(page, "keyPassphrase")[0].text = "made-up"
            page.importing = "file:///two.asc"
            compare(named(page, "keyPassphrase")[0].text, "")
            page.importing = ""
            page.showTab(0)
        }

        // An account's servers corrected in place (AccountServers.qml): offered to a mail account
        // with a password alone, filled with what it has; its password typed again before it can
        // be tried; a refusal said there, the fields kept; closed and emptied once kept.
        function test_an_account_s_servers_are_corrected() {
            mock.servers = []
            show([account("home", "imap.exmaple.org", "", "sync-error-network", true, false), account("gmail", "imap.gmail.com", "google", "", false, false)])
            compare(shown("serversButton").length, 1, "never for Google's own sign-in")
            shown("serversButton")[0].clicked()
            const dialog = walk(page, i => i instanceof Loader && i.item instanceof AccountServers, [])[0].item
            tryVerify(() => dialog.opened)
            const field = name => named(dialog.contentItem, name)[0]
            compare([field("serverHost").text, field("serverPort").text, field("serverLogin").text, field("sendingHost").text], ["imap.exmaple.org", "993", "home@example.org", ""])
            verify(!field("sendingPort").visible, "no sending server: nothing of it asked")
            field("serverHost").text = "imap.example.org"
            field("serverPort").text = "143"
            field("serverSecurity").currentIndex = 1
            dialog.keep()
            compare(mock.servers.length, 0, "not without its password")
            field("sendingHost").text = "smtp.example.org"
            verify(field("sendingPort").visible)
            field("serversPassword").text = "stand-in"
            dialog.keep()
            compare(mock.servers, [["home", { host: "imap.example.org", port: 143, security: "starttls", login: "home@example.org", password: "stand-in", smtp_host: "smtp.example.org", smtp_port: 0, smtp_security: "tls" }]])
            mock.accountServersDone("home", "another mailbox")
            compare([dialog.opened, field("serversProblem").text, field("serverHost").text], [true, "another mailbox", "imap.example.org"])
            mock.accountServersDone("home", "")
            tryVerify(() => !dialog.visible)
            compare(field("serversPassword").text, "", "nothing left of the password")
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

        // What the password would go to that it was never given for on this device: named
        // in the dialog, and only that is confirmed by its OK; a server named since the
        // dialog opened (by anyone) comes back named, and the next OK confirms it too.
        function test_the_dialog_names_where_the_password_goes_and_confirms_only_that() {
            const home = account("home", "imap.example.org", "", "", false, true)
            home.waiting = "imap.example.org, smtp.example.org"
            show([home])
            shown("passwordButton")[0].clicked()
            const dialog = walk(page, i => i instanceof Loader && i.item instanceof AccountPassword, [])[0].item
            tryCompare(dialog, "opened", true, 2000)
            const servers = named(dialog.contentItem, "passwordServers")[0]
            verify(servers.visible && servers.text.indexOf("smtp.example.org") >= 0, "named before it goes")
            mock.confirmed = []
            const field = walk(dialog.contentItem, i => i.echoMode === TextInput.Password, [])[0]
            field.text = "secret"
            dialog.keep()
            compare(mock.confirmed[0], "imap.example.org, smtp.example.org", "what the dialog named, alone")
            mock.accountPasswordServer("home", "smtp.elsewhere.example")
            verify(servers.text.indexOf("smtp.elsewhere.example") >= 0, "the server named since, said")
            dialog.keep()
            compare(mock.confirmed[1], "imap.example.org, smtp.example.org, smtp.elsewhere.example")
            mock.accountPasswordServer("other", "nowhere.example")
            verify(servers.text.indexOf("nowhere.example") < 0, "another account's word is not this one's")
            dialog.close()
            tryCompare(dialog, "visible", false, 2000)
        }

        // A server its settings name since its password was given (by anyone): the dialog
        // that asks the password again names it, from the account's line.
        function test_the_password_s_dialog_names_a_server_never_confirmed() {
            const line = "home: its settings now name another server, smtp.elsewhere.example, which its password was never given for, so nothing went there."
            show([account("home", "imap.example.org", "", line, true, true)])
            shown("passwordButton")[0].clicked()
            const dialog = walk(page, i => i instanceof Loader && i.item instanceof AccountPassword, [])[0].item
            tryCompare(dialog, "opened", true, 2000)
            const why = named(dialog.contentItem, "passwordWhy")[0]
            verify(why.visible && why.text.indexOf("smtp.elsewhere.example") >= 0, "the new server named")
            dialog.close()
            tryCompare(dialog, "visible", false, 2000)
            // Synced, nothing wanted: no such line.
            show([account("home", "imap.example.org", "", "Synced at 14:05", false, false)])
            dialog.ask(page.accounts[0])
            tryCompare(dialog, "opened", true, 2000)
            verify(!named(dialog.contentItem, "passwordWhy")[0].visible, "no line when nothing is wrong")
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

        // A phone's width, 412 points (the real profile's tour of 25 December 2026, Accounts cut at
        // 420 to 461 points): a button or a heading whose words are longer than the line wraps or is
        // cut short, never lays its card or panel wider than the screen. Each tab: your accounts (the
        // history's words, an account's « What did not reach its server… »), adding one (its panels'
        // headings, « Server address… »), encryption (a key's two buttons, « Make a key for… »).
        // Mail signed with a certificate (S/MIME): each kept one folded under its holder, forgotten
        // by its button; the page reads the list again by `keysChanged`.
        function test_the_certificates_kept_are_listed() {
            page.showTab(2)
            page.keys = { keys: [], without_key: [], certificates: [
                { fingerprint: "AA11", holder: "Sample Firm <office@example.org>", lines: ["smime-issuer Sample Authority"], kept: true }
            ] }
            const cards = named(page, "smimeCertificate")
            compare(cards.length, 1)
            compare(cards[0].title, "Sample Firm <office@example.org>")
            cards[0].open = true
            wait(50)
            compare(named(cards[0], "certificateForget").length, 1)
            compare(named(page, "smimeImport").length, 1)
            page.keys = { keys: [], without_key: [] }
            compare(named(page, "smimeCertificate").length, 0)
        }

        // A file with a key (.p12): its password is asked once Sioul says so, sent with the file
        // and not kept in the field; a wrong one is said and asked again.
        function test_a_certificate_s_file_asks_its_password() {
            page.showTab(2)
            wait(50)
            const field = named(page, "smimePassword")[0]
            compare(named(page, "smimeImportNow").length, 1)
            page.importCertificate("file:///tmp/mine.p12", "")
            compare(page.smimeAsking, "", "nothing asked for a file without a key")
            page.smimeAsking = "file:///tmp/mine.p12"
            field.text = "porte bleue"
            named(page, "smimeImportNow")[0].clicked()
            compare(field.text, "")
            compare(page.smimeAsking, "")
        }

        // A file of an authority alone: asked first, recognised only by its button.
        function test_an_authority_is_recognised_once_asked() {
            page.showTab(2)
            wait(50)
            const button = named(page, "smimeRecognise")[0]
            verify(!button.visible)
            page.smimeAuthorities = { url: "file:///tmp/root.pem", names: "Unknown Root" }
            verify(button.visible && page.keepMade)
            button.clicked()
            verify(!button.visible)
            compare(page.smimeAuthorities.url, "")
        }

        // One that may be someone's own: kept for their address alone, or recognised, each by its button.
        function test_a_certificate_made_by_its_holder_has_two_answers() {
            page.showTab(2)
            wait(50)
            const keep = named(page, "smimeKeepOwn")[0]
            const recognise = named(page, "smimeRecognise")[0]
            page.smimeAuthorities = { url: "file:///tmp/root.pem", names: "Unknown Root", own: "" }
            verify(!keep.visible && recognise.visible)
            page.smimeAuthorities = { url: "file:///tmp/lou.pem", names: "Lou", own: "Lou made this certificate" }
            verify(keep.visible && recognise.visible)
            const asked = []
            mock.actOff = (token, name, args) => asked.push(name + " " + JSON.parse(args).url + " " + JSON.parse(args).answer)
            keep.clicked()
            page.smimeReading = false
            page.smimeAuthorities = { url: "file:///tmp/lou.pem", names: "Lou", own: "Lou made this certificate" }
            recognise.clicked()
            page.smimeReading = false
            mock.actOff = undefined
            compare(asked, ["smime-import file:///tmp/lou.pem own", "smime-import file:///tmp/lou.pem authority"])
            compare(page.smimeAuthorities.url, "")
        }

        function test_a_phone_s_width_keeps_every_card_within_it() {
            const long = "Des mots bien plus longs que la ligne d'un téléphone, pour voir"
            mock.long = { "ui-history": long, "refused-open-log": long, "ui-add-google": long, "ui-add-dav": long, "ui-dav-server": long, "ui-add-account": long,
                          "ui-encryption": long, "ui-export-key": long, "ui-save-revocation": long, "ui-make-key": long }
            root.width = 412
            try {
                const calendars = Object.assign(account("home", "dav.example.org", "", "Synced at 14:05", false, false), { kind: "dav", service: "calendars" })
                show([account("yahoo", "imap.mail.yahoo.com", "", "Synced at 14:05", false, false), calendars])
                page.refusedCounts = { home: 2 }
                page.keys = { keys: [{ own: true, names: ["home@example.org"], fingerprint: "0123456789ABCDEF0123456789ABCDEF01234567", expires: "", revocation: true }], without_key: ["a.very.long.address.for.a.phone@example.org"] }
                const out = []
                // A row that scrolls sideways (the tabs') may hold more than the screen.
                const sideways = item => item.contentWidth !== undefined && item.contentX !== undefined && item.clip && item.contentWidth > item.width + 1
                const look = (item, tab) => {
                    if (!item || item.visible === false || sideways(item))
                        return
                    if (item.width > 0 && item.height > 0 && item.mapToItem(root, item.width, 0).x > root.width + 1)
                        out.push(tab + ": " + String(item).split("(")[0] + (item.objectName ? " " + item.objectName : "") + " « " + String(item.text || "").slice(0, 30) + " » ends at " + Math.round(item.mapToItem(root, item.width, 0).x))
                    for (const kid of item.children || [])
                        look(kid, tab)
                    if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                        look(item.contentItem, tab)
                }
                verify(shown("accountRefusedOpen").length === 1, "an account's line of what did not reach its server")
                for (const tab of [0, 1, 2]) {
                    page.showTab(tab)
                    page.davServerShown = true
                    waitForRendering(page)
                    wait(50)
                    look(page, "tab " + tab)
                }
                verify(named(page, "ownKeyActs").length === 1, "a key's buttons")
                compare(out.slice(0, 8).join("; "), "", out.length + " parts past the phone's 412 points")
            } finally {
                mock.long = {}
                root.width = 900
                page.refusedCounts = {}
                page.keys = { keys: [], without_key: [] }
            }
        }
    }
}
