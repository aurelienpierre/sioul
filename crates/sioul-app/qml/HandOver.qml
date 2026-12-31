// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Hand over… » in a project's menu (docs/projects.md, "Handing a project over"): one page for
// someone who helps. Two things to say, to whom and what is asked; the rest folded: the steps
// handed to them, what the page holds, the papers to send, and the page as it reads. Then by mail,
// as a PDF among the letters, or its text copied. Nothing is sent from here. Read and written off
// the window's thread (`actOff` "hand-over", `handover.rs`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: hand

    required property var sioul
    required property var theme
    required property var window
    property string project: ""
    // What the card shows (`handover::read`); null until it is read.
    property var about: null
    // Whom it is for: {uri, label, mail}; null for nobody yet.
    property var helper: null
    property string ask: ""
    // Ticked: the parts by id, the steps by UID, the papers by address.
    property var parts: []
    property var handed: []
    property var going: []
    property bool hide: false
    // The page's words, read when its fold opens; "" once something changed.
    property string page: ""
    property bool working: false
    property string problem: ""

    readonly property ActsOff acts: ActsOff {
        sioul: hand.sioul
    }

    // Contacts completed by name, in the shape an AddressField asks.
    readonly property var names: ({
            completions: typed => {
                const words = String(typed).trim().toLowerCase()
                const found = words === "" || !hand.about ? [] : hand.about.contacts.filter(c => c.label.toLowerCase().indexOf(words) >= 0)
                return JSON.stringify(found.slice(0, 8).map(c => c.label))
            }
        })

    function begin(project) {
        hand.project = project
        hand.about = null
        hand.problem = ""
        hand.page = ""
        hand.working = false
        hand.acts.act("hand-over", { verb: "read", project: project }, () => hand.sioul.handOver ? hand.sioul.handOver(JSON.stringify({ verb: "read", project: project })) : "{}", answer => {
            if (!answer.contacts) {
                hand.sioul.status = answer.problem || ""
                return
            }
            hand.about = answer
            // Set by hand: a name typed for the last project no longer follows this one. The helper after it.
            toField.text = answer.to ? answer.to.label : ""
            hand.helper = answer.to || null
            hand.parts = answer.parts.filter(p => p.on).map(p => p.id)
            hand.hide = answer.hide === true
            hand.handed = []
            hand.going = []
            hand.open()
        })
    }

    function ticked(list, id, on) {
        return on ? list.concat([id]) : list.filter(x => x !== id)
    }

    function asked(verb, more) {
        return Object.assign({
            verb: verb,
            project: hand.project,
            to: hand.helper ? hand.helper.uri : "",
            name: hand.helper ? hand.helper.label : "",
            ask: hand.ask,
            parts: hand.parts.concat(hand.hide ? ["hide-numbers"] : []).join("+"),
            handed: hand.handed,
            going: hand.going
        }, more || {})
    }

    function send(verb, more, then) {
        const asked = hand.asked(verb, more)
        hand.acts.act("hand-over", asked, () => hand.sioul.handOver ? hand.sioul.handOver(JSON.stringify(asked)) : "{}", then)
    }

    // The page's words, as the ticks stand.
    function read(then) {
        hand.send("text", {}, answer => {
            hand.page = answer.text || ""
            hand.problem = answer.problem || ""
            if (then && hand.page !== "")
                then()
        })
    }

    function copy() {
        hand.read(() => {
            copied.text = hand.page
            copied.selectAll()
            copied.copy()
            hand.sioul.status = hand.sioul.text("hand-copied")
        })
    }

    function make(mail) {
        if (hand.helper === null || hand.working)
            return
        hand.working = true
        hand.problem = ""
        hand.send("make", { mail: mail }, answer => {
            hand.working = false
            hand.problem = answer.problem || ""
            if ((answer.letter || "") === "")
                return
            hand.close()
            hand.sioul.status = hand.problem !== "" ? hand.problem : answer.said || hand.sioul.status
            if ((answer.draft || "") !== "")
                hand.window.openDraft(answer.draft)
            else
                hand.window.openLetter(answer.letter)
        })
    }

    // Something changed: the page shown is read again.
    function changed() {
        hand.page = ""
        if (pageFold.open)
            hand.read(null)
    }

    onHelperChanged: hand.changed()
    onAskChanged: hand.changed()
    onPartsChanged: hand.changed()
    onHandedChanged: hand.changed()
    onGoingChanged: hand.changed()
    onHideChanged: hand.changed()

    objectName: "handOver"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, (parent ? hand.roomWidth : 560) - 2 * hand.theme.gap)

    header: DialogHead {
        sioul: hand.sioul
        theme: hand.theme
        title: hand.about ? hand.sioul.textWith("hand-over-title", "title", hand.about.title) : ""
        onCloseAsked: hand.close()
    }

    // By mail, or as a PDF for someone without an address.
    readonly property bool mails: hand.helper !== null && hand.helper.mail !== ""

    footer: DialogFoot {
        sioul: hand.sioul
        theme: hand.theme
        problem: hand.problem
        mainName: "handMail"
        mainText: hand.sioul.text(hand.helper === null || hand.mails ? "hand-mail" : "hand-pdf")
        mainEnabled: hand.helper !== null && !hand.working
        onAccepted: hand.make(hand.mails)
        onRejected: hand.close()

        Button {
            objectName: "handPdf"
            visible: hand.helper === null || hand.mails
            enabled: hand.helper !== null && !hand.working
            text: hand.sioul.text("hand-pdf")
            ToolTip.visible: hovered
            ToolTip.delay: 600
            ToolTip.text: hand.sioul.text("hand-pdf-letter-help")
            Accessible.description: hand.sioul.text("hand-pdf-letter-help")
            onClicked: hand.make(false)
        }
        Button {
            objectName: "handCopy"
            enabled: hand.about !== null
            text: hand.sioul.text("hand-copy")
            onClicked: hand.copy()
        }
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: hand.theme.rowGap

            TextEdit {
                id: copied

                visible: false
            }
            Label {
                Layout.fillWidth: true
                text: hand.sioul.text("hand-to")
                color: hand.theme.muted
                font.pixelSize: 13
            }
            AddressField {
                id: toField

                objectName: "handTo"
                Layout.fillWidth: true
                sioul: hand.names
                theme: hand.theme
                Accessible.name: hand.sioul.text("hand-to")
                Accessible.description: hand.sioul.text("hand-to-help")
                onPicked: toField.text = toField.text.replace(/[,\s]+$/, "")
                // One card, by its name as it is listed.
                onTextChanged: {
                    const name = toField.text.replace(/[,\s]+$/, "").toLowerCase()
                    hand.helper = hand.about && name !== "" ? hand.about.contacts.find(c => c.label.toLowerCase() === name) || null : null
                }
            }
            Label {
                objectName: "handToLine"
                Layout.fillWidth: true
                text: hand.helper === null && toField.text.trim() !== "" && !toField.activeFocus ? hand.sioul.textWith("hand-to-unknown", "name", toField.text.trim()) : hand.helper !== null && !hand.mails ? hand.sioul.text("hand-mail-none") : hand.sioul.text("hand-to-help")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: hand.theme.muted
                font.pixelSize: 13
            }
            Label {
                Layout.fillWidth: true
                Layout.topMargin: hand.theme.rowGap
                text: hand.sioul.text("hand-ask")
                color: hand.theme.muted
                font.pixelSize: 13
            }
            // One of the ready sentences, or typed.
            PlainComboBox {
                id: askBox

                objectName: "handAsk"
                Layout.fillWidth: true
                editable: true
                model: hand.about ? [1, 2, 3, 4].map(n => hand.sioul.text("dossier-ask-" + n)) : []
                Accessible.name: hand.sioul.text("hand-ask")
                onEditTextChanged: hand.ask = askBox.editText
                onModelChanged: hand.ask = askBox.editText
            }

            Fold {
                objectName: "handStepsFold"
                visible: hand.about !== null && hand.about.steps.length > 0
                Layout.fillWidth: true
                Layout.topMargin: hand.theme.rowGap
                theme: hand.theme
                title: hand.sioul.text("hand-steps")

                ColumnLayout {
                    spacing: 0

                    Label {
                        Layout.fillWidth: true
                        text: hand.sioul.text("hand-steps-help")
                        wrapMode: Text.Wrap
                        color: hand.theme.muted
                        font.pixelSize: 13
                    }
                    Repeater {
                        model: hand.about ? hand.about.steps : []

                        delegate: Tick {
                            required property var modelData

                            objectName: "handStep"
                            text: modelData.words
                            checked: hand.handed.indexOf(modelData.uid) >= 0
                            onToggled: hand.handed = hand.ticked(hand.handed, modelData.uid, checked)
                        }
                    }
                }
            }
            Fold {
                objectName: "handPartsFold"
                Layout.fillWidth: true
                theme: hand.theme
                title: hand.sioul.text("hand-parts")

                ColumnLayout {
                    spacing: 0

                    Repeater {
                        model: hand.about ? hand.about.parts : []

                        delegate: Tick {
                            required property var modelData

                            objectName: "handPart_" + modelData.id
                            text: modelData.name
                            checked: hand.parts.indexOf(modelData.id) >= 0
                            // One part at least: none ticked would say every part.
                            enabled: !checked || hand.parts.length > 1
                            onToggled: hand.parts = hand.ticked(hand.parts, modelData.id, checked)
                        }
                    }
                    Tick {
                        objectName: "handHide"
                        Layout.topMargin: hand.theme.rowGap
                        text: hand.sioul.text("hand-hide-numbers")
                        checked: hand.hide
                        onToggled: hand.hide = checked
                    }
                }
            }
            Fold {
                objectName: "handPapersFold"
                visible: hand.about !== null && hand.about.papers.length > 0
                Layout.fillWidth: true
                theme: hand.theme
                title: hand.sioul.text("hand-papers")

                ColumnLayout {
                    spacing: 0

                    Repeater {
                        model: hand.about ? hand.about.papers : []

                        delegate: Tick {
                            required property var modelData

                            objectName: "handPaper"
                            text: modelData.words
                            checked: hand.going.indexOf(modelData.uri) >= 0
                            onToggled: hand.going = hand.ticked(hand.going, modelData.uri, checked)
                        }
                    }
                }
            }
            Fold {
                id: pageFold

                objectName: "handPageFold"
                Layout.fillWidth: true
                theme: hand.theme
                title: hand.sioul.text("hand-page")
                onOpenChanged: {
                    if (open && hand.page === "")
                        hand.read(null)
                }

                Label {
                    objectName: "handPage"
                    text: hand.page
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: hand.theme.text
                }
            }
        }
    }

    // A tick whose words wrap: a step's title is as long as it is.
    component Tick: CheckBox {
        id: tick

        Layout.fillWidth: true
        contentItem: Label {
            leftPadding: tick.indicator.width + tick.spacing
            text: tick.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            verticalAlignment: Text.AlignVCenter
            color: hand.theme.text
            opacity: tick.enabled ? 1 : 0.6
        }
    }
}
