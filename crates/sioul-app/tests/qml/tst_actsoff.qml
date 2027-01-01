// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Acts whose answer the window waits for, made off the window's thread
// (ActsOff.qml, `actOff` answered by `actedOff`: a conflict answered, an
// overlap set aside, the spam card put away, a step brought back): each
// asked once with its arguments, nothing given before its answer, its answer
// parsed and given to its own `then` once, another token's answer ignored;
// a stand-in without `actOff` asked through the act's old door at once. Run
// by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 600

    QtObject {
        id: asynchronous

        signal actedOff(string token, string answer)
        property var asked: []
        property int doors: 0
        function actOff(token, act, json) {
            asynchronous.asked = asynchronous.asked.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
    }

    QtObject {
        id: synchronous

        property var doors: []
    }

    ActsOff {
        id: acts

        sioul: asynchronous
    }

    ActsOff {
        id: stood

        sioul: synchronous
    }

    Component {
        id: earlyOwner

        Item {
            id: owner

            property var given
            property QtObject acts: ActsOff {
                sioul: owner.given
            }
        }
    }

    TestCase {
        name: "ActsOff"
        when: windowShown

        // Made before its owner has its backend: nothing is listened to, and the log says nothing.
        function test_made_without_a_backend_it_says_nothing() {
            failOnWarning(/Unable to assign/)
            const early = createTemporaryObject(earlyOwner, root)
            verify(early !== null)
            compare(early.acts.heard.target, null)
            early.given = asynchronous
            compare(early.acts.heard.target, asynchronous)
        }

        function test_an_act_is_answered_off_the_window_s_thread() {
            asynchronous.asked = []
            let heard = []
            acts.act("conflict", { key: "a|b", answer: "move" }, () => { asynchronous.doors += 1; return "{}" }, answer => { heard = heard.concat([answer]) })
            acts.act("spam-card", { again: true }, () => { asynchronous.doors += 1; return "{}" }, null)
            compare(asynchronous.asked.length, 2, "each asked once")
            compare([asynchronous.asked[0].act, asynchronous.asked[0].args.key, asynchronous.asked[0].args.answer], ["conflict", "a|b", "move"])
            compare([asynchronous.asked[1].act, asynchronous.asked[1].args.again], ["spam-card", true])
            compare(heard.length, 0, "nothing before its answer")
            asynchronous.actedOff("off conflict 999 0", JSON.stringify({ problem: "another's", open: "" }))
            compare(heard.length, 0, "another token's answer ignored")
            asynchronous.actedOff(asynchronous.asked[1].token, JSON.stringify({ said: "" }))
            compare(heard.length, 0, "an act with no then: its answer taken, nothing given")
            asynchronous.actedOff(asynchronous.asked[0].token, JSON.stringify({ problem: "", open: "/cal/home/a.ics" }))
            compare(heard.length, 1, "given to its own then")
            compare(heard[0].open, "/cal/home/a.ics")
            asynchronous.actedOff(asynchronous.asked[0].token, JSON.stringify({ problem: "again", open: "" }))
            compare(heard.length, 1, "heard once")
            compare(asynchronous.doors, 0, "the old doors never called")
        }

        function test_a_stand_in_without_it_goes_through_its_old_door() {
            let heard = null
            stood.act("bring-back", { uid: "early" }, () => { synchronous.doors = synchronous.doors.concat(["early"]); return JSON.stringify({ error: "Gone." }) }, answer => { heard = answer })
            compare(synchronous.doors, ["early"], "at once")
            verify(heard !== null && heard.error === "Gone.", "its answer parsed")
            stood.act("spam-card", { again: false }, () => "", null)
        }
    }
}
