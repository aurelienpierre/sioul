// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A dialog drawn over the whole window (Overlay.overlay), kept inside its
// safe area: never under Android's navigation buttons or its status bar,
// nor a notch, whichever side they are on (a phone held sideways has its
// buttons beside), the usual small gap within it (review of 4c77d0c, L9).
// The overlay covers the system bars too; Qt pushes a popup inside its
// margins and shrinks it when it is taller or wider (QQuickPopupPositioner),
// so a long form keeps its buttons in view and scrolls. Every dialog over
// the window is one of these, or a SafePopup: a check in Rust holds it
// (tests/safe_area.rs).

import QtQuick
import QtQuick.Controls.Basic

Dialog {
    id: safe

    // The window's safe area, as the overlay knows it (Qt 6.9 and later).
    readonly property var safeArea: safe.parent ? safe.parent.SafeArea.margins : null
    // Kept between the dialog and the window's edges, inside that area.
    property real safeGap: 8
    // The window less its safe area: what a dialog's own width and height
    // are kept within (Qt pushes a popup inside its margins, but shrinks only
    // a size it did not set).
    readonly property real roomWidth: safe.parent ? safe.parent.width - (safe.safeArea ? safe.safeArea.left + safe.safeArea.right : 0) : 800
    readonly property real roomHeight: safe.parent ? safe.parent.height - (safe.safeArea ? safe.safeArea.top + safe.safeArea.bottom : 0) : 800

    // It takes the keyboard's focus when it opens: Escape, and a phone's Back,
    // cancel it (Qt's dialogs take Android's Back only while they hold the
    // focus: SafePopup.qml), rather than reaching the page under it.
    focus: true
    // What held the focus in it lets it go as it closes: kept, a field would raise a phone's
    // keyboard the next time it opens (docs/qt-quick.md, "The focus and a phone's keyboard").
    // Back to its content where that declares `focus` for its keys, as at the first opening.
    property bool contentHolds: false
    Component.onCompleted: safe.contentHolds = safe.contentItem !== null && safe.contentItem.focus
    onClosed: {
        if (safe.contentHolds) {
            safe.contentItem.focus = true
        } else if (safe.background) {
            safe.background.focus = true
            safe.background.focus = false
        }
    }

    // A phone's keyboard up over a small screen (one held sideways): the room left for the form between
    // its title and its buttons. Under a field's height and its label's, the title goes; where that is
    // not enough, the buttons too, back at the form's end, once it is scrolled there, and as the
    // keyboard is put away. The field being typed in is never the one that gives way.
    readonly property real fieldRoom: 76
    readonly property bool keyboardUp: safe.safeArea !== null && safe.safeArea.bottom > 100
    readonly property real formRoom: safe.roomHeight - 2 * safe.safeGap - safe.topPadding - safe.bottomPadding - (safe.footer ? safe.footer.implicitHeight : 0)
    readonly property bool titleAway: safe.keyboardUp && safe.formRoom - (safe.header ? safe.header.implicitHeight : 0) < safe.fieldRoom && !safe.typedIn(safe.header)
    // Only for a form longer than its room, which a drag to its end then gives back its buttons.
    readonly property bool footAway: safe.titleAway && safe.formRoom < safe.fieldRoom && !safe.atEnd && safe.scrolling !== null && safe.scrolling.contentHeight > safe.formRoom + (safe.footer ? safe.footer.implicitHeight : 0) && !safe.typedIn(safe.footer)
    // What scrolls in it, when its form does; scrolled to its end since the keyboard went to this field.
    readonly property Flickable scrolling: (safe.contentItem as Flickable) ?? (safe.contentItem as ScrollView)?.contentItem as Flickable ?? safe.scrollIn(safe.contentItem)
    property bool atEnd: false

    // The form's own scrolling area, laid in the content rather than being it; a list beside
    // fields is one of the form's parts, never the form.
    function scrollIn(content): Flickable {
        for (const child of content ? content.children : []) {
            const area = (child as Flickable) ?? (child as ScrollView)?.contentItem as Flickable
            if (area && !(area instanceof ListView))
                return area
        }
        return null
    }

    // The keyboard is in `part`, its title or its foot.
    function typedIn(part): bool {
        for (let at = safe.parent ? safe.parent.Window.activeFocusItem : null; at; at = at.parent)
            if (at === part)
                return true
        return false
    }
    readonly property Item typing: safe.parent ? safe.parent.Window.activeFocusItem : null
    onTypingChanged: safe.atEnd = false
    onKeyboardUpChanged: safe.atEnd = false

    readonly property Connections scrolled: Connections {
        target: safe.scrolling

        function onMovementEnded() {
            if (safe.keyboardUp && safe.scrolling.atYEnd)
                safe.atEnd = true
        }
    }
    readonly property Binding titleShown: Binding {
        target: safe.header
        property: "visible"
        value: false
        when: safe.titleAway && safe.header !== null
        restoreMode: Binding.RestoreBindingOrValue
    }
    readonly property Binding footShown: Binding {
        target: safe.footer
        property: "visible"
        value: false
        when: safe.footAway && safe.footer !== null
        restoreMode: Binding.RestoreBindingOrValue
    }

    topMargin: (safe.safeArea ? safe.safeArea.top : 0) + safe.safeGap
    bottomMargin: (safe.safeArea ? safe.safeArea.bottom : 0) + safe.safeGap
    leftMargin: (safe.safeArea ? safe.safeArea.left : 0) + safe.safeGap
    rightMargin: (safe.safeArea ? safe.safeArea.right : 0) + safe.safeGap
}
