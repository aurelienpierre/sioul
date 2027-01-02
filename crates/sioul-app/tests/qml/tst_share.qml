// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Your folder and sharing (SharePanel.qml), sharing on, on a
// stand-in for Sioul: this device's build, the line that leads to the
// devices' own tab (tst_devices.qml tests that tab), the switch that sends
// this device's files to the server beside the sync app, and "Send
// everything again" with what it said; notes held after going many at once,
// with Put them back and Take them out now; "Remove its files" for a device
// that no longer counts, what goes said before the press.
// The sending itself is tested in sioul-sync (remote.rs); here the window's
// side, in English and French. Run by tools/qml-test.sh. To see the panel,
// set `pictures` below to a folder (a change of your own, not to commit).

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "manualnotes.js" as ManualNotes

Item {
    id: root

    // Where the pictures go; none when empty.
    readonly property string pictures: ""

    width: 900
    height: 1400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string language: "en"
        // The notes folder as the backend says it (the sharing's line to the Notes page).
        property string notesFolder: JSON.stringify({ state: "ready", path: "/stand-in/Notes" })
        // Where Sioul's lists are (`storage::view_json`): "" until known.
        property string storageMove: ""
        // What the sharing's line to the notes folder asked the window to open.
        property var opened: []
        property var sends: []
        property int again: 0
        property bool sent: false
        // Notes held after going many at once, and a device that no longer counts (`test_held_notes_and_a_device_s_files`).
        property bool held: false
        // What waits to leave the server, said (`leaving`).
        property bool leaving: false
        // The days' file that does not read here (`days`), and the presses of its button.
        property bool daysBroken: false
        property int setAsides: 0
        // The folders of the notes that never travel (`setShareNever`), and the last list set.
        property var never: []
        property string given: ""
        property var neverSet: []
        // The parts shown (`parts`), none unless a test gives some.
        property var parts: []
        // Sharing's acts asked off the window's thread (`shareAct`, answered by `shareActed`):
        // null, the panel asks the old doors at once; a test sets a function that holds them.
        property var shareAct: null
        signal shareActed(string token, string problem)
        function shareEstimate(part) {
            mock.asked = mock.asked.concat(["estimate " + part])
        }
        // The answers the panel heard (`shareHeard`): none since R100-1, the status line says them.
        property var heardTokens: []
        function shareHeard(token) {
            mock.heardTokens = mock.heardTokens.concat([token])
        }
        // The status line, as a stand-in's old door's refusal says it.
        property string status: ""
        property string neverRefusal: ""
        property var asked: []
        // Made up: no real device, no real server.
        readonly property var words: ({
            "en": {
                "share-now": "Exchange now",
                "share-stop": "Stop sharing",
                "share-send-help": "Right after each change, Sioul sends this device's own files there itself, beside your sync app.",
                "share-backup-switch": "Also fetch them from the server",
                "share-backup-help": "When your sync app is late, Sioul also reads them on the server.",
                "share-send-again": "Send everything again",
                "share-send-again-help": "Sends each of this device's files the server lacks or holds otherwise.",
                "share-send-again-sending": "Sending this device's files…"
            },
            "fr": {
                "share-now": "Échanger maintenant",
                "share-stop": "Arrêter le partage",
                "share-send-help": "Juste après chaque changement, Sioul envoie lui-même là-bas les fichiers de cet appareil, à côté de votre application de synchronisation.",
                "share-backup-switch": "Aller aussi les chercher sur le serveur",
                "share-backup-help": "Quand votre application de synchronisation tarde, Sioul les lit aussi sur le serveur.",
                "share-send-again": "Tout renvoyer",
                "share-send-again-help": "Envoie chaque fichier de cet appareil que le serveur n’a pas, ou a autrement.",
                "share-send-again-sending": "Envoi des fichiers de cet appareil…"
            }
        })
        readonly property var said: ({
            "en": {
                build: "This device: Sioul 0.0.3 (eff8661abcde).",
                sendSwitch: "Also send this device's changes to cloud.example.org directly",
                sendLine: "Sent directly to cloud.example.org, last at 10:41.",
                again: "Sent 14 files to cloud.example.org at 10:42."
            },
            "fr": {
                build: "Cet appareil : Sioul 0.0.3 (eff8661abcde).",
                sendSwitch: "Envoyer aussi les changements de cet appareil directement à cloud.example.org",
                sendLine: "Envoyé directement à cloud.example.org, la dernière fois à 10:41.",
                again: "14 fichiers envoyés à cloud.example.org à 10:42."
            }
        })

        signal shareListed(string versions)
        signal shareWithheldBack(string problem)
        signal shareDaysTakenBack(string said)
        signal sharePutBackDone(string problem)
        signal shareEstimated(string estimate)
        signal shareStarted(string problem)

        function shareSetAsideDays() {
            mock.setAsides += 1
        }
        property int takenOut: 0
        function takeOutOldFiles() {
            mock.takenOut += 1
        }
        function reminderOpened(kind, uri, key) {
            mock.opened = mock.opened.concat([kind])
        }
        function text(key) {
            return mock.words[mock.language][key] || key
        }
        function textWith(key, name, value) {
            return mock.text(key) + " " + value
        }
        function textArgs(key, args) {
            return mock.text(key) + " " + args
        }
        function filesAccess() {
            return true
        }
        function viewFlag(flag) {
            return false
        }
        function shareCandidates() {
            return "[]"
        }
        function shareStatus(folder) {
            const said = mock.said[mock.language]
            return JSON.stringify({
                on: true,
                folder: "~/Nextcloud/Documents/Sioul",
                sealed: true,
                lines: [],
                problems: [],
                parts: mock.parts,
                never: mock.never,
                days: mock.daysBroken ? [{ file: "data/health-days.toml", text: "Your meals, naps and nights of each day do not read here: your other devices keep them.", button: "Take them from your other devices" }] : [],
                vanished: mock.never.length > 0 ? [{ store: "files/notes/archive/", text: "2 files of archive, which never travels, were sealed into the sharing before." }] : [],
                withheld: mock.held ? [{ store: "files/notes/", text: "23 files went from your notes here at once on Friday 2 October, most of them from ~/Notes/Archives.", leaves: "They leave your other devices by themselves 14 days after they went, by Friday 16 October at the latest, unless they come back here first. Nothing has to be done.", key: "porch-withheld-said:files/notes/:1790000000000", size: mock.leaving ? "Their contents in the folder: 2.3 MB." : "" }] : [],
                leaving: mock.leaving ? [
                    { text: "The contents of 3 notes and papers taken out, 12.4 MB, leave once The phone (FP5) has read that they were. The phone (FP5) has been silent since Sat 3 Oct 09:00: if it is no longer in use, “Forget it and remove its files…” lets them go at the next exchange.", device: "a" },
                    { text: "2 earlier versions and contents used lately, 1.1 MB, leave two weeks after their last use.", device: "" }
                ] : [],
                space: mock.leaving ? ["Your sharing folder takes 640 MB on this device. Your account on cloud.example.org has 3.2 GB left.", "Audio 400 MB · Pictures 200 MB"] : [],
                gone_devices: mock.held ? [{ id: "c", name: "The phone (Model 7)", state: "Forgotten here. Its files are still in the folder: 16.1 MB." }] : [],
                backup: { shown: true, line: "Also fetched directly from cloud.example.org, last at 10:41.", on: true, given: mock.given, found: true, send: !mock.sendsOff(), send_switch: said.sendSwitch, send_line: said.sendLine },
                servers: [],
                mirrored: false,
                build: said.build,
                can_again: true,
                again: mock.sent ? said.again : ""
            })
        }
        function sendsOff() {
            return mock.sends.length > 0 && mock.sends[mock.sends.length - 1] === false
        }
        function setShareNever(json) {
            if (mock.neverRefusal !== "")
                return mock.neverRefusal
            mock.neverSet = JSON.parse(json)
            mock.never = mock.neverSet
            return ""
        }
        property var confirmed: []
        function shareConfirmGone(store) {
            mock.confirmed = mock.confirmed.concat([store])
            return ""
        }
        function setShareSend(on) {
            mock.sends = mock.sends.concat([on])
            return ""
        }
        function shareSendAgain() {
            mock.again += 1
            mock.sent = true
        }
        function sharePutBackWithheld(store) {
            mock.asked = mock.asked.concat(["back " + store])
        }
        function shareTakeOutWithheld(store) {
            mock.asked = mock.asked.concat(["out " + store])
            return ""
        }
        function deviceFiles(id) {
            mock.asked = mock.asked.concat(["files " + id])
            return JSON.stringify({ text: "What goes: its records (17 files) and the small files it kept there, 16.1 MB. What stays: everything your devices already read of it.", live: id !== "c" })
        }
        function deviceRemoveFiles(id) {
            mock.asked = mock.asked.concat(["remove " + id])
            return ""
        }
    }

    Flickable {
        anchors.fill: parent
        contentHeight: panel.implicitHeight

        SharePanel {
            id: panel

            width: root.width - 32
            x: 16
            sioul: mock
            theme: testTheme
        }
    }

    SignalSpy {
        id: storeSpy

        target: panel
        signalName: "storeAsked"
    }

    TestCase {
        name: "SharePanel"
        when: windowShown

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
        function shown(text) {
            return walk(panel, i => i.visible && i.text !== undefined && i.text === text && i.checked === undefined, [])[0] || null
        }
        function button(text) {
            return walk(panel, i => i.visible && i.text === text && i.clicked !== undefined && i.checked !== undefined && !i.checkable, [])[0] || null
        }
        // The switch beside a label: the one in the same row.
        function switchBeside(text) {
            const label = shown(text)
            let row = label
            while (row && row.parent && walk(row, i => i.checkable === true && i.toggle !== undefined, []).length === 0)
                row = row.parent
            return row ? walk(row, i => i.checkable === true && i.toggle !== undefined, [])[0] : null
        }
        function save(name) {
            if (root.pictures === "")
                return
            wait(100)
            grabImage(root).save(root.pictures + "/" + name + ".png")
        }

        function init() {
            mock.shareAct = null
            mock.given = ""
            mock.parts = []
            mock.sends = []
            mock.again = 0
            mock.sent = false
            mock.held = false
            mock.leaving = false
            mock.daysBroken = false
            mock.setAsides = 0
            mock.asked = []
            mock.never = []
            mock.neverSet = []
            mock.confirmed = []
        }

        // Folders of the notes that never travel: a field leaves one out by its path, each
        // one a row with a word to let it travel again; what was sealed of one before is
        // said in its own words, with "Take them out everywhere".
        // What Sioul keeps here is about this device, not about sharing: Sharing keeps one
        // flat link to its card in Devices, never the card itself (6 December 2026).
        function test_what_sioul_keeps_here_is_one_link_to_devices() {
            verify(walk(panel, i => i.objectName === "storeCard", []).length === 0, "no card here")
            const link = walk(panel, i => i.objectName === "shareStoreLink", [])[0]
            verify(link && link.visible)
            compare(link.text, mock.text("share-store-link"))
            storeSpy.clear()
            link.clicked()
            compare(storeSpy.count, 1)
        }

        // A place typed and not looked for yet, the keyboard elsewhere: the next reading leaves it.
        function test_a_place_typed_stays_until_it_is_looked_for() {
            mock.given = "Shared"
            panel.reload()
            const field = walk(panel, i => i.objectName === "shareBackupPlace", [])[0]
            tryCompare(field, "text", "Shared")
            field.forceActiveFocus()
            field.selectAll()
            keyClick(Qt.Key_X)
            walk(panel, i => i.objectName === "shareNeverField", [])[0].forceActiveFocus()
            panel.reload()
            wait(50)
            compare(field.text, "x")
            // Untouched, it follows.
            field.text = "Shared"
            mock.given = "Elsewhere"
            panel.reload()
            tryCompare(field, "text", "Elsewhere")
        }

        function test_folders_that_never_travel() {
            panel.reload()
            wait(50)
            const block = walk(panel, i => i.objectName === "shareNever", [])[0]
            verify(block.visible)
            const field = walk(panel, i => i.objectName === "shareNeverField", [])[0]
            const add = walk(panel, i => i.objectName === "shareNeverAdd", [])[0]
            verify(!add.enabled, "nothing typed: nothing to leave out")
            field.text = "  archive  "
            verify(add.enabled)
            add.clicked()
            compare(mock.neverSet, ["archive"], "trimmed")
            compare(field.text, "", "emptied once kept")
            tryVerify(() => walk(panel, i => i.objectName === "shareNeverTravel" && i.visible, []).length === 1, 2000)
            verify(shown("archive") !== null, "its row")
            verify(shown("2 files of archive, which never travels, were sealed into the sharing before.") !== null, "said in its own words")
            button("share-vanished-confirm").clicked()
            compare(mock.confirmed, ["files/notes/archive/"])
            walk(panel, i => i.objectName === "shareNeverTravel" && i.visible, [])[0].clicked()
            compare(mock.neverSet, [], "travels again")
        }

        // Review 97 R97-1 and R97-3: while an exchange runs, each act waits on the sharing's worker.
        // Two « never travel » edits in flight each carry one folder, applied in turn to the list as
        // the other left it: the second never drops the first. Each control waits for its own act;
        // a part's switch shows the value asked, whatever the status read meanwhile says, until
        // its answer; an answer is heard once.
        function test_two_never_edits_in_flight_compose_and_each_control_waits() {
            const held = []
            mock.shareAct = (token, name, json) => held.push({ token: token, name: name, args: JSON.parse(json) })
            mock.never = ["Other"]
            mock.parts = [{ id: "contacts", name: "Contacts", on: false, refused: "" }]
            panel.reload()
            wait(50)
            const field = walk(panel, i => i.objectName === "shareNeverField", [])[0]
            const add = walk(panel, i => i.objectName === "shareNeverAdd", [])[0]
            field.text = "Private"
            add.clicked()
            compare(held.map(h => h.name + " " + h.args.folder), ["never-add Private"], "one folder, never the whole list")
            verify(!add.enabled, "pressed once while it waits")
            compare(mock.neverSet, [], "no old door")
            // The panel still shows the list without « Private »: « travel again » on « Other ».
            const again = walk(panel, i => i.objectName === "shareNeverTravel" && i.visible, [])[0]
            again.clicked()
            compare(held.map(h => h.name + " " + h.args.folder), ["never-add Private", "never-remove Other"])
            verify(!again.enabled, "its row waits too")
            compare(panel.shareActs.pending, 2)
            // A part switched on: the value asked shown, the switch waiting.
            const part = walk(panel, i => i.objectName === "sharePart:contacts", [])[0]
            part.toggle()
            part.toggled()
            compare([held[2].name, held[2].args.part, held[2].args.on], ["part", "contacts", true])
            panel.reload()
            wait(50)
            const waiting = walk(panel, i => i.objectName === "sharePart:contacts", [])[0]
            verify(waiting.checked && !waiting.enabled, "the status read meanwhile says off: the value asked shown, waiting")
            // The worker applies them in their order, each to the list as it is then: both stand.
            for (const h of held.filter(h => h.name !== "part")) {
                mock.never = h.name === "never-add" ? mock.never.concat([h.args.folder]) : mock.never.filter(f => f !== h.args.folder)
                mock.shareActed(h.token, "")
            }
            compare(mock.never, ["Private"], "the folder added stays left out")
            compare(field.text, "", "emptied once its folder is kept")
            mock.parts = [{ id: "contacts", name: "Contacts", on: true, refused: "" }]
            mock.shareActed(held[2].token, "")
            compare(panel.shareActs.pending, 0)
            tryVerify(() => {
                const now = walk(panel, i => i.objectName === "sharePart:contacts", [])[0]
                return now.checked && now.enabled
            }, 2000, "answered: as the status says, pressable again")
            panel.problem = ""
            mock.shareActed(held[0].token, "share-never-refused")
            compare(panel.problem, "", "an answer heard once")
            mock.shareAct = null
        }

        // Notes' switch pressed again while it asks: off still, since nothing is switched yet.
        function test_notes_pressed_twice_stay_off_until_confirmed() {
            const held = []
            mock.shareAct = (token, name, json) => held.push(name)
            mock.parts = [{ id: "notes", name: "Notes", on: false, refused: "" }]
            panel.reload()
            wait(50)
            const part = () => walk(panel, i => i.objectName === "sharePart:notes", [])[0]
            for (const press of [1, 2]) {
                part().toggle()
                part().toggled()
                tryVerify(() => !part().checked, 2000, "off, press " + press)
            }
            compare([panel.asking, held.length], ["notes", 0])
            panel.asking = ""
            mock.parts = []
            mock.shareAct = null
        }

        // Clients' files switched on again: whose version stands is said first, and nothing is
        // switched until it is confirmed. The sync app's question is not theirs.
        function test_clients_files_switched_on_say_whose_version_stands() {
            const held = []
            mock.shareAct = (token, name, json) => held.push({ token: token, name: name, args: JSON.parse(json) })
            mock.parts = [{ id: "clients", name: "Clients' files", on: false, refused: "" }]
            panel.reload()
            wait(50)
            const part = () => walk(panel, i => i.objectName === "sharePart:clients", [])[0]
            const says = () => walk(panel, i => i.text === panel.sioul.text("clients-share-again") && i.visible, []).length
            compare(says(), 0)
            part().toggle()
            part().toggled()
            tryVerify(() => says() === 1, 2000)
            tryVerify(() => !part().checked, 2000, "off until then")
            compare(held.length, 0)
            walk(panel, i => i.text === panel.sioul.text("share-switch-on") && i.visible && i.clicked !== undefined, [])[0].clicked()
            compare(held.map(h => [h.name, h.args.part, h.args.on]), [["part", "clients", true]])
            tryVerify(() => says() === 0, 2000)
            mock.shareActed(held[0].token, "")
            mock.parts = []
            mock.shareAct = null
        }

        // Review 97 R97-12: a part switched with no problem keeps the value asked until a status
        // read agrees: a read made before the write (still « off ») does not flip it back. Once a
        // read agrees, the switch follows the status again; a second read that still disagrees
        // wins (changed elsewhere). A refusal follows the status at once.
        function test_a_part_answered_keeps_its_value_until_the_status_agrees() {
            const held = []
            const partSwitch = () => walk(panel, i => i.objectName === "sharePart:contacts", [])[0]
            mock.shareAct = (token, name, json) => held.push({ token: token, name: name, args: JSON.parse(json) })
            mock.parts = [{ id: "contacts", name: "Contacts", on: false, refused: "" }]
            panel.reload()
            wait(50)
            let part = partSwitch()
            part.toggle()
            part.toggled()
            compare([held[0].name, held[0].args.on], ["part", true])
            // Answered: the write made, but the read made before it still says off.
            mock.shareActed(held[0].token, "")
            part = partSwitch()
            verify(part.checked && part.enabled, "the value asked, not the read made before the write")
            mock.parts = [{ id: "contacts", name: "Contacts", on: true, refused: "" }]
            panel.reload()
            wait(50)
            verify(partSwitch().checked, "the status agrees")
            compare(panel.partsHeld, ({}), "let go once it agrees")
            mock.parts = [{ id: "contacts", name: "Contacts", on: false, refused: "" }]
            panel.reload()
            wait(50)
            verify(!partSwitch().checked, "then the status again: switched off elsewhere")
            // Switched on again; two reads that still say off: the status wins.
            partSwitch().toggle()
            partSwitch().toggled()
            mock.shareActed(held[1].token, "")
            verify(partSwitch().checked, "one read that disagrees: still the value asked")
            panel.reload()
            wait(50)
            verify(!partSwitch().checked, "a second one: the status")
            // A refusal: the status at once.
            partSwitch().toggle()
            partSwitch().toggled()
            mock.shareActed(held[2].token, "share-part-refused")
            verify(!partSwitch().checked, "refused: as the status says")
            compare(panel.partsHeld, ({}))
            panel.problem = ""
            mock.shareAct = null
        }

        // Review 100 R100-1: a sharing act's refusal is said in the status line, always in sight,
        // never in the panel's top line (often scrolled away from the control, wiped by the next
        // answer): the panel never marks it heard. A stand-in's old door says it the same way.
        function test_a_sharing_refusal_is_said_in_the_status_line() {
            const held = []
            mock.shareAct = (token, name, json) => held.push({ token: token, name: name, args: JSON.parse(json) })
            mock.heardTokens = []
            panel.problem = ""
            mock.never = []
            panel.reload()
            wait(50)
            const field = walk(panel, i => i.objectName === "shareNeverField", [])[0]
            const add = walk(panel, i => i.objectName === "shareNeverAdd", [])[0]
            field.text = "Private"
            add.clicked()
            field.text = "Other"
            add.clicked()
            compare(held.length, 2)
            mock.shareActed(held[0].token, "share-never-no-folder")
            mock.shareActed(held[1].token, "")
            compare(mock.heardTokens, [], "never heard here: Rust says it in the status line")
            compare(panel.problem, "", "not in the panel's top line")
            // A stand-in without `shareAct`: its old door's refusal, in the status line.
            mock.shareAct = null
            mock.status = ""
            mock.neverRefusal = "share-never-no-folder"
            field.text = "Elsewhere"
            add.clicked()
            compare(mock.status, "share-never-no-folder")
            compare(panel.problem, "")
            compare(field.text, "Elsewhere", "refused: the folder typed kept")
            mock.neverRefusal = ""
            mock.status = ""
            field.text = ""
        }

        // The notes folder is the Notes page's: one line says which it is (or that there
        // is none), with a button to its row there, by its key.
        // Where Sioul keeps its lists: one line, and the window of the move from it at any time.
        function test_the_lists_line_opens_the_window_of_the_move() {
            mock.opened = []
            const line = walk(panel, i => i.objectName === "shareStorage", [])[0]
            compare(line.text, mock.text("storage-line-not"))
            mock.storageMove = JSON.stringify({ moved: true, papers: "/stand-in/Papers", letters: "/stand-in/Letters" })
            verify(line.text.indexOf("/stand-in/Papers") >= 0 && line.text.indexOf("/stand-in/Letters") >= 0, line.text)
            walk(panel, i => i.objectName === "shareStorageOpen", [])[0].clicked()
            compare(mock.opened, ["storage-move"])
            mock.storageMove = ""
        }

        // The old files: never taken out by themselves; the line, its count, greyed and naming
        // who is still to move until every device moved; then the press asks it, once.
        function test_the_old_files_leave_on_the_press_alone() {
            mock.takenOut = 0
            const line = walk(panel, i => i.objectName === "shareOldFiles", [])[0]
            mock.storageMove = JSON.stringify({ moved: true, old_files: 0 })
            verify(!line.visible, "nothing left: no line")
            mock.storageMove = JSON.stringify({ moved: true, old_files: 12, take_out_open: false, take_out_waiting: "storage-old-files-waiting Laptop" })
            verify(line.visible)
            compare(walk(panel, i => i.objectName === "shareOldFilesLine", [])[0].text, mock.text("storage-old-files") + " " + JSON.stringify({ count: 12 }))
            const waiting = walk(panel, i => i.objectName === "shareOldFilesWaiting", [])[0]
            verify(waiting.visible && waiting.text.indexOf("Laptop") >= 0, waiting.text)
            const button = walk(panel, i => i.objectName === "shareOldFilesTakeOut", [])[0]
            verify(!button.enabled, "greyed until every device moved")
            mock.storageMove = JSON.stringify({ moved: true, old_files: 12, take_out_open: true, take_out_waiting: "" })
            verify(button.enabled && !waiting.visible)
            compare(mock.takenOut, 0, "nothing by itself")
            button.clicked()
            compare(mock.takenOut, 1)
            mock.storageMove = JSON.stringify({ moved: true, old_files: 0, taken: "storage-taken-out" })
            verify(!line.visible)
            verify(walk(panel, i => i.objectName === "shareOldFilesTaken", [])[0].visible)
            mock.storageMove = ""
        }

        // The notes folder said, as where notes travel from; set on the Notes page alone: no door here.
        function test_the_notes_folder_line_says_where_notes_travel_from() {
            const line = walk(panel, i => i.objectName === "shareNotesFolder", [])[0]
            verify(line.visible)
            verify(line.text.indexOf("/stand-in/Notes") >= 0, line.text)
            mock.notesFolder = JSON.stringify({ state: "unset" })
            verify(line.text.indexOf("/stand-in/Notes") < 0 && line.text !== "", line.text)
            compare(walk(panel, i => i.objectName === "shareNotesFolderOpen", []).length, 0, "no door to the Notes page")
            mock.notesFolder = JSON.stringify({ state: "ready", path: "/stand-in/Notes" })
        }

        // Notes held after going many at once, said with what can be done;
        // a device that no longer counts with "Remove its files…", and one
        // that counts with "Forget it and remove its files…": what goes and
        // what stays said first, then the press, or Cancel.
        function test_held_notes_and_a_device_s_files() {
            mock.language = "en"
            mock.held = true
            panel.reload()
            wait(50)
            verify(shown("23 files went from your notes here at once on Friday 2 October, most of them from ~/Notes/Archives.") !== null, "held notes, said")
            // Put back off the window's thread: the buttons wait for its answer.
            button("porch-withheld-put-back").clicked()
            compare(mock.asked, ["back files/notes/"])
            verify(button("porch-withheld-putting-back") !== null && !button("porch-withheld-putting-back").enabled, "said while it runs")
            mock.shareWithheldBack("")
            tryVerify(() => button("porch-withheld-put-back") !== null && button("porch-withheld-put-back").enabled, 2000)
            button("porch-withheld-take-out").clicked()
            compare(mock.asked, ["back files/notes/", "out files/notes/"])
            verify(shown("share-devices-gone") !== null, "the heading of the devices that no longer count")
            verify(shown("Forgotten here. Its files are still in the folder: 16.1 MB.") !== null)
            const what = "What goes: its records (17 files) and the small files it kept there, 16.1 MB. What stays: everything your devices already read of it."
            verify(shown(what) === null, "nothing said before the press")
            mock.asked = []
            button("share-device-remove").clicked()
            tryVerify(() => shown(what) !== null, 2000, "what goes and what stays, said first")
            verify(button("share-device-remove") === null, "its button gives way to the question")
            compare(mock.asked, ["files c"])
            button("ui-cancel").clicked()
            tryVerify(() => shown(what) === null, 2000, "Cancel: nothing removed")
            compare(mock.asked, ["files c"])
            button("share-device-remove").clicked()
            tryVerify(() => button("share-device-remove-confirm") !== null, 2000)
            button("share-device-remove-confirm").clicked()
            compare(mock.asked, ["files c", "files c", "remove c"])
            // The devices that count are listed in their own tab: none here, and no line says so.
            const live = walk(panel, i => i.visible && i.text === "share-device-remove-live" && i.clicked !== undefined, [])
            compare(live.length, 0, "the devices that count have their own tab")
            compare(walk(panel, i => i.objectName === "shareToDevices", []).length, 0, "no line that only leads to the devices' tab")
            save("share-held-and-removal")
        }

        // The days' file that does not read here (format-4 design §6.2 item 6): said on the
        // sharing's problem line with one rounded action, « Take them from your other devices »,
        // which starts the set-aside once on a thread of its own; its answer comes back by
        // signal into the panel's problem line. Nothing else is added.
        function test_the_days_file_line_offers_to_take_them_back() {
            mock.language = "en"
            const before = walk(panel, i => i.visible && i.clicked !== undefined, []).length
            mock.daysBroken = true
            panel.reload()
            wait(50)
            verify(shown("Your meals, naps and nights of each day do not read here: your other devices keep them.") !== null, "said in its own words")
            const take = walk(panel, i => i.objectName === "shareDaysTakeBack" && i.visible, [])
            compare(take.length, 1, "one button")
            verify(take[0].chooses !== true, "an action, rounded by the theme's style")
            compare(walk(panel, i => i.visible && i.clicked !== undefined, []).length, before + 1, "nothing else added")
            take[0].clicked()
            compare(mock.setAsides, 1, "started once")
            mock.shareDaysTakenBack("Taken from your other devices at the next exchange.")
            tryCompare(panel, "problem", "Taken from your other devices at the next exchange.")
            save("share-days-take-back")
        }

        // What waits to leave the server, and why, with sizes and never a
        // file's name (docs/database.md, "Old contents go"): the device it
        // waits for with "Forget it and remove its files…", asked there, the
        // question said once; the held notes' size under their lines.
        function test_what_waits_to_leave_the_server() {
            mock.language = "en"
            mock.held = true
            mock.leaving = true
            panel.reload()
            wait(50)
            verify(shown("share-leaving-title") !== null, "its heading")
            verify(shown("Your sharing folder takes 640 MB on this device. Your account on cloud.example.org has 3.2 GB left.") !== null, "the room left")
            verify(shown("Audio 400 MB · Pictures 200 MB") !== null, "what the folder is made of")
            const waiting = "The contents of 3 notes and papers taken out, 12.4 MB, leave once The phone (FP5) has read that they were. The phone (FP5) has been silent since Sat 3 Oct 09:00: if it is no longer in use, “Forget it and remove its files…” lets them go at the next exchange."
            verify(shown(waiting) !== null, "the device it waits for, named")
            verify(shown("2 earlier versions and contents used lately, 1.1 MB, leave two weeks after their last use.") !== null)
            verify(shown("Their contents in the folder: 2.3 MB.") !== null, "the held notes' size")
            const live = walk(panel, i => i.visible && i.text === "share-device-remove-live" && i.clicked !== undefined, [])
            compare(live.length, 1, "where it waits; the devices that count have their own tab")
            live[0].clicked()
            const what = "What goes: its records (17 files) and the small files it kept there, 16.1 MB. What stays: everything your devices already read of it."
            tryVerify(() => shown(what) !== null, 2000, "what goes and what stays, said first")
            compare(walk(panel, i => i.visible && i.text === "share-device-remove-confirm" && i.clicked !== undefined && i.checked !== undefined, []).length, 1, "asked once, where it was pressed")
            compare(mock.asked, ["files a"])
            button("share-device-remove-confirm").clicked()
            compare(mock.asked, ["files a", "remove a"])
            save("share-leaving")
        }

        function test_the_build_the_switch_and_send_everything_again_data() {
            return [{ tag: "en", language: "en" }, { tag: "fr", language: "fr" }]
        }

        function test_the_build_the_switch_and_send_everything_again(data) {
            mock.language = data.language
            panel.reload()
            const said = mock.said[data.language]
            wait(50)
            // This device's build; each other device's is said in the devices' tab.
            verify(shown(said.build) !== null, "this device's build")
            // The switch, on by default where the backup is, and where it stands.
            const sending = switchBeside(said.sendSwitch)
            verify(sending !== null, "the switch to send beside the sync app")
            verify(sending.checked)
            verify(shown(said.sendLine) !== null)
            verify(ManualNotes.says(panel, mock.text("share-send-help")), "what sending does, behind its « ? »")
            save("share-" + data.language)
            // Switched off: said to Sioul.
            sending.toggle()
            sending.toggled()
            compare(mock.sends, [false])
            // "Send everything again": asked once, "sending" meanwhile, then what it did.
            const again = button(mock.text("share-send-again"))
            verify(again !== null, "Send everything again")
            again.clicked()
            compare(mock.again, 1)
            verify(shown(mock.text("share-send-again-sending")) !== null)
            tryVerify(() => shown(said.again) !== null, 8000, "what it did, said, as soon as it came")
            verify(ManualNotes.says(panel, mock.text("share-send-again-help")), "what it is for, behind its « ? »")
            save("share-again-" + data.language)
        }
    }
}
