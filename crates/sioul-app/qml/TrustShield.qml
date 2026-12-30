// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// How far an open message's origin is proven (the mail rows' design, accepted
// 16 December 2026, questions 30 to 33): the shield of the confidence ladder
// after the sender's name, filling from its foot (nothing, the server, the
// domain, the author), in one ink, never green, never a tick. A check that
// failed on arrival strikes it through and says « Non confirmé » after it,
// muted, without a banner. A usurped message has none: « Usurpé » says it.
// Encrypted, a lock after it; « Chiffré » is a fact apart, never a step.
// Its words are its accessible name and its tooltip; the full head writes
// them beside it (`words`). Never on a list's row.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

RowLayout {
    id: shield

    required property var sioul
    required property var theme
    // "unknown", "server", "domain", "author" (`trust::Origin`); "" for none.
    property string origin: ""
    // What proved an author: "smime" for a certificate; "" for an OpenPGP key.
    property string authorBy: ""
    // The domain whose check failed on arrival; "" for most.
    property string unconfirmed: ""
    property bool encrypted: false
    // Usurped: no shield at all.
    property bool usurped: false
    // Its words beside it (the full head); else « Non confirmé » alone, which is not ordinary.
    property bool words: false
    // The ladder's step, 0 to 3.
    readonly property int grade: ["unknown", "server", "domain", "author"].indexOf(shield.origin)
    // Its words: the step's, or « Non confirmé ».
    readonly property string said: shield.unconfirmed !== "" ? shield.sioul.text("trust-unconfirmed") : shield.origin !== "" ? shield.sioul.text("trust-origin-" + shield.origin + (shield.origin === "author" && shield.authorBy !== "" ? "-" + shield.authorBy : "")) : ""

    objectName: "trustShield"
    visible: !shield.usurped && (shield.origin !== "" || shield.unconfirmed !== "")
    spacing: 4

    Icon {
        objectName: "trustShieldMark"
        iconName: shield.unconfirmed !== "" ? "sioul-trust-failed" : "sioul-trust-" + Math.max(0, shield.grade)
        size: 16
        tip: shield.unconfirmed !== "" ? shield.said + "\n" + shield.sioul.textWith("trust-unconfirmed-why", "domain", shield.unconfirmed) : shield.said
    }
    Label {
        objectName: "trustShieldWords"
        visible: shield.words || shield.unconfirmed !== ""
        text: shield.said
        textFormat: Text.PlainText
        font.pixelSize: 13
        color: shield.theme.muted
    }
    Icon {
        objectName: "trustShieldLock"
        visible: shield.encrypted
        iconName: "document-encrypted"
        size: 14
        tip: shield.sioul.text("trust-encrypted")
    }
    Label {
        visible: shield.encrypted && shield.words
        text: shield.sioul.text("trust-encrypted")
        textFormat: Text.PlainText
        font.pixelSize: 13
        color: shield.theme.muted
    }
}
