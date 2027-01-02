// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one door of every link (ThingOpener.qml), on stand-ins for the window and for Sioul:
// each kind of thing a tie can name opens in its own view, named by its address alone as by
// its key; what is gone is said; the web goes to the browser, and nothing else does. That
// every kind of `chain::KINDS` has its route is tests/links_open.rs. Run by tools/qml-test.sh.

pragma ComponentBehavior: Bound

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 200
    height: 200

    QtObject {
        id: mock

        property string status: ""
        // What `linkTarget` finds, by address; null for what it cannot read.
        property var targets: ({})

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        // The lists are not read yet, the first `unread` times it is asked.
        property int unread: 0
        function linkTarget(source, uri) {
            if (mock.unread > 0) {
                mock.unread -= 1
                return "null"
            }
            return JSON.stringify(mock.targets[uri] || null)
        }
        function movedFile(url) {
            return url === "file:///old/scan.pdf" ? "file:///new/scan.pdf" : ""
        }
    }

    // The window: each of its doors writes down what it was given.
    QtObject {
        id: stand

        property var did: []
        property int page: -1
        property bool dated: false
        property int left: 0
        property QtObject cardHost: QtObject {
            function leave() {
                stand.left += 1
            }
            function eventTime(key) {
                const cut = String(key).split("@")
                return { key: cut[0], start: Number(cut[1] || 0) }
            }
        }

        function say(...words) {
            stand.did = stand.did.concat([words.join(" ")])
        }
        function openCard(ref, fromCard) {
            stand.say("card", ref.kind, ref.owner || ref.srcKey || ref.itemId, ref.srcStart || "", fromCard === true ? "kept" : "")
        }
        function openDated(it) {
            return stand.dated
        }
        property var leaves: []
        function linkLeaves(title) { stand.leaves = stand.leaves.concat([title]) }
        function openText(address) { stand.say("text", address) }
        function openMailThing(it) { stand.say("mail", it.uri, it.key) }
        function openDraft(id) { stand.say("draft", id) }
        function openNote(path, anchor) { stand.say("note", path, anchor) }
        function openContact(key) { stand.say("contact", key) }
        function openPerson(id) { stand.say("person", id) }
        function openMovement(address) { stand.say("movement", address) }
        function openPage(kind, key) { stand.say("page", kind, key) }
        function openLetter(id) { stand.say("letter", id) }
        function openInvoice(id) { stand.say("invoice", id) }
        function openProject(id) { stand.say("project", id) }
        function openClientPart(address) { stand.say("client", address) }
        function openSite(id) { stand.say("site", id) }
        function openBookmark(id) { stand.say("bookmark", id) }
        function openFile(url) { stand.say("file", url) }
        function writeTo(address) { stand.say("write", address) }
        function askDose(key) { stand.say("dose", key) }
        function showParameters(key) { stand.say("settings", key) }
        function openMailSetting(key) { stand.say("mail-settings", key) }
    }

    ThingOpener {
        id: opener

        window: stand
        sioul: mock
        outside: url => {
            stand.say("outside", url)
            return url !== "https://refused.example.org/"
        }
    }

    TestCase {
        name: "ThingOpener"

        function init() {
            mock.status = ""
            mock.unread = 0
            stand.did = []
            stand.page = -1
            stand.dated = false
            stand.left = 0
            stand.leaves = []
            mock.targets = {
                "sioul:task/t%201": { kind: "task", uri: "sioul:task/t%201", key: "/t.ics", title: "Form", found: true },
                "sioul:event/e1": { kind: "event", uri: "sioul:event/e1", key: "/e.ics", title: "Dentist", found: true },
                "sioul:event/was-a-task": { kind: "task", uri: "sioul:task/was-a-task", key: "/w.ics", title: "", found: true },
                "sioul:contact/c1": { kind: "contact", uri: "sioul:contact/c1", key: "/c.vcf", title: "Noa Linden", found: true },
                "sioul:draft/d1": { kind: "draft", uri: "sioul:draft/d1", key: "d1", title: "", found: true },
                "sioul:project/p1": { kind: "project", uri: "sioul:project/p1", key: "p1", title: "", found: true },
                "sioul:site/s1": { kind: "site", uri: "sioul:site/s1", key: "s1", title: "", found: true },
                "sioul:budget/home": { kind: "budget", uri: "sioul:budget/home", key: "sioul:budget/home", title: "Home", found: true },
                "sioul:budget/gone": { kind: "budget", uri: "sioul:budget/gone", key: "", title: "gone", found: false },
                "sioul:task/gone": { kind: "task", uri: "sioul:task/gone", key: "", title: "", found: false },
                "sioul:project/gone": { kind: "project", uri: "sioul:project/gone", key: "", title: "Move house", found: false }
            }
        }

        // An address alone, as a note or a notice writes it: its thing, in its own view.
        function test_each_address_opens_its_thing_data() {
            return [
                { uri: "sioul:task/t%201", did: "card task t 1  " },
                { uri: "sioul:event/e1", did: "card event /e.ics  " },
                { uri: "sioul:event/was-a-task", did: "card task was-a-task  " },
                { uri: "mid:a@example.org", did: "mail mid:a@example.org " },
                { uri: "sioul:mail/acc/0f", did: "mail sioul:mail/acc/0f " },
                { uri: "sioul:draft/d1", did: "draft d1" },
                { uri: "sioul:note/House/Boiler%23.md#Last%20visit", did: "note House/Boiler#.md Last visit" },
                { uri: "sioul:contact/c1", did: "contact /c.vcf" },
                { uri: "sioul:person/noa", did: "person noa" },
                { uri: "sioul:budget/home", did: "page budget home" },
                { uri: "sioul:budget/home/3", did: "page budget home" },
                // A notice of the money: what follows "#" is no budget.
                { uri: "sioul:budget/#missed:Water%20bill:2027-01-13", did: "page budget " },
                { uri: "sioul:project/p1", did: "project p1" },
                { uri: "sioul:paper/p%2F1", did: "card paper p/1  " },
                { uri: "sioul:contract/k1", did: "page contract k1" },
                { uri: "sioul:letter/l1", did: "letter l1" },
                { uri: "sioul:invoice/2027-1", did: "invoice 2027-1" },
                { uri: "sioul:external-invoice/shop/9", did: "invoice sioul:external-invoice/shop/9" },
                { uri: "sioul:filed-invoice/9", did: "invoice sioul:filed-invoice/9" },
                { uri: "sioul:movement/bank/1", did: "movement sioul:movement/bank/1" },
                { uri: "sioul:client/acme/record/1", did: "client sioul:client/acme/record/1" },
                { uri: "sioul:site/s1", did: "site s1" },
                { uri: "sioul:call/phone/7", did: "card call sioul:call/phone/7  " },
                { uri: "sioul:bookmark/b%201", did: "bookmark b 1" },
                { uri: "sioul:supply/s1", did: "card supply s1  " },
                { uri: "sioul:text/ab12", did: "text sioul:text/ab12" },
                { uri: "https://example.org/a", did: "outside https://example.org/a" },
                { uri: "file:///old/scan.pdf", did: "file file:///new/scan.pdf" },
                { uri: "file:///home/a.pdf", did: "file file:///home/a.pdf" }
            ].map(row => Object.assign({ tag: row.uri }, row))
        }
        function test_each_address_opens_its_thing(data) {
            opener.open({ uri: data.uri, kind: "", key: "", title: "" })
            compare(stand.did, [data.did])
            compare(mock.status, "")
            // The same with nothing but the address, and with a kind nobody knows.
            stand.did = []
            opener.open({ uri: data.uri })
            opener.open({ uri: data.uri, kind: "unheard-of" })
            compare(stand.did, [data.did, data.did])
        }

        // A place left is kept for Back, with what it is left for; the browser leaves none.
        function test_a_place_left_is_kept() {
            opener.open({ uri: "https://example.org/a" })
            opener.open({ kind: "dose", key: "k" })
            compare(stand.leaves, [])
            opener.open({ uri: "sioul:contact/c1" })
            opener.open({ uri: "sioul:paper/p" })
            compare(stand.leaves, ["Noa Linden", ""])
        }

        // From a card, a card keeps the one it came from; an event's own time as its row gave it.
        function test_a_row_s_key_and_time_are_used() {
            opener.open({ kind: "event", uri: "sioul:event/e1", key: "/e.ics@42", title: "" }, true)
            opener.open({ kind: "event", uri: "", key: "/e.ics", start: 7 })
            opener.open({ kind: "contact", uri: "", key: "/c.vcf" })
            opener.open({ kind: "web", uri: "", key: "https://example.org/" })
            compare(stand.did, ["card event /e.ics 42 kept", "card event /e.ics 7 ", "contact /c.vcf", "outside https://example.org/"])
        }

        // A paper with a dated card: that card, not its page.
        function test_a_dated_card_first() {
            stand.dated = true
            for (const uri of ["sioul:paper/p", "sioul:contract/p", "sioul:letter/p", "sioul:invoice/p", "sioul:budget/home/3"])
                opener.open({ uri: uri })
            compare(stand.did, [])
            stand.dated = false
            opener.open({ uri: "sioul:letter/l1", datedGone: true })
            compare(stand.did, ["letter l1"])
            compare(mock.status, "link-letter-not-here")
        }

        function test_what_is_gone_is_said() {
            opener.open({ uri: "sioul:budget/gone" })
            compare(mock.status, "link-gone")
            opener.open({ uri: "sioul:project/gone" })
            compare(mock.status, "link-gone-named Move house")
            opener.open({ uri: "sioul:note/Gone.md", kind: "note", key: "", title: "Gone", found: false })
            compare(mock.status, "link-gone-named Gone")
            compare(stand.did, [])
            mock.status = ""
            opener.open({})
            opener.open(null)
            compare(mock.status, "link-gone")
            compare(stand.left, 0, "the card stays open under what is said")
            compare(stand.leaves, [], "no step for Back")
            // A kind whose own view says it is gone.
            opener.open({ uri: "sioul:text/ab12", found: false })
            compare(stand.did, ["text sioul:text/ab12"])
        }

        // A task opens by its UID whatever the lists read say: its reminder tapped while Sioul
        // starts, before they are. Its card says what is not here.
        function test_a_task_waits_for_no_list() {
            mock.unread = 100
            opener.open({ kind: "task", uri: "sioul:task/t%201", key: "" })
            opener.open({ kind: "task", uri: "sioul:task/gone", key: "" })
            compare(stand.did, ["card task t 1  ", "card task gone  "])
            mock.unread = 0
            opener.open({ uri: "sioul:task/gone" })
            compare(stand.did.length, 3)
            compare(mock.status, "")
        }

        // Another thing named before the lists are read opens once they are; the last asked alone.
        function test_before_the_lists_are_read() {
            mock.unread = 3
            opener.open({ uri: "sioul:project/p1" })
            opener.open({ uri: "sioul:contact/c1" })
            compare(stand.did, [])
            compare(mock.status, "", "not said gone")
            tryVerify(() => stand.did.length > 0, 3000)
            wait(700)
            compare(stand.did, ["contact /c.vcf"])
            mock.unread = 1
            opener.open({ uri: "sioul:project/gone" })
            tryCompare(mock, "status", "link-gone-named Move house", 3000)
        }

        // A person named by words alone on a shared task: no address, nothing said.
        function test_a_name_opens_nothing() {
            opener.open({ kind: "other", uri: "name:Noa%20Linden", key: "" })
            compare(stand.did, [])
            compare(mock.status, "")
        }

        function test_web_address_data() {
            return [
                { tag: "whole", words: "https://example.org/a", is: "https://example.org/a" },
                { tag: "bare", words: " example.org ", is: "https://example.org" },
                { tag: "port", words: "www.example.org:8080/a", is: "https://www.example.org:8080/a" },
                { tag: "question", words: "www.example.org?x=1", is: "https://www.example.org?x=1" },
                { tag: "heading", words: "www.example.org#a", is: "https://www.example.org#a" },
                { tag: "other letters", words: "www.пример.рф", is: "https://www.пример.рф" },
                { tag: "e-mail", words: "a@example.org", is: "" },
                { tag: "words", words: "ask at the desk", is: "" },
                { tag: "number", words: "01.99.00.12.34", is: "" },
                { tag: "script", words: "javascript:alert(1)", is: "" }
            ]
        }
        function test_web_address(data) {
            compare(opener.webAddress(data.words), data.is)
        }

        // Sioul's own questions open by their kind, never by an address written in a note.
        function test_an_address_opens_no_question() {
            for (const word of ["dose", "need", "review", "storage-move", "settings", "constructor", "toString"])
                opener.open({ uri: "sioul:" + word + "/x", kind: "" })
            compare(stand.did, [])
            verify(mock.status.startsWith("link-not-openable"), mock.status)
            opener.open({ kind: "dose", key: "k" })
            opener.open({ kind: "settings:attention.pause" })
            opener.open({ kind: "mail-settings:mail.filter" })
            compare(stand.did, ["dose k", "settings attention.pause", "mail-settings mail.filter"])
        }

        function test_outside_data() {
            return [
                { tag: "web", url: "HTTPS://example.org/", did: ["outside HTTPS://example.org/"], said: "" },
                { tag: "no scheme", url: "www.example.org/a", did: ["outside https://www.example.org/a"], said: "" },
                { tag: "phone", url: "tel:+33199001234", did: ["outside tel:+33199001234"], said: "" },
                { tag: "address", url: "mailto:a%40example.org?body=x", did: ["write a@example.org"], said: "" },
                { tag: "refused", url: "https://refused.example.org/", did: ["outside https://refused.example.org/"], said: "link-not-opened https://refused.example.org/" },
                { tag: "another computer", url: "file://server/share/a.pdf", did: [], said: "link-not-openable file://server/share/a.pdf" },
                { tag: "another computer, four slashes", url: "file:////server/share/a.pdf", did: [], said: "link-not-openable file:////server/share/a.pdf" },
                { tag: "another computer, backslashes", url: "file:\\\\server\\a.pdf", did: [], said: "link-not-openable file:\\\\server\\a.pdf" },
                { tag: "another computer, encoded", url: "file:%2F%2Fserver/share/a.pdf", did: [], said: "link-not-openable file:%2F%2Fserver/share/a.pdf" },
                { tag: "another computer, half encoded", url: "file:///%2fserver/share/a.pdf", did: [], said: "link-not-openable file:///%2fserver/share/a.pdf" },
                { tag: "a drive", url: "file:///C:/a.pdf", did: ["file file:///C:/a.pdf"], said: "" },
                { tag: "a script", url: "javascript:alert(1)", did: [], said: "link-not-openable javascript:alert(1)" },
                { tag: "another program", url: "smb://server/a", did: [], said: "link-not-openable smb://server/a" },
                { tag: "nothing", url: "  ", did: [], said: "link-gone" }
            ]
        }
        function test_outside(data) {
            opener.openOutside(data.url)
            compare(stand.did, data.did)
            compare(mock.status, data.said)
        }
    }
}
