// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The contacts' import (ContactImport.qml): Import asks the run, made off the
// window's thread (`runContactsImport`, answered by `contactsImportRan`); it
// waits meanwhile, a second press making nothing, and is pressable again
// once answered; a refusal given at once is said in the status line. Made up:
// no real file, no real card. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 800
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string contactsImport: ""
        property string status: ""
        property int runs: 0
        // What `runContactsImport` answers at once: "" once asked, else why not.
        property string refusal: ""
        signal contactsImportRan(string problem)

        function text(key) {
            return key
        }
        function runContactsImport() {
            mock.runs += 1
            return mock.refusal
        }
        function closeContactsImport() {
        }
        function planContactsImport(asked) {
        }
        function separateContactsImport(separator) {
        }
    }

    ContactImport {
        id: dialog

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "ContactImport"
        when: windowShown

        function named(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const children = item.children || []
            for (let i = 0; i < children.length; ++i) {
                const found = named(children[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && item.contentItem !== item)
                return named(item.contentItem, name)
            return null
        }

        // Implementer 98's leftover (contactimport.rs `run`): the book made, the columns kept and
        // the batch started on a thread of their own; Import waits for the answer.
        function test_import_waits_for_its_answer_off_the_window_s_thread() {
            mock.runs = 0
            mock.contactsImport = JSON.stringify({ step: "planned", name: "people.csv", line: "3 new cards", more: [], count: 3, matches: [], gaining: 0, complete: false, keep_listed: "", keep_listed_ticked: false })
            tryVerify(() => dialog.opened, 2000, "the plan shown")
            dialog.edited = false
            const go = named(dialog.footer, "importGo")
            verify(go !== null && go.enabled, "Import pressable")
            mouseClick(go)
            compare(mock.runs, 1, "asked once")
            verify(!go.enabled, "waits for its answer")
            mouseClick(go)
            compare(mock.runs, 1, "a second press makes nothing")
            // Counted again meanwhile (an option changed, then Count): still waiting (R100-4).
            mock.contactsImport = JSON.stringify({ step: "planned", name: "people.csv", line: "4 new cards", more: [], count: 4, matches: [], gaining: 0, complete: true, keep_listed: "", keep_listed_ticked: false })
            dialog.edited = false
            verify(!go.enabled, "a new count does not free Import while the run goes on")
            mouseClick(go)
            compare(mock.runs, 1, "no second run")
            mock.contactsImportRan("import-book-refused")
            verify(go.enabled, "answered: pressable again")
            compare(mock.status, "", "a problem answered later is said by Rust, not twice here")
            // A refusal given at once: said, pressable again.
            mock.refusal = "import-gone"
            mouseClick(go)
            compare(mock.runs, 2)
            compare(mock.status, "import-gone")
            verify(go.enabled)
            mock.refusal = ""
            mock.status = ""
            mock.contactsImport = JSON.stringify({ step: "closed" })
            tryVerify(() => !dialog.opened, 2000, "closed once the import is")
        }

        // Review 100 R100-4: the dialog closed during a run (Escape) frees Import for the next file.
        function test_a_dialog_closed_during_a_run_frees_import() {
            mock.runs = 0
            mock.contactsImport = JSON.stringify({ step: "planned", name: "people.csv", line: "3 new cards", more: [], count: 3, matches: [], gaining: 0, complete: false, keep_listed: "", keep_listed_ticked: false })
            tryVerify(() => dialog.opened, 2000)
            dialog.edited = false
            const go = named(dialog.footer, "importGo")
            mouseClick(go)
            verify(dialog.running)
            dialog.close()
            tryVerify(() => !dialog.opened, 2000)
            verify(!dialog.running, "closed: free again")
            mock.contactsImport = JSON.stringify({ step: "closed" })
        }
    }
}
