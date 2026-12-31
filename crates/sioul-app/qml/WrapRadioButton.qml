// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A radio button whose sentence wraps, as WrapCheckBox.qml's does. Give it
// Layout.fillWidth (or a width) where it sits.

import QtQuick
import QtQuick.Controls.Basic

RadioButton {
    id: box

    contentItem: Text {
        leftPadding: box.indicator && !box.mirrored ? box.indicator.width + box.spacing : 0
        rightPadding: box.indicator && box.mirrored ? box.indicator.width + box.spacing : 0
        text: box.text
        textFormat: Text.PlainText
        font: box.font
        color: box.palette.windowText
        wrapMode: Text.Wrap
        verticalAlignment: Text.AlignVCenter
    }
}
