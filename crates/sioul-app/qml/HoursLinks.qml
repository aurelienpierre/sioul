// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Beside the source of a card's hours (OpeningHours.qml), never a row of
// their own: "See its page", the record's page on the State's directory's
// site, and "Its site", the office's own (decided 15 December 2026: no link
// to report a mistake, since only the office can change its record). Shown
// only when there is one; each opens in the system's browser.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Flow {
    id: links

    required property var sioul
    required property var theme
    // The record's page and the office's site, https; "" for none.
    property string page: ""
    property string site: ""
    // The object names' start, so that each part's links are told apart.
    property string prefix: "openingHours"

    visible: links.page !== "" || links.site !== ""
    spacing: 4

    Button {
        objectName: links.prefix + "Page"
        visible: links.page !== ""
        flat: true
        text: links.sioul.text("hours-see-page")
        font.pixelSize: 12
        icon.name: "internet-services"
        icon.color: links.theme.text
        ToolTip.visible: hovered
        ToolTip.text: links.page
        ToolTip.delay: 400
        Accessible.description: links.page
        onClicked: Qt.openUrlExternally(links.page)
    }
    Button {
        objectName: links.prefix + "Site"
        visible: links.site !== ""
        flat: true
        text: links.sioul.text("hours-own-site")
        font.pixelSize: 12
        icon.name: "internet-services"
        icon.color: links.theme.text
        ToolTip.visible: hovered
        ToolTip.text: links.site
        ToolTip.delay: 400
        Accessible.description: links.site
        onClicked: Qt.openUrlExternally(links.site)
    }
}
