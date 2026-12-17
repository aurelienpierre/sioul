// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Plus de critères… » in a view's head (ViewHead.qml; docs/qt-quick.md,
// rule 14): one drop-down for a type's rare criteria, after its filters and
// before the sort, the filters' icon before its words, its count once some
// are set, in the selected look. It opens a small list holding the page's
// own fields (its default children), which stays open while they change.
// Without fields of its own, a press asks the page (`wanted`): the page's own
// sheet of criteria opens (Budgets ▸ Mouvements).
//
//     MoreCriteria {
//         sioul: page.sioul
//         theme: page.theme
//         setCount: page.wantsSet
//         PlainComboBox { … }
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: more


    required property var sioul
    required property var theme
    // How many of its criteria are set away from the usual.
    property int setCount: 0
    // The page's fields, one under the other.
    default property alias content: lines.data

    // A press, when it holds no fields: the page opens its own sheet.
    signal wanted

    readonly property bool isSet: more.setCount > 0
    readonly property alias unfolded: list.opened
    // The column its fields lie in (tests reach them there).
    readonly property alias fields: lines
    readonly property string said: more.isSet ? more.sioul.textArgs("view-filter-counted", JSON.stringify({ name: more.sioul.text("view-more-criteria"), n: more.setCount })) : more.sioul.text("ui-search-more")

    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    function fold() {
        list.close()
    }

    function unfold() {
        const at = button.mapToItem(list.parent, 0, button.height)
        list.x = Math.max(list.leftMargin, Math.min(at.x, list.parent.width - list.width - list.rightMargin))
        list.y = at.y + 2
        list.open()
        return list
    }

    DropDown {
        id: button

        objectName: "filter:more"
        anchors.fill: parent
        theme: more.theme
        // The filters' icon (FilterIcons.qml, "more"), named here for the icons' test and tools/bundle-icons.py.
        iconName: "view-filter"
        chosen: more.isSet
        text: more.said
        Accessible.name: more.said
        onClicked: {
            if (lines.children.length === 0)
                more.wanted()
            else if (list.opened)
                list.close()
            else if (Date.now() - list.closedAt > 300)
                more.unfold()
        }
    }

    SafePopup {
        id: list

        property real closedAt: 0

        objectName: "moreCriteriaList"
        parent: Overlay.overlay
        modal: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 8
        width: Math.min(Math.max(lines.implicitWidth + 2 * list.padding, 240), (list.parent ? list.roomWidth : 412) - 2 * list.safeGap)
        onClosed: list.closedAt = Date.now()

        background: Rectangle {
            color: more.theme.surface
            radius: more.theme.radius
            border.color: more.theme.line
        }

        contentItem: ColumnLayout {
            id: lines

            spacing: 6
        }
    }
}
