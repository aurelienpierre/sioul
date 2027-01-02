// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one foot of a dialog (docs/qt-quick.md, "The look of each kind of
// thing", rule 15): what removes or sets aside at the left (Remove, Not
// today), written inside it; Cancel, then the main action, at the right, in
// that order on every system (Qt's DialogButtonBox orders them as each
// system does, and the dialogs changed order from one to the next). The main
// action is the one button filled with the accent, and its words say what it
// does (Save, Send, Add a calendar), never "OK". Too narrow for one line (a
// phone), what is at the left goes on a line above, at the left still.
//
//     footer: DialogFoot {
//         sioul: form.sioul
//         theme: form.theme
//         mainText: form.sioul.text("ui-save")
//         onAccepted: form.save()      // the page closes the dialog when it is done
//         onRejected: form.close()
//
//         Button { text: form.sioul.text("health-remove"); onClicked: … }
//     }
//
// Unlike a DialogButtonBox given as the footer, it never closes the dialog by
// itself: a save that fails keeps the form, and says why, open.

import QtQuick
import QtQuick.Controls.Basic

Pane {
    id: foot

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The main action's words: what it does. None: no main action (a dialog that only informs).
    property string mainText: ""
    // The main action can be taken now.
    property bool mainEnabled: true
    // Cancel's words: "Cancel" unless a dialog has better ones ("Close", once nothing is left to cancel).
    property string cancelText: foot.sioul.text("ui-cancel")
    // A Cancel at all.
    property bool cancels: true
    // Cancel can be pressed now (not while what it would leave is under way).
    property bool cancelEnabled: true
    // Cancel is the default, the accent on it rather than on the main action: a question asked
    // once before something that cannot be undone (ConfirmDialog.qml).
    property bool cautious: false
    // The main action carries the accent; off where the dialog's body holds the act to take
    // first (the vault's passkey), never to give it to Cancel (that is `cautious`).
    property bool mainAccent: true
    // Ctrl+Enter, from any of the dialog's fields, does the main action ("finished": the keyboard's
    // grammar, docs/qt-quick.md). Never where what it does cannot be undone, though its accent says
    // nothing of it: such a dialog says false; a `cautious` one never does.
    property bool finishes: true
    // What went wrong, said above the buttons, in the warm colour; "" for nothing.
    property string problem: ""
    // The two buttons' objectNames, for a dialog's own tests ("dialogMain" and "dialogCancel" unless it names them).
    property string mainName: "dialogMain"
    property string cancelName: "dialogCancel"
    // What removes or sets aside, at the left.
    default property alias aside: asideRow.data
    // The two at the right, for a page's tests and pictures.
    readonly property alias mainButton: mainButton
    readonly property alias cancelButton: cancelButton
    // Cancel and the main action side by side, as wide as their words.
    readonly property real pairWidth: (cancelButton.visible ? cancelButton.implicitWidth : 0) + (mainButton.visible ? mainButton.implicitWidth : 0) + (cancelButton.visible && mainButton.visible ? foot.theme.labelGap : 0)
    // Too narrow for the two side by side (a main action that names someone, a phone at 360
    // points): Cancel goes on a line above the main action, both at the right, each at most as
    // wide as the foot, never past its left edge (review 96 R96-1).
    readonly property bool pairStacked: cancelButton.visible && mainButton.visible && foot.pairWidth > foot.availableWidth
    // What is at the left side by side, as wide as its words.
    readonly property real asideWide: {
        const wides = Array.from(asideRow.children).filter(a => a.visible).map(a => a.implicitWidth > 0 ? a.implicitWidth : a.width).filter(w => w > 0)
        return wides.reduce((sum, w) => sum + w, 0) + Math.max(0, wides.length - 1) * foot.theme.labelGap
    }
    // Too narrow for one line: what is at the left goes above.
    readonly property bool stacked: foot.asideWide > 0 && foot.asideWide + foot.theme.gap + rightRow.implicitWidth > foot.availableWidth
    // Where the buttons start: under what went wrong, when something did.
    readonly property real buttonsTop: problemLine.visible ? problemLine.height + foot.theme.rowGap : 0

    // The keyboard is on one of the foot's buttons.
    readonly property bool activeFocusInside: {
        for (let item = foot.Window.activeFocusItem; item; item = item.parent)
            if (item === foot)
                return true
        return false
    }

    // The main action.
    signal accepted
    // Cancel.
    signal rejected

    padding: foot.theme.cardPadding
    topPadding: foot.theme.rowGap

    background: Item {}

    // A modal dialog's shortcut is heard alone: Qt keeps those under it quiet. On Cancel, or on what
    // stands at the left, the key is left to nobody.
    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        enabled: foot.visible && foot.finishes && !foot.cautious && foot.mainEnabled && foot.mainText !== "" && (!foot.activeFocusInside || mainButton.activeFocus)
        onActivated: {
            // A word a dead key or a phone's keyboard still holds is in its field first.
            Qt.inputMethod.commit()
            // A number box or a line read at the end of its typing ends it as it loses the keyboard,
            // as under a click on the button; what it says may stop the action.
            const field = foot.Window.activeFocusItem
            mainButton.forceActiveFocus()
            if (foot.mainEnabled)
                foot.accepted()
            // The dialog still open, for what it says is wrong: the typing goes on where it was. The
            // button may be off while it saves: the keyboard is then on nothing, or on the foot.
            if (field && mainButton.visible && (foot.Window.activeFocusItem === null || foot.activeFocusInside))
                field.forceActiveFocus()
        }
    }

    contentItem: Item {
        implicitWidth: foot.asideWide + (foot.asideWide > 0 ? foot.theme.gap : 0) + rightRow.implicitWidth
        implicitHeight: foot.buttonsTop + (foot.stacked ? asideRow.implicitHeight + foot.theme.rowGap + rightRow.implicitHeight : Math.max(asideRow.implicitHeight, rightRow.implicitHeight))

        Label {
            id: problemLine

            objectName: "dialogProblem"
            visible: foot.problem !== ""
            width: parent.width
            text: foot.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: foot.theme.warm
        }
        // On as many lines as they need: none past the foot's edge. Words that may be longer than a
        // phone's foot are a WrapButton's, `width: Math.min(implicitWidth, parent.width)`.
        Flow {
            id: asideRow

            objectName: "dialogAside"
            x: 0
            width: Math.min(Math.ceil(foot.asideWide), foot.availableWidth)
            y: foot.buttonsTop + (foot.stacked ? 0 : Math.round((parent.height - foot.buttonsTop - height) / 2))
            spacing: foot.theme.labelGap
        }
        Grid {
            id: rightRow

            x: parent.width - width
            y: foot.buttonsTop + (foot.stacked ? asideRow.height + foot.theme.rowGap : Math.round((parent.height - foot.buttonsTop - height) / 2))
            columns: foot.pairStacked ? 1 : 2
            columnSpacing: foot.theme.labelGap
            rowSpacing: foot.theme.rowGap
            horizontalItemAlignment: Grid.AlignRight
            layoutDirection: Qt.LeftToRight

            Button {
                id: cancelButton

                objectName: foot.cancelName
                width: Math.min(implicitWidth, foot.availableWidth)
                visible: foot.cancels
                enabled: foot.cancelEnabled
                highlighted: foot.cautious
                text: foot.theme.plain(foot.cancelText)
                onClicked: foot.rejected()
                Keys.onReturnPressed: foot.rejected()
                Keys.onEnterPressed: foot.rejected()

                // A finger's height on a touch screen (review 96 R96-5).
                Binding on implicitHeight {
                    when: foot.theme.touch
                    value: 48
                    restoreMode: Binding.RestoreBindingOrValue
                }
            }
            Button {
                id: mainButton

                objectName: foot.mainName
                width: Math.min(implicitWidth, foot.availableWidth)
                visible: foot.mainText !== ""
                enabled: foot.mainEnabled
                highlighted: foot.mainAccent && !foot.cautious
                text: foot.theme.plain(foot.mainText)
                onClicked: foot.accepted()
                Keys.onReturnPressed: foot.accepted()
                Keys.onEnterPressed: foot.accepted()

                Binding on implicitHeight {
                    when: foot.theme.touch
                    value: 48
                    restoreMode: Binding.RestoreBindingOrValue
                }
            }
        }
    }
}
