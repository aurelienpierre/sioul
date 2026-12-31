// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Porch's calls' acts made off the window's thread (CallsSection.qml,
// `callsAct` answered by `callsActed`): each asked once with its arguments,
// nothing said before its answer, its answer said once and given to its own
// `then`, another token's answer ignored; a voicemail played only once its
// sound is written out; a number blocked, the list read again after it; a
// stand-in without `callsAct` asked through its old door at once. Run by
// tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 600

    Theme {
        id: testTheme
    }

    QtObject {
        id: asynchronous

        signal callsActed(string token, string answer)
        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal porchChanged()
        property string status: ""
        property var asked: []
        property int views: 0
        property int doors: 0
        function callsAct(token, verb, json) {
            asynchronous.asked = asynchronous.asked.concat([{ token: token, verb: verb, args: JSON.parse(json) }])
        }
        property var offices: []
        function hoursAct(token, act, json) {
            asynchronous.offices = asynchronous.offices.concat([[token, act, JSON.parse(json).key]])
        }
        function callsAction(verb, json) {
            asynchronous.doors += 1
            return "{}"
        }
        function ask(kind, args) {
            asynchronous.views += 1
            return ""
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key
        }
    }

    QtObject {
        id: synchronous

        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal porchChanged()
        property string status: ""
        property var doors: []
        function callsAction(verb, json) {
            synchronous.doors = synchronous.doors.concat([verb])
            return JSON.stringify({ said: "calls-blocked-said", url: "", shared: true })
        }
        function ask(kind, args) {
            return ""
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key
        }
    }

    QtObject {
        id: windowStandIn

        property var now: new Date(2026, 11, 28, 10, 0)
    }

    QtObject {
        id: porchStandIn

        property bool narrowRows: true
        function newOnes(lines) {
            return lines
        }
        function keepPlace(change) {
            change()
        }
        function say(verb, line) {
        }
    }

    CallsSection {
        id: section

        sioul: asynchronous
        theme: testTheme
        window: windowStandIn
        porch: porchStandIn
    }

    CallsSection {
        id: stood

        sioul: synchronous
        theme: testTheme
        window: windowStandIn
        porch: porchStandIn
    }

    TestCase {
        name: "CallsActs"
        when: windowShown

        function init() {
            asynchronous.asked = []
            asynchronous.status = ""
            asynchronous.doors = 0
            section.playing = ""
            section.playingUrl = ""
        }

        function test_an_act_is_answered_off_the_window_s_thread() {
            let heard = []
            section.act("block", { number: "+33199001234" }, answer => { heard = heard.concat([answer]) })
            compare(asynchronous.asked.length, 1, "asked once")
            compare([asynchronous.asked[0].verb, asynchronous.asked[0].args.number], ["block", "+33199001234"])
            compare(heard.length, 0, "nothing before its answer")
            compare(asynchronous.status, "", "nothing said before its answer")
            asynchronous.callsActed("calls-999", JSON.stringify({ said: "another's", url: "", shared: false }))
            compare(heard.length, 0, "another token's answer ignored")
            compare(asynchronous.status, "")
            const token = asynchronous.asked[0].token
            asynchronous.callsActed(token, JSON.stringify({ said: "calls-blocked-said", url: "", shared: true }))
            compare(heard.length, 1, "its answer given to its own then")
            compare(heard[0].said, "calls-blocked-said")
            compare(asynchronous.status, "calls-blocked-said", "said once it comes")
            asynchronous.callsActed(token, JSON.stringify({ said: "again", url: "", shared: false }))
            compare(heard.length, 1, "heard once")
            compare(asynchronous.doors, 0, "the old door never called")
        }

        function test_a_voicemail_plays_once_its_sound_is_out() {
            section.chosen("listen", { message: { path: "/mail/home/cur/1.sioul", sound: 0 } }, "call-1")
            compare(asynchronous.asked.length, 1)
            compare([asynchronous.asked[0].verb, asynchronous.asked[0].args.path, asynchronous.asked[0].args.sound], ["listen", "/mail/home/cur/1.sioul", 0])
            compare(section.playing, "", "nothing plays before the sound is written out")
            asynchronous.callsActed(asynchronous.asked[0].token, JSON.stringify({ said: "", url: "file:///cache/voicemail.wav", shared: false }))
            compare([section.playing, section.playingUrl], ["call-1", "file:///cache/voicemail.wav"], "played once it is")
        }

        // An office that does not answer now: said on its row, its call offered for when it does.
        function test_an_office_closed_is_called_back_when_open() {
            const line = { ids: ["n1"], notice: { id: "n1", kind: "call", who: "Practice", what: "Missed call", when: "12:30" }, who: "Practice", what: "Missed call", dial: "+33199001234", number: "01 99 00 12 34", known: true, message: null, why: "", again: "", address: "", closed: "Closed: opens at 14:00", card: "/books/a.vcf" }
            const offered = l => section.moreOf(l).some(m => m.id === "when-open")
            verify(offered(line))
            verify(!offered(Object.assign({}, line, { closed: undefined })), "open, or no hours known: nothing to wait for")
            section.take(JSON.stringify({ lines: [line], phone: false, links: { tel: true, sms: true } }))
            tryVerify(() => section.rowAt(0) !== null)
            compare(findChild(section.rowAt(0), "callClosed").text, "Closed: opens at 14:00")
            section.chosen("when-open", line, "n1")
            compare(JSON.stringify(asynchronous.offices), JSON.stringify([["calls-when-open", "call-when-open", "/books/a.vcf"]]))
            asynchronous.thingWritten("another", JSON.stringify({ error: "not this one" }))
            compare(asynchronous.status, "")
            asynchronous.thingWritten("calls-when-open", JSON.stringify({ error: "task-no-list-yet" }))
            compare(asynchronous.status, "task-no-list-yet", "not made: why")
        }

        function test_a_number_blocked_reads_the_list_again_after_it() {
            const views = asynchronous.views
            section.act("block", { number: "+33199001234" }, () => section.reload())
            compare(asynchronous.views, views, "not read again before it is blocked")
            asynchronous.callsActed(asynchronous.asked[0].token, JSON.stringify({ said: "", url: "", shared: true }))
            compare(asynchronous.views, views + 1, "read again once blocked")
        }

        function test_a_stand_in_without_it_goes_through_its_old_door() {
            let heard = null
            stood.act("block", { number: "+33199001234" }, answer => { heard = answer })
            compare(synchronous.doors, ["block"], "at once")
            verify(heard !== null && heard.said === "calls-blocked-said")
            compare(synchronous.status, "calls-blocked-said")
        }
    }
}
