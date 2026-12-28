// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Sharing's acts that wait for the exchange running, asked off the
// window's thread (ShareActs.qml, I/O audit #10): each act asked once with its
// arguments, its answer given to its own `then` alone, another token's answer
// ignored, an answer heard once; a refusal said once, in its host's line while
// it is on screen, else in the status line (R97-13); a stand-in without
// `shareAct` asked through its old door at once. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 600

    QtObject {
        id: asynchronous

        signal shareActed(string token, string problem)
        property var asked: []
        property int doors: 0
        // The answers a host on screen heard (`shareHeard`): Rust says those nowhere else.
        property var heard: []
        function shareHeard(token) {
            asynchronous.heard = asynchronous.heard.concat([token])
        }
        function shareAct(token, act, json) {
            asynchronous.asked = asynchronous.asked.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        function setSharePart(part, on) {
            asynchronous.doors += 1
            return ""
        }
    }

    QtObject {
        id: synchronous

        property var doors: []
        function setSharePart(part, on) {
            synchronous.doors = synchronous.doors.concat([part + " " + on])
            return "share-part-refused"
        }
    }

    ShareActs {
        id: acts

        sioul: asynchronous
    }

    ShareActs {
        id: stood

        sioul: synchronous
    }

    TestCase {
        name: "ShareActs"
        when: windowShown

        function test_an_act_waits_for_its_own_answer_off_the_window_s_thread() {
            asynchronous.asked = []
            asynchronous.doors = 0
            let heard = []
            acts.act("part", { part: "notes", on: true }, () => asynchronous.setSharePart("notes", true), problem => heard = heard.concat(["notes:" + problem]))
            acts.act("gone", { store: "files/notes/" }, () => "", problem => heard = heard.concat(["gone:" + problem]))
            compare(asynchronous.asked.length, 2, "both asked, in their order")
            compare([asynchronous.asked[0].act, asynchronous.asked[0].args.part, asynchronous.asked[0].args.on], ["part", "notes", true])
            compare([asynchronous.asked[1].act, asynchronous.asked[1].args.store], ["gone", "files/notes/"])
            compare(heard, [], "nothing before an answer")
            // Its control waits: what waits, on what, and what it asked (review 97 R97-3).
            compare(acts.pending, 2)
            verify(acts.busy("part", "notes") && acts.busy("gone") && !acts.busy("part", "papers") && !acts.busy("stop"))
            compare(acts.asked("part", "notes").on, true)
            compare(acts.asked("part", "papers"), null)
            asynchronous.shareActed("another token", "elsewhere")
            compare(heard, [], "another asker's answer")
            asynchronous.shareActed(asynchronous.asked[1].token, "")
            asynchronous.shareActed(asynchronous.asked[0].token, "share-part-refused")
            compare(heard, ["gone:", "notes:share-part-refused"], "each answer to its own act")
            compare(acts.pending, 0)
            verify(!acts.busy("part", "notes"), "answered: its control free again")
            asynchronous.shareActed(asynchronous.asked[0].token, "again")
            compare(heard.length, 2, "an answer heard once")
            compare(asynchronous.doors, 0, "the old door never called")
        }

        // Review 97 R97-13 and review 100 R100-1: a host that says a refusal under its own
        // control while on screen (`hears`: the Porch's withheld card) hears its answer
        // (`shareHeard`, before its own line says it), so the status line says nothing; a host
        // that does not (`hears` false, every other one) leaves it to the status line; another
        // asker's answer is never heard here.
        function test_a_refusal_is_said_once_where_it_is_seen() {
            asynchronous.asked = []
            asynchronous.heard = []
            let said = []
            compare(acts.hears, false, "by default, the status line")
            acts.hears = true
            acts.act("part", { part: "notes", on: true }, () => "", problem => said = said.concat([[problem, asynchronous.heard.length]]))
            asynchronous.shareActed("another token", "elsewhere")
            compare(asynchronous.heard, [], "another asker's answer: not heard here")
            asynchronous.shareActed(asynchronous.asked[0].token, "share-part-refused")
            compare(asynchronous.heard, [asynchronous.asked[0].token], "on screen: heard, the status line says nothing")
            compare(said, [["share-part-refused", 1]], "heard before its own line says it")
            acts.hears = false
            acts.act("stop", {}, () => "", problem => said = said.concat([[problem, asynchronous.heard.length]]))
            asynchronous.shareActed(asynchronous.asked[1].token, "share-stop-refused")
            compare(asynchronous.heard.length, 1, "not heard: the status line says it")
            compare(said[1], ["share-stop-refused", 1], "its then told all the same")
        }

        function test_a_stand_in_without_it_is_asked_through_its_door() {
            synchronous.doors = []
            let heard = ""
            stood.act("part", { part: "papers", on: false }, () => synchronous.setSharePart("papers", false), problem => heard = problem)
            compare(synchronous.doors, ["papers false"])
            compare(heard, "share-part-refused")
        }
    }
}
