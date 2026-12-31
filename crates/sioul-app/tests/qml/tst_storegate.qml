// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The screen before the window at a first sealing (StoreGateWindow.qml), on
// a stand-in for its object: what is sealed and what stays in clear said
// first; the recovery code required, made, then said kept, before the next
// step; a passphrase optional; nothing sealed before "Seal now", and never
// before the code is confirmed (the field report of 8 December 2026). Its
// fields have the fields' menu: the window names its theme.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 900

    Component {
        id: gateComponent

        StoreGateWindow {}
    }

    TestCase {
        name: "StoreGate"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const kids = item.contentItem && item.contentItem !== item ? [item.contentItem] : []
            for (let i = 0; i < (item.children || []).length; ++i)
                kids.push(item.children[i])
            for (const kid of kids)
                all(kid, test, found)
            return found
        }
        function named(item, name) {
            return all(item, i => i.objectName === name)[0] || null
        }

        function test_nothing_is_sealed_before_the_code_is_kept() {
            const gate = createTemporaryObject(gateComponent, root)
            const object = gate.gateObject
            tryCompare(object, "stage", "first")
            verify(gate.theme && gate.theme.fieldMenu !== undefined, "the window names its theme: its fields have their menu")
            // What is sealed and what stays in clear, first; no sealing offered yet.
            const next = named(gate.contentItem, "storeFirstNext")
            const seal = named(gate.contentItem, "storeFirstSeal")
            verify(next.visible && next.enabled)
            verify(!seal.visible, "no Seal now before the steps")
            next.clicked()
            compare(gate.firstStep, "code")
            verify(!next.enabled, "the code's step goes on only once the code is made and kept")
            // The code made: shown with Copy, Save as file…, Print….
            named(gate.contentItem, "storeWayCodeMake").clicked()
            compare(object.codeMade, true)
            verify(named(gate.contentItem, "storeCodeCopy").visible && named(gate.contentItem, "storeCodeSave").visible && named(gate.contentItem, "storeCodePrint").visible)
            verify(!next.enabled, "not said kept yet")
            const kept = named(gate.contentItem, "storeFirstCodeKept")
            verify(kept.visible && !kept.enabled, "not before two of its groups are read from the person's copy")
            named(gate.contentItem, "storeCodeMidst").text = "EFGH"
            named(gate.contentItem, "storeCodeLast").text = "jkmn"
            kept.toggle()
            kept.toggled()
            verify(next.enabled)
            next.clicked()
            compare(gate.firstStep, "passphrase")
            compare(object.calls.indexOf("seal"), -1, "nothing sealed before Seal now")
            verify(object.calls.indexOf("confirm") > object.calls.indexOf("code"), "the code confirmed after it was made")
            verify(seal.visible)
            // A passphrase typed and not kept: Seal now keeps it first, and seals nothing when it
            // is typed two ways or refused.
            const typed = all(gate.contentItem, i => i.objectName === "storeWayPassphrase" && i.visible)[0]
            const again = all(gate.contentItem, i => i.objectName === "storeWayPassphraseAgain" && i.visible)[0]
            typed.text = "four long words of mine"
            verify(!seal.enabled, "typed once")
            again.text = "four long words of mine"
            verify(seal.enabled)
            object.refuses = "too short"
            seal.clicked()
            compare(object.sealed, 0, "refused: nothing sealed")
            compare(typed.text, "four long words of mine", "still there")
            object.refuses = ""
            seal.clicked()
            compare(object.calls.filter(c => c === "passphrase").length, 2, "kept before the sealing")
            compare(typed.text, "")
            compare(object.sealed, 1)
            compare(object.sealedTooSoon, 0, "never asked to seal before the code was confirmed")
            verify(object.calls.indexOf("confirm") < object.calls.indexOf("seal"))
        }
    }
}
