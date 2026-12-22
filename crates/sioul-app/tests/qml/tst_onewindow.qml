// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One window on a phone (qml-test: android, docs/android.md, "One window").
// On 4 December 2026 Sioul crashed on a phone, left from the recent apps
// while drafts were open in windows of their own: Qt for Android, telling
// each of its windows that the application changed state, called a window
// that was already gone. A phone's Sioul
// therefore has one window, the main one, and what a computer opens in a
// window of its own (a draft, the focus session, a routine played) covers or
// floats over its pages instead.
//
// Here, on the window's QML as the phone's build has it: no file but main.qml
// declares a window (Window, ApplicationWindow, SioulWindow, qualified or
// not, in its code or in QML it makes from a string; SioulWindow.qml itself
// is the type main.qml is made of), and the three parts that a computer shows in
// windows are made inside the window that holds them. A draft closed twice
// (by Back, then by its own Send) is saved and said once.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import Qt.labs.folderlistmodel
import "../../qml"

Item {
    id: root

    width: 412
    height: 860

    Theme {
        id: testTheme
    }

    // The calls the three parts make as they are made and closed; made up.
    QtObject {
        id: mock

        signal keysChanged
        signal draftFilesArrived(string id, string line, bool problem)
        signal draftWritten(string id, string what, string line, bool problem)

        property var calls: []
        // The files the drafts' writer has attached so far (what `draft` reads).
        property var attached: []
        // What the drafts' writer will say next, as the backend does: later, never in the call.
        property var written: []

        // How many times a draft was read whole (the window's thread, in Sioul).
        property int draftReads: 0
        // Files shared from another application still being copied into the draft ("" none).
        property string sharedAttaching: ""
        function draft(id) {
            mock.draftReads += 1
            return JSON.stringify({ id: id, account: "a", accounts: [{ id: "a", label: "Mail" }], to: "", cc: "", bcc: "", subject: "", body: "", title: "New message", below: "", sign: false, encrypt: false, attachments: mock.attached.map((name, index) => ({ index: index, name: name, size: "" })), forwarded: [], protection: { can_sign: false, can_encrypt: false, missing: [] }, attaching: mock.sharedAttaching })
        }
        function attach(id, url) {
            mock.calls = mock.calls.concat(["attach " + id])
            mock.written = mock.written.concat([[id, "attached", url.indexOf("missing") >= 0 ? "No such file." : "", url.indexOf("missing") >= 0, url]])
            writer.restart()
            return ""
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function completions(query) {
            return "[]"
        }
        function saveDraft(edit) {
            const id = JSON.parse(edit).id
            mock.calls = mock.calls.concat(["save " + id])
            // As the drafts' writer says it: saved, then what can be signed and encrypted (review 11 R11-12).
            mock.written = mock.written.concat([[id, "saved", "Saved at 14:02", false, ""], [id, "protection", JSON.stringify({ can_sign: true, can_encrypt: false, missing: [] }), false, ""]])
            writer.restart()
            return ""
        }
        // What Send answers once the draft's own writes are done: "" sent, else the key's JSON
        // ("key") or what stops it.
        property string keyFor: ""
        property string stops: ""
        function send(id) {
            mock.calls = mock.calls.concat(["send " + id])
            mock.written = mock.written.concat([mock.keyFor !== "" ? [id, "key", mock.keyFor, false, ""] : [id, "sent", mock.stops, mock.stops !== "", ""]])
            writer.restart()
            return ""
        }
        function discard(id) {
            mock.calls = mock.calls.concat(["discard " + id])
        }
        function securityKeyNotNow(id) {
            mock.calls = mock.calls.concat(["key not now " + id])
        }
        function draftClosed(id) {
            mock.calls = mock.calls.concat(["closed " + id])
        }
        function movementMinutes() {
            return 0
        }
    }

    // The drafts' writer: what was asked is said written a moment later.
    Timer {
        id: writer

        interval: 30
        onTriggered: {
            const said = mock.written
            mock.written = []
            for (const [id, what, line, problem, url] of said) {
                if (what === "attached" && !problem)
                    mock.attached = mock.attached.concat([url.split("/").pop()])
                mock.draftWritten(id, what, line, problem)
            }
        }
    }

    // Every QML file of the set, as the phone's module holds it.
    FolderListModel {
        id: files

        folder: Qt.resolvedUrl("../../qml")
        nameFilters: ["*.qml"]
        showDirs: false
    }

    TestCase {
        name: "OneWindow"
        when: windowShown

        // A file's text (qml-test.sh allows reading files for the phone's set).
        function read(url) {
            const request = new XMLHttpRequest()
            request.open("GET", url, false)
            request.send()
            return request.responseText
        }
        // Its code: comments left out.
        function code(text) {
            return text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "")
        }
        function made(name, properties) {
            const kind = Qt.createComponent(Qt.resolvedUrl("../../qml/" + name))
            verify(kind.status === Component.Ready, name + ": " + kind.errorString())
            const object = kind.createObject(root, properties)
            verify(object !== null, name + " made")
            return object
        }

        function test_no_file_but_main_declares_a_window() {
            tryVerify(() => files.status === FolderListModel.Ready && files.count > 200, 5000, "the folder listed")
            const windows = /(^|[^\w.])(\w+\.)?(Window|ApplicationWindow|SioulWindow)\s*\{/gm
            const found = []
            let readable = 0
            for (let i = 0; i < files.count; i++) {
                const name = files.get(i, "fileName")
                const text = code(read(files.get(i, "fileUrl")))
                if (text.trim() !== "")
                    readable += 1
                const declared = (text.match(windows) || []).length
                const allowed = name === "main.qml" || name === "SioulWindow.qml" ? 1 : 0
                if (declared !== allowed)
                    found.push(name + " declares " + declared)
            }
            compare(readable, files.count, "every file read")
            verify(found.length === 0, found.join(" | "))
        }

        function test_what_a_computer_shows_in_windows_is_made_in_the_window_that_holds_it() {
            const parts = [["Compose.qml", { sioul: mock, theme: testTheme, draftId: "d1" }], ["FocusPanel.qml", { sioul: mock, theme: testTheme, inside: true }], ["RoutinePanel.qml", { sioul: mock, theme: testTheme, inside: true }]]
            for (const [name, properties] of parts) {
                const part = made(name, properties)
                compare(part.Window.window, root.Window.window, name + " drawn in the window that holds it")
                part.destroy()
            }
        }

        // A phone's draft lies over the pages: a tap or a wheel on it where no
        // control is (its margin, a field's label) never reaches what lies under it.
        function test_a_tap_on_a_draft_never_reaches_what_lies_under_it() {
            const under = Qt.createQmlObject("import QtQuick; MouseArea { property int taken: 0; anchors.fill: parent; onPressed: taken += 1; onWheel: wheel => taken += 1 }", root)
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d3", width: 412, height: 860 })
            waitForRendering(compose)
            mouseClick(compose, 2, 2)
            mouseClick(compose, compose.width - 2, compose.height / 2)
            mouseWheel(compose, 2, 2, 0, -120)
            compare(under.taken, 0, "nothing reached the page under the draft")
            compose.destroy()
            under.destroy()
        }

        function test_a_draft_closed_twice_is_saved_and_said_once() {
            mock.calls = []
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d2", width: 412, height: 860 })
            let finished = []
            compose.finished.connect(id => finished.push(id))
            compose.close()
            compose.close()
            compare(finished, ["d2"])
            compare(mock.calls.filter(c => c === "closed d2").length, 1)
            verify(mock.calls.indexOf("save d2") >= 0, "what was typed saved")
            compose.destroy()
        }

        // A save and a file attached go to the drafts' writer (the queue's step 10): the call
        // returns at once and says nothing; "Saved at" and the file's chip come once written,
        // a file that could not be attached said then.
        function test_a_save_and_a_file_attached_are_said_once_written() {
            mock.calls = []
            mock.attached = []
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d4", width: 412, height: 860 })
            compose.save()
            compare(compose.note, "", "nothing said before it is written")
            tryCompare(compose, "note", "Saved at 14:02")
            verify(!compose.problem)
            compose.attach(["file:///home/a/one.pdf"])
            compare(mock.attached.length, 0, "not attached in the call")
            tryVerify(() => mock.attached.length === 1, 2000, "attached by the writer")
            tryVerify(() => compose.attachedCount === 1, 2000, "its chip once written")
            compose.attach(["file:///home/a/missing.pdf"])
            tryCompare(compose, "note", "No such file.")
            verify(compose.problem, "said as a problem")
            compose.destroy()
        }
    

        // What can be signed and encrypted comes with the save, from the drafts' writer: the
        // window no longer reads the draft whole at each save (review 11 R11-12).
        function test_a_save_brings_what_can_be_signed_without_reading_the_draft() {
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d6", width: 412, height: 860 })
            verify(!compose.protection.can_sign, "nothing to sign with at first")
            const reads = mock.draftReads
            compose.save()
            tryVerify(() => compose.protection.can_sign === true, 2000, "said by the writer")
            compare(mock.draftReads, reads, "the draft never read whole for it")
            compose.destroy()
        }

        // Send goes on the drafts' line after the draft's own writes (review 11 R11-1): the call
        // returns at once and the window never waits; the draft closes once it is sent, a second
        // press meanwhile asks nothing; what stops it is said then; a security key's answer shows
        // its band; a file being attached is said meanwhile.
        function test_send_is_answered_after_the_draft_s_own_writes() {
            mock.calls = []
            mock.attached = []
            mock.keyFor = ""
            mock.stops = "No recipient."
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d5", width: 412, height: 860 })
            let finished = []
            compose.finished.connect(id => finished.push(id))
            compose.attach(["file:///home/a/big.mov"])
            compare(compose.attaching, "compose-attaching 1", "a file being attached is said")
            compose.send()
            compose.send()
            compare(mock.calls.filter(c => c === "send d5").length, 1, "asked once")
            verify(mock.calls.indexOf("save d5") < mock.calls.indexOf("send d5"), "after its last save")
            compare(finished.length, 0, "not closed before it is answered")
            tryCompare(compose, "note", "No recipient.")
            verify(compose.problem && !compose.sending, "what stops it said; Send pressable again")
            compare(compose.attaching, "", "the file attached: no longer said")
            mock.stops = ""
            compose.send()
            tryCompare(finished, "length", 1, 2000, "sent: the draft closes")
            verify(compose.leaving)
            compose.destroy()
            // Signed with a security key whose certificate expired: said on its band, nothing sent.
            mock.keyFor = JSON.stringify({ expired: "Expired." })
            const signed = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d6", width: 412, height: 860 })
            signed.send()
            tryVerify(() => !signed.sending, 2000)
            verify(!signed.leaving, "not sent")
            mock.keyFor = ""
            signed.destroy()
        }

        // Files shared from another application still copied while a file chosen here is
        // attached: once that one is written, the shared ones are still said, until they came
        // (review 12 R12-8).
        function test_a_file_attached_here_never_hides_shared_files_still_coming() {
            mock.attached = []
            mock.sharedAttaching = "Attaching 2 shared files"
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d8", width: 412, height: 860 })
            compare(compose.attaching, "Attaching 2 shared files", "the shared files said")
            compose.attach(["file:///home/a/one.pdf"])
            compare(compose.attaching, "compose-attaching 1", "the file chosen here said first")
            tryVerify(() => compose.attachedCount === 1, 2000, "written")
            compare(compose.attaching, "Attaching 2 shared files", "the shared files still said")
            mock.draftFilesArrived("d8", "", false)
            compare(compose.attaching, "", "came: nothing more said")
            compose.destroy()
            mock.sharedAttaching = ""
        }

        // A signing whose write failed outright is said on the key's band, which leaves
        // « working », so Send can be pressed again (review 12 R12-10).
        function test_a_signing_that_failed_frees_the_key_s_band() {
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d9", width: 412, height: 860 })
            const walk = (item, out) => {
                if (item instanceof SecurityKeyBand)
                    out.push(item)
                for (const kid of (item.children || []))
                    walk(kid, out)
                return out
            }
            const band = walk(compose, [])[0]
            verify(band !== undefined, "the key's band")
            band.said = { state: "working", line: "Signing", tries: "", warm: false, action: "" }
            mock.draftWritten("d9", "signing", "It broke.", true)
            compare(band.said.state, "problem")
            compare(band.said.line, "It broke.")
            verify(!compose.sending)
            compose.destroy()
        }

        // Put away on a phone with words typed and not saved yet: saved at once (review 11 R11-3).
        function test_put_away_saves_what_was_typed() {
            mock.calls = []
            const compose = made("Compose.qml", { sioul: mock, theme: testTheme, draftId: "d7", width: 412, height: 860 })
            compose.goneAway()
            compare(mock.calls.filter(c => c === "save d7").length, 0, "nothing typed: nothing saved")
            // Words typed: the save waits its 800 ms timer, which stops while Android has Sioul away.
            const autosave = Array.from(compose.resources).find(c => c instanceof Timer && c.interval === 800)
            verify(autosave !== undefined, "its timer")
            autosave.restart()
            compose.goneAway()
            compare(mock.calls.filter(c => c === "save d7").length, 1, "saved now, not at its timer")
            verify(!autosave.running)
            compose.destroy()
        }
    }
}
