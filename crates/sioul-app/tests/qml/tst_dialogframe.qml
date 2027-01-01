// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one frame of a dialog (card-unity step 15, docs/qt-quick.md rule 15):
// DialogFoot's Cancel and main action, the main one filled and Cancel filled
// instead before what cannot be undone (ConfirmDialog.qml); its buttons' names
// a dialog keeps for its tests; what went wrong said above its buttons; Cancel
// greyed while it cannot be pressed; Enter presses a focused button; a long
// main action puts Cancel on a line above it, at 360 points too; the foot
// never closes its dialog by itself. DialogHead wraps a long title rather than
// cutting it. A stand-in for Sioul. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) { return key }
    }

    // A dialog on the frame, as a page writes one.
    SafeDialog {
        id: form

        property int saved: 0
        property int cancelled: 0
        property string problem: ""

        parent: root
        anchors.centerIn: parent
        modal: true
        width: 380
        title: "A title long enough to need a second line at a phone's width, never cut with an ellipsis"

        header: DialogHead {
            sioul: mock
            theme: testTheme
            title: form.title
            closes: false
        }

        contentItem: ScrollView {
            id: formScroll

            contentWidth: availableWidth
            clip: true

            TextField {
                id: formField

                width: formScroll.availableWidth
            }
        }

        footer: DialogFoot {
            sioul: mock
            theme: testTheme
            mainName: "formSave"
            cancelName: "formCancel"
            mainText: "ui-save"
            problem: form.problem
            onAccepted: form.saved += 1
            onRejected: form.cancelled += 1

            Button {
                objectName: "formAside"
                text: "health-remove"
            }
        }
    }

    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    // A main action that names someone, on a phone 360 points wide (review 96 R96-1).
    SafeDialog {
        id: narrow

        parent: root
        anchors.centerIn: parent
        modal: true
        width: 340

        footer: DialogFoot {
            sioul: mock
            theme: phoneTheme
            mainText: "Retirer Marie-Hélène Lefebvre-Dubois de la maison pour de bon"
            cautious: true
        }
    }

    ConfirmDialog {
        id: question

        sioul: mock
        theme: testTheme
    }

    SignalSpy {
        id: confirmedSpy

        target: question
        signalName: "confirmed"
    }

    // What the page under a dialog would do with the same key (a draft in front).
    property int under: 0

    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        onActivated: root.under += 1
    }

    // A dialog that writes Markdown, in a foot's care.
    SafeDialog {
        id: writing

        property int saved: 0
        property int read: 0
        property var took: []
        // Its button goes off while it saves.
        property bool busyOnce: false

        parent: root
        anchors.centerIn: parent
        modal: true
        width: 380

        contentItem: Column {
            MarkdownField {
                id: writingField

                width: 300
                height: 80
                theme: testTheme
                onFinished: writing.read += 1
            }
            TextArea {
                id: writingPlain

                width: 300
                height: 80
            }
            // Two that say their value only at the end of their typing.
            SpinBox {
                id: writingNumber

                editable: true
                value: 1
            }
            TextField {
                id: writingLine

                property string ended: "old"

                onEditingFinished: ended = text
            }
        }

        footer: DialogFoot {
            id: writingFoot

            sioul: mock
            theme: testTheme
            mainText: "ui-save"
            onAccepted: {
                writing.saved += 1
                writing.took = [writingNumber.value, writingLine.ended]
                if (writing.busyOnce)
                    writingFoot.mainEnabled = false
            }
        }
    }

    TestCase {
        name: "DialogFrame"
        when: windowShown

        function named(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (const kid of item.children || []) {
                const found = named(kid, name)
                if (found)
                    return found
            }
            return item.contentItem && item.contentItem !== item ? named(item.contentItem, name) : null
        }

        // Opened again after its field was typed in: the field has let the focus go, which would
        // raise a phone's keyboard by itself; Escape still cancels it.
        function test_opened_again_no_field_holds_the_focus() {
            for (let time = 0; time < 2; ++time) {
                form.open()
                tryVerify(() => form.opened)
                wait(20)
                verify(!formField.activeFocus, "time " + time)
                formField.forceActiveFocus()
                verify(formField.activeFocus)
                form.close()
                tryVerify(() => !form.visible)
            }
            form.open()
            tryVerify(() => form.opened)
            keyClick(Qt.Key_Escape)
            tryVerify(() => !form.visible)
        }

        function cleanup() {
            form.close()
            narrow.close()
            question.close()
            writing.close()
            writing.saved = 0
            writing.busyOnce = false
            writing.read = 0
            writingFoot.finishes = true
            writingFoot.mainEnabled = true
            root.under = 0
            form.problem = ""
            form.saved = 0
            form.cancelled = 0
            confirmedSpy.clear()
        }

        // Ctrl+Enter, either Enter key, does the dialog's main action from its fields, once; not from
        // Cancel, not while it cannot be pressed nor where it cannot be undone; the page under it hears
        // nothing. A Markdown field in the dialog finishes its own writing first.
        function test_ctrl_enter_finishes_the_dialog() {
            writing.open()
            tryVerify(() => writing.opened)
            writingPlain.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(writing.saved, 1)
            keyClick(Qt.Key_Enter, Qt.ControlModifier | Qt.KeypadModifier)
            compare(writing.saved, 2)
            compare(writingPlain.text, "", "nothing typed")
            keyClick(Qt.Key_Return)
            compare(writing.saved, 2, "Enter alone is a new line")
            writingField.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare([writing.saved, writing.read], [2, 1], "the writing first")
            writingPlain.forceActiveFocus()
            writingFoot.mainEnabled = false
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            writingFoot.mainEnabled = true
            writingFoot.finishes = false
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            writingFoot.finishes = true
            writingFoot.cancelButton.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(writing.saved, 2)
            compare(root.under, 0, "the page under it hears nothing")
            writing.close()
            tryVerify(() => !writing.visible)
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(root.under, 1, "closed: the page's own again")
        }

        // Its button off while it saves: the typing goes on in its field once it is refused.
        function test_a_button_off_while_saving_leaves_the_typing_where_it_was() {
            writing.open()
            tryVerify(() => writing.opened)
            writing.busyOnce = true
            writingPlain.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(writing.saved, 1)
            verify(!writingFoot.mainEnabled)
            verify(writingPlain.activeFocus)
        }

        // The value just typed is saved with the rest; one that stops the action stops the key too.
        function test_ctrl_enter_saves_the_value_just_typed() {
            writing.open()
            tryVerify(() => writing.opened)
            const saved = writing.saved
            writingNumber.contentItem.forceActiveFocus()
            writingNumber.contentItem.selectAll()
            keyClick(Qt.Key_3)
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(writing.took[0], 3)
            writingLine.forceActiveFocus()
            keyClick(Qt.Key_N)
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare([writing.took[1], writing.saved], ["n", saved + 2])
            const stops = () => writingFoot.mainEnabled = false
            writingLine.editingFinished.connect(stops)
            writingLine.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            writingLine.editingFinished.disconnect(stops)
            writingFoot.mainEnabled = true
            compare(writing.saved, saved + 2)
            writing.close()
            tryVerify(() => !writing.visible)
        }

        // A question asked before what cannot be undone takes no such key.
        function test_ctrl_enter_never_answers_a_question() {
            question.open()
            tryVerify(() => question.opened)
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(confirmedSpy.count, 0)
        }

        // The main action filled, Cancel not; both keep the names the dialog gives them; what removes
        // or sets aside at the left; the foot calls the dialog's own acts and never closes it.
        function test_the_foot_s_buttons_and_their_names() {
            form.open()
            tryVerify(() => form.opened)
            const save = named(form.footer, "formSave")
            const cancel = named(form.footer, "formCancel")
            verify(save !== null && cancel !== null, "the names the dialog gave")
            verify(save.highlighted && !cancel.highlighted)
            compare(named(form.footer, "dialogMain"), null, "no other name left")
            const aside = named(form.footer, "formAside")
            verify(aside.mapToItem(form.footer, 0, 0).x < cancel.mapToItem(form.footer, 0, 0).x, "set aside at the left")
            verify(cancel.mapToItem(form.footer, 0, 0).x < save.mapToItem(form.footer, 0, 0).x, "Cancel, then the main action")
            save.clicked()
            compare(form.saved, 1)
            verify(form.opened, "the foot never closes the dialog by itself")
            cancel.clicked()
            compare(form.cancelled, 1)
            verify(form.opened)
        }

        // What went wrong above the buttons, in the warm colour; the buttons move under it.
        function test_what_went_wrong_is_said_above_the_buttons() {
            form.open()
            tryVerify(() => form.opened)
            const line = named(form.footer, "dialogProblem")
            verify(!line.visible)
            const save = named(form.footer, "formSave")
            form.problem = "The file could not be written."
            waitForRendering(form.footer)
            verify(line.visible)
            verify(Qt.colorEqual(line.color, testTheme.warm))
            verify(save.mapToItem(form.footer, 0, 0).y >= line.mapToItem(form.footer, 0, 0).y + line.height, "the buttons under it")
        }

        // Cancel greyed, the accent left to the body, Enter on a focused button.
        function test_cancel_greyed_the_accent_and_enter() {
            form.open()
            tryVerify(() => form.opened)
            const foot = form.footer
            const cancel = named(foot, "formCancel")
            const save = named(foot, "formSave")
            foot.cancelEnabled = false
            verify(!cancel.enabled)
            foot.cancelEnabled = true
            foot.mainAccent = false
            verify(!save.highlighted && !cancel.highlighted, "no accent in the foot")
            foot.mainAccent = true
            save.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(form.saved, 1, "Enter presses the focused main action")
            cancel.forceActiveFocus()
            keyClick(Qt.Key_Enter)
            compare(form.cancelled, 1, "and Cancel")
        }

        // Too long for the two side by side: Cancel on a line above the main action, both at the
        // right, neither past the foot's left edge; a finger's height on a touch screen.
        function test_a_long_main_action_puts_cancel_above_it() {
            narrow.open()
            tryVerify(() => narrow.opened)
            waitForRendering(narrow.footer)
            const foot = narrow.footer
            const act = named(foot, "dialogMain")
            const cancel = named(foot, "dialogCancel")
            verify(foot.pairStacked, "stacked")
            const actAt = act.mapToItem(foot, 0, 0)
            const cancelAt = cancel.mapToItem(foot, 0, 0)
            verify(actAt.x >= 0 && cancelAt.x >= 0, "inside the foot: the act at " + actAt.x + ", Cancel at " + cancelAt.x)
            verify(actAt.x + act.width <= foot.width + 0.5 && cancelAt.x + cancel.width <= foot.width + 0.5, "not past its right edge")
            verify(cancelAt.y + cancel.height <= actAt.y, "Cancel above the act")
            verify(Math.abs(actAt.x + act.width - (cancelAt.x + cancel.width)) < 1, "both at the right")
            compare(act.height, 48)
            compare(cancel.height, 48)
            verify(cancel.highlighted && !act.highlighted, "the accent where it was")
            // Room enough again: side by side.
            foot.mainText = "Retirer"
            waitForRendering(foot)
            verify(!foot.pairStacked)
            verify(Math.abs(named(foot, "dialogCancel").mapToItem(foot, 0, 0).y - named(foot, "dialogMain").mapToItem(foot, 0, 0).y) < 1)
        }

        // A long title goes on to a second line on a phone, whole.
        function test_a_long_title_wraps() {
            form.open()
            tryVerify(() => form.opened)
            const title = named(form.header, "dialogTitle")
            compare(title.text, form.title)
            verify(!title.truncated, "never cut")
            verify(title.lineCount >= 2, "on two lines at 380 points")
        }

        // Before what cannot be undone: Cancel is the default, filled; the act named by what it does,
        // outlined; the act alone confirms.
        function test_a_question_keeps_cancel_as_its_default() {
            question.ask("Delete the folder?", "Everything in it goes too.", "Delete for good")
            tryVerify(() => question.opened)
            const act = named(question.footer, "dialogMain")
            const cancel = named(question.footer, "dialogCancel")
            compare(act.text, "Delete for good")
            verify(cancel.highlighted && !act.highlighted)
            compare(named(question.header, "dialogTitle").text, "Delete the folder?")
            cancel.clicked()
            tryVerify(() => !question.opened)
            compare(confirmedSpy.count, 0)
            question.ask("Delete the folder?", "Everything in it goes too.", "Delete for good")
            tryVerify(() => question.opened)
            act.clicked()
            tryVerify(() => !question.opened)
            compare(confirmedSpy.count, 1)
        }
    }
}
