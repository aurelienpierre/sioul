// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The small button that opens a page's settings, at the end of its first
// row. How long text reads is Settings ▸ Display's alone (24 November 2026: the
// "Aa" this button also was, in Notes, is gone).

import QtQuick
import QtQuick.Controls.Basic

ToolButton {
    id: button

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The page whose settings it opens: "tasks", "mail", "agenda"… (the core's
    // `settings::for_view`).
    property string view: ""
    // A line under the page's settings, read each time its panel opens (a function giving
    // the line, or null): the Sites page's web engine (SitesPage.qml's `engineLine`).
    property var about: null

    icon.name: "settings-configure"
    icon.color: button.theme.text
    display: AbstractButton.IconOnly
    ToolTip.visible: button.hovered
    ToolTip.text: button.sioul.text("ui-settings")
    ToolTip.delay: 300
    Accessible.name: ToolTip.text
    onClicked: button.show(true)

    // Its settings panel opened (made the first time), or closed.
    function show(open) {
        if (open) {
            if (panel.item === null)
                panel.setSource("SettingsPanel.qml", { sioul: button.sioul, theme: button.theme, view: button.view, about: button.about })
            panel.item.open()
        } else if (panel.item !== null) {
            panel.item.close()
        }
    }

    // For the window's images: the panel scrolled to one of its settings.
    function scrollTo(key) {
        const shown = panel.item as SettingsPanel
        if (shown !== null)
            shown.scrollTo(key)
    }

    // For the window's images: one of the panel's parts, by its objectName, or null;
    // `shown`, the first one shown.
    function part(name, shown) {
        const within = item => {
            for (let i = 0; i < item.children.length; i++) {
                const child = item.children[i]
                if (child.objectName === name && (shown !== true || child.visible))
                    return child
                const found = within(child)
                if (found !== null)
                    return found
            }
            return null
        }
        return panel.item === null ? null : within(panel.item.contentItem)
    }

    // For the window's images: the panel floats over the page, out of its picture.
    // For the window's images: the first part of that objectName shown, at the top of the panel.
    function reveal(name) {
        const shown = panel.item as SettingsPanel
        if (shown !== null)
            shown.scrollToItem(button.part(name, true))
    }

    function grab(path) {
        if (panel.item !== null)
            panel.item.contentItem.grabToImage(result => result.saveToFile(path))
    }

    // The panel (SettingsPanel.qml), made the first time it opens: each page
    // has this button, and the panel is long to make.
    Loader {
        id: panel

        Binding {
            target: panel.item
            when: panel.item !== null
            property: "view"
            value: button.view
        }
    }
}
