// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The screen before the window (storegate.rs; docs/store.md, "At start"),
// shown only when what Sioul keeps on this device is not open yet or plain
// files wait to be sealed. Waiting for the keyring, it says so and goes on by
// itself; **Use a way back…** opens it with what the person kept, or starts
// again from the servers and the other devices. The move shows its progress.
// A first sealing seals nothing until the person has read what is sealed and
// what stays in clear, made a recovery code and said it is kept (required),
// then kept a passphrase or not (optional): only "Seal now" seals, with its
// progress (the field report of 8 December 2026: it sealed first, asked
// after, and nobody knew what). Every field has the fields' menu (Cut, Copy,
// Paste, Select all), the window naming its theme.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import com.aurelienpierre.sioul

ApplicationWindow {
    id: window

    // The ways back shown under "Use a way back…".
    property bool waysShown: false
    // "Start again" asked: what it sets aside said, then confirmed.
    property bool againAsked: false
    // The screen's object (storegate.rs), named `sioul` as the backend is, which the ways back's component takes.
    readonly property var gateObject: sioul
    // The window's theme, which its fields' menus are made from (qml/style/).
    readonly property var theme: gateTheme
    // A first sealing's step: "what" (what is sealed, what stays in clear), "code", "passphrase".
    property string firstStep: "what"
    // The recovery code made in step 1, said kept.
    property bool codeKept: false

    // Asked by a « ? » (ManualButton.qml): what the place says of itself, in the manual's sheet.
    // The guide is not open yet: its sections and its search wait for the window.
    function openManual(button) {
        manualLoader.active = true
        manualLoader.made.openFor(button)
    }

    visible: true
    width: 560
    height: 640
    title: "Sioul"
    color: gateTheme.background

    Theme {
        id: gateTheme

        fieldWords: ({ cut: sioul.text("ui-cut"), copy: sioul.text("ui-copy"), paste: sioul.text("ui-paste"), selectAll: sioul.text("ui-select-all") })
    }

    StoreGate {
        id: sioul

        // Ready: the window opens (closing this one ends its loop, storegate.rs).
        onStageChanged: if (sioul.stage === "ready") window.close()
    }

    Component.onCompleted: sioul.begin()

    Loader {
        id: manualLoader

        // What it holds, once made.
        readonly property var made: manualLoader.item

        active: false
        sourceComponent: Component {
            ManualSheet {
                theme: gateTheme
            }
        }
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        anchors.margins: 24
        contentWidth: availableWidth

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 14

            Label {
                Layout.fillWidth: true
                text: sioul.text("store-gate-title")
                font.pixelSize: 22
                wrapMode: Text.WordWrap
                color: gateTheme.text
            }
            Label {
                objectName: "storeGateSaid"
                Layout.fillWidth: true
                text: sioul.stage === "moving" ? sioul.text("store-gate-moving-help") : sioul.said
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                lineHeight: 1.25
                color: gateTheme.text
            }
            Label {
                visible: sioul.stage === "waiting"
                Layout.fillWidth: true
                text: sioul.text("store-gate-waiting-help")
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: gateTheme.text
            }

            // The move: how far, calmly.
            ProgressBar {
                objectName: "storeGateProgress"
                visible: sioul.stage === "moving"
                Layout.fillWidth: true
                from: 0
                to: Math.max(1, sioul.total)
                value: sioul.done
            }
            Label {
                visible: sioul.stage === "moving"
                Layout.fillWidth: true
                text: sioul.textCounted("store-gate-moving", sioul.total) + "  " + sioul.done + " / " + sioul.total
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: gateTheme.text
            }

            // Waiting, or the key lost: the ways back.
            Button {
                objectName: "storeGateUseWay"
                visible: (sioul.stage === "waiting" || sioul.stage === "lost") && !window.waysShown
                text: sioul.text("store-gate-use-way")
                onClicked: window.waysShown = true
            }
            ColumnLayout {
                visible: (sioul.stage === "waiting" || sioul.stage === "lost") && (window.waysShown || sioul.stage === "lost")
                Layout.fillWidth: true
                spacing: 8

                Label {
                    text: sioul.text("store-gate-passphrase")
                    color: gateTheme.text
                }
                // Which passphrase: the one kept, on its day (the sharing's then, if it was).
                Label {
                    objectName: "storeGatePassphraseSaid"
                    readonly property string kept: sioul.passphraseSaid()

                    visible: kept !== ""
                    Layout.fillWidth: true
                    text: kept
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    color: gateTheme.text
                }
                RowLayout {
                    Layout.fillWidth: true

                    TextField {
                        id: passphrase

                        Layout.fillWidth: true
                        echoMode: TextInput.Password
                        onAccepted: sioul.usePassphrase(passphrase.text)
                    }
                    Button {
                        enabled: passphrase.text !== "" && !sioul.busy
                        text: sioul.text("store-gate-use")
                        onClicked: sioul.usePassphrase(passphrase.text)
                    }
                }
                Label {
                    text: sioul.text("store-gate-code")
                    color: gateTheme.text
                }
                RowLayout {
                    Layout.fillWidth: true

                    TextField {
                        id: code

                        Layout.fillWidth: true
                        font.family: "monospace"
                        onAccepted: sioul.useCode(code.text)
                    }
                    Button {
                        enabled: code.text !== "" && !sioul.busy
                        text: sioul.text("store-gate-use")
                        onClicked: sioul.useCode(code.text)
                    }
                }
                Label {
                    text: sioul.text("store-gate-card-pin")
                    color: gateTheme.text
                }
                RowLayout {
                    Layout.fillWidth: true

                    TextField {
                        id: pin

                        Layout.fillWidth: true
                        echoMode: TextInput.Password
                        onAccepted: sioul.useCard(pin.text)
                    }
                    Button {
                        enabled: pin.text !== "" && !sioul.busy
                        text: sioul.text("store-gate-use-card")
                        onClicked: sioul.useCard(pin.text)
                    }
                }
                Label {
                    objectName: "storeGateAnswer"
                    visible: sioul.answer !== ""
                    Layout.fillWidth: true
                    text: sioul.answer
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    color: gateTheme.warm
                }
                // Without any way back: from the servers and the other devices. Only
                // when the keyring holds no key (never while it is merely locked),
                // and only once what it sets aside is said and confirmed.
                Label {
                    visible: sioul.stage === "lost"
                    Layout.fillWidth: true
                    Layout.topMargin: 10
                    text: sioul.text("store-gate-start-again-help")
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    lineHeight: 1.25
                    color: gateTheme.text
                }
                Button {
                    objectName: "storeGateStartAgain"
                    visible: sioul.stage === "lost" && !window.againAsked
                    enabled: !sioul.busy
                    text: sioul.text("store-gate-start-again")
                    onClicked: window.againAsked = true
                }
                Label {
                    objectName: "storeGateStartAgainConfirm"
                    visible: sioul.stage === "lost" && window.againAsked
                    Layout.fillWidth: true
                    text: sioul.text("store-gate-start-again-confirm")
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    lineHeight: 1.25
                    color: gateTheme.warm
                }
                RowLayout {
                    visible: sioul.stage === "lost" && window.againAsked
                    spacing: 8

                    Button {
                        objectName: "storeGateStartAgainYes"
                        enabled: !sioul.busy
                        text: sioul.text("store-gate-start-again-yes")
                        onClicked: sioul.startAgain()
                    }
                    Button {
                        objectName: "storeGateStartAgainNo"
                        text: sioul.text("store-gate-start-again-no")
                        onClicked: window.againAsked = false
                    }
                }
            }

            // A first sealing, before anything is sealed: what, then the code, then a passphrase.
            ColumnLayout {
                objectName: "storeFirst"
                visible: sioul.stage === "first"
                Layout.fillWidth: true
                spacing: 12

                Label {
                    Layout.fillWidth: true
                    text: window.firstStep === "what" ? sioul.text("store-first-title") : window.firstStep === "code" ? sioul.text("store-first-code-title") : sioul.text("store-first-passphrase-title")
                    font.bold: true
                    wrapMode: Text.WordWrap
                    color: gateTheme.text
                }
                Repeater {
                    model: window.firstStep === "what" ? ["store-first-what", "store-first-plain", "store-first-steps"] : window.firstStep === "code" ? ["store-first-code-help"] : ["store-first-passphrase-help"]

                    Label {
                        required property string modelData

                        Layout.fillWidth: true
                        text: sioul.text(modelData)
                        textFormat: Text.PlainText
                        wrapMode: Text.WordWrap
                        lineHeight: 1.25
                        color: gateTheme.text
                    }
                }
                // Step 1: the code, made, shown once, with Copy, Save as file… and Print….
                WaysBack {
                    id: firstCode

                    objectName: "storeFirstCode"
                    visible: window.firstStep === "code"
                    codeOnly: true
                    Layout.fillWidth: true
                    sioul: window.gateObject
                    theme: gateTheme
                    onCodeChanged: window.codeKept = false
                }
                WrapCheckBox {
                    objectName: "storeFirstCodeKept"
                    visible: window.firstStep === "code" && firstCode.code !== ""
                    enabled: firstCode.proven
                    checked: window.codeKept
                    Layout.fillWidth: true
                    text: sioul.text("store-first-code-kept")
                    onToggled: window.codeKept = checked
                }
                // Step 2: a passphrase, if wanted.
                WaysBack {
                    id: firstPassphrase

                    objectName: "storeFirstPassphrase"
                    visible: window.firstStep === "passphrase"
                    passphraseOnly: true
                    Layout.fillWidth: true
                    sioul: window.gateObject
                    theme: gateTheme
                }
                Label {
                    objectName: "storeFirstAnswer"
                    visible: sioul.answer !== ""
                    Layout.fillWidth: true
                    text: sioul.answer
                    textFormat: Text.PlainText
                    wrapMode: Text.WordWrap
                    color: gateTheme.warm
                }
                RowLayout {
                    spacing: 8

                    Button {
                        objectName: "storeFirstBack"
                        visible: window.firstStep !== "what"
                        text: sioul.text("store-first-back")
                        onClicked: window.firstStep = window.firstStep === "passphrase" ? "code" : "what"
                    }
                    Button {
                        objectName: "storeFirstNext"
                        visible: window.firstStep !== "passphrase"
                        highlighted: true
                        // The code's step goes on only once the code is made and said kept.
                        enabled: window.firstStep === "what" || (firstCode.code !== "" && firstCode.proven && window.codeKept)
                        text: sioul.text("store-first-next")
                        onClicked: {
                            if (window.firstStep === "what") {
                                window.firstStep = "code"
                            } else if (sioul.confirmCode()) {
                                window.firstStep = "passphrase"
                            }
                        }
                    }
                    Button {
                        objectName: "storeFirstSeal"
                        visible: window.firstStep === "passphrase"
                        highlighted: true
                        enabled: !sioul.busy && firstPassphrase.settled
                        text: sioul.text("store-first-seal")
                        // A passphrase typed and not kept yet is kept first; refused, nothing is sealed.
                        onClicked: {
                            if (firstPassphrase.keepTyped())
                                sioul.seal()
                        }
                    }
                }
            }

            // The first sealing done: the ways back offered once, then the window.
            WaysBack {
                visible: sioul.stage === "offer"
                addOnly: true
                Layout.fillWidth: true
                sioul: window.gateObject
                theme: gateTheme
            }
            Button {
                objectName: "storeGateOpen"
                visible: sioul.stage === "offer" || sioul.stage === "failed"
                highlighted: true
                text: sioul.text(sioul.stage === "failed" ? "ui-close" : "store-gate-open")
                onClicked: window.close()
            }
        }
    }
}
