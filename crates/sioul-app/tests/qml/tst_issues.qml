// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Problems (IssuesTab.qml, IssueText.qml; docs/issues.md) on a
// stand-in for Sioul, at a computer's and a phone's width: each device's list,
// a line for each problem; pressed, its every field in plain text, copied as
// it is shown; a report shown whole before it is copied; who else reads the
// page, with the door to change it; an empty list says so; nothing passes the
// edge. Made-up accounts. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1344
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var asks: []
        property string copied: ""
        property bool nothing: false
        property bool unsaid: false

        signal answered(string key, string answer)

        function text(key) {
            return key
        }
        function copyText(text) {
            mock.copied = text
            return true
        }
        function ask(kind, args) {
            mock.asks = mock.asks.concat([{ kind: kind, args: args }])
            if (kind === "issues-report")
                return "A report without a name"
            if (kind === "connections")
                return JSON.stringify([
                    { title: "Weather  ·  api.example.org", error: "", carries: "The place chosen.", line: "07:06  ·  GET  ·  0.3 s" },
                    { title: "Weather  ·  api.example.org", error: "It answered 503.", carries: "The place chosen.", line: "07:05  ·  GET  ·  0.3 s" }
                ])
            const asked = JSON.parse(args)
            const line = { id: "0123456789ab", open: true, says: "home: the server refused the password (" + "Invalid credentials ".repeat(8) + ")", line: "home  ·  since 2026-12-30 07:05, 3 times", text: "home: the server refused the password\n  Server: imap.example.org:993\n  Signs in as: jeanne@example.org" }
            const settled = { id: "ba9876543210", open: false, says: "cloud: no answer", line: "settled 2026-12-29 10:00", text: "cloud: no answer" }
            const lists = [
                { device: "here", head: "desk, Sioul 0.8.0", unsaid: mock.unsaid, issues: mock.nothing ? [] : asked.closed ? [line, settled] : [line] },
                { device: "ph", head: "phone, Sioul 0.8.0 (heard 2026-12-30 07:00)", issues: [] }
            ]
            return JSON.stringify({ agents: true, devices: [{ id: "here", name: "desk" }, { id: "ph", name: "phone" }], lists: lists.filter(l => asked.device === "" || asked.device === l.device) })
        }
        function askSaid(kind, args) {
            return mock.ask(kind, args)
        }
    }

    Component {
        id: made

        IssuesTab {
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "IssuesTab"
        when: windowShown

        function all(item, name) {
            let found = []
            for (const child of item.children || []) {
                if (child.objectName === name && child.visible)
                    found.push(child)
                found = found.concat(all(child, name))
            }
            return found
        }

        // The tab at this width, laid out.
        function shownAt(width) {
            const tab = createTemporaryObject(made, root, { width: width })
            waitForRendering(tab)
            wait(50)
            return tab
        }

        function init() {
            mock.asks = []
            mock.copied = ""
            mock.nothing = false
            mock.unsaid = false
        }

        function test_each_device_s_list_and_a_problem_s_text() {
            const tab = shownAt(900)
            tryVerify(() => all(tab, "issuesHead").length === 2)
            compare(all(tab, "issueLine").length, 1)
            compare(all(tab, "issuesNone").length, 1, "the phone has none")
            mouseClick(all(tab, "issueLine")[0])
            tryVerify(() => tab.card.opened)
            verify(tab.card.text.indexOf("imap.example.org:993") > 0)
            const copy = findChild(tab.card.footer, "issueTextCopy") || findChild(tab.card, "issueTextCopy")
            verify(copy !== null)
            copy.clicked()
            compare(mock.copied, tab.card.text, "copied as shown")
            tab.card.close()
        }

        // A list that could not be read, or that is not said, is no empty one.
        function test_a_list_not_known_is_not_said_empty() {
            mock.nothing = true
            mock.unsaid = true
            const tab = shownAt(900)
            tryVerify(() => all(tab, "issuesHead").length === 2)
            compare(all(tab, "issuesNone").length, 1, "the phone's alone")
        }

        function test_the_settled_ones_and_one_device() {
            const tab = shownAt(900)
            tryVerify(() => all(tab, "issueLine").length === 1)
            mouseClick(all(tab, "issuesClosed")[0])
            tryVerify(() => all(tab, "issueLine").length === 2)
            tab.device = "ph"
            tab.read()
            tryVerify(() => all(tab, "issuesHead").length === 1)
        }

        function test_a_report_is_shown_before_it_is_copied() {
            const tab = shownAt(900)
            compare(mock.asks.filter(a => a.kind === "issues-report").length, 0, "made only when asked")
            mouseClick(all(tab, "issuesReport")[0])
            tryVerify(() => tab.card.opened)
            compare(tab.card.text, "A report without a name")
            compare(mock.copied, "")
            tab.card.close()
            tryVerify(() => !tab.card.visible)
            mouseClick(all(tab, "issuesReport")[0])
            tryVerify(() => tab.card.opened, 5000, "a second time, though it did not change")
            tab.card.close()
        }

        function test_who_reads_it_and_the_door_to_change_it() {
            const tab = shownAt(900)
            tryVerify(() => all(tab, "issuesAgents").length === 1)
            compare(all(tab, "issuesAgents")[0].text, "issues-agents-read")
            let asked = 0
            tab.agentsAsked.connect(() => asked++)
            mouseClick(all(tab, "issuesAgentsWhere")[0])
            compare(asked, 1)
        }

        // The last connections, reached where the problems are too.
        function test_the_last_connections_open_from_here() {
            const tab = shownAt(380)
            mouseClick(all(tab, "issuesConnections")[0])
            tryVerify(() => tab.connections.opened)
            tryVerify(() => all(tab.connections.contentItem, "connectionRow").length === 2)
            tab.connections.close()
            tryVerify(() => !tab.connections.visible)
        }

        function test_nothing_passes_a_phone_s_edge() {
            const tab = shownAt(380)
            tryVerify(() => all(tab, "issueLine").length === 1)
            waitForRendering(tab)
            for (const name of ["issueLine", "issuesHead", "issuesReport", "issuesConnections", "issuesClosed", "issuesDevice", "issuesAgents", "issuesAgentsWhere"]) {
                for (const item of all(tab, name)) {
                    const right = item.mapToItem(tab, item.width, 0).x
                    verify(right <= tab.width + 0.5, name + " ends at " + right)
                }
            }
        }
    }
}
