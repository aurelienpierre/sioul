// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// S/MIME certificates, folded: who each names, its authority, what that authority
// checked, until when it is valid, its fingerprint; and « Ne plus garder ce certificat »
// on one kept here (one of yours is set aside instead). Used by a message's full head and by Accounts ▸ Encryption.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Fold {
    id: details

    // [{fingerprint, holder, lines, kept, yours}] (`view::CertificateView`).
    property var certificates: []
    // One no longer kept: what shows it reads again.
    signal forgotten

    readonly property ActsOff acts: ActsOff {
        sioul: details.sioul
    }
    property string problem: ""

    ColumnLayout {
        spacing: 12

        Repeater {
            model: details.certificates

            delegate: ColumnLayout {
                id: certificate

                required property var modelData

                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: certificate.modelData.holder
                    textFormat: Text.PlainText
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    color: details.theme.text
                }
                Repeater {
                    model: certificate.modelData.lines

                    delegate: Label {
                        id: line

                        required property string modelData

                        Layout.fillWidth: true
                        text: line.modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                        color: details.theme.muted
                        font.pixelSize: 13
                    }
                }
                Button {
                    objectName: "certificateForget"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    visible: certificate.modelData.kept
                    text: details.sioul.text(certificate.modelData.yours ? "smime-remove-yours" : "smime-forget")
                    onClicked: details.acts.act("smime-forget", { fingerprint: certificate.modelData.fingerprint }, () => "{}", answer => {
                        details.problem = answer.problem || ""
                        if (!answer.problem)
                            details.forgotten()
                    })
                }
            }
        }
        Label {
            visible: details.problem !== ""
            Layout.fillWidth: true
            text: details.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: details.theme.warm
        }
    }
}
