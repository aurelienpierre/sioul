// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every control a person can reach says what it is (docs/qt-quick.md, "The
// keyboard's focus"; accessibility pass 1, December 2026). The tests of the
// main pages (the Porch, Mail, Tasks, Agenda, Contacts, Notes, Rules) walk
// what the page shows and fail on each control that would reach a screen
// reader with no name in words:
//
//     NameCheck {
//         id: names
//     }
//     …
//     compare(names.unnamed(page), [])
//
// A control: a button of any kind, a row of a list (an ItemDelegate), a
// field, a combo box, a slider, a spin box, anything Tab reaches, anything
// that says it is a button, a link, a box or a tab. Its name, as Qt gives it
// to a screen reader: its `Accessible.name`; else a field's placeholder (as
// qml/style/StyleTextField.qml and StyleTextArea.qml give it, which the
// runner does not load); else a combo box's text, a button's words. A sign
// alone ("×", "⋮", "‹") is no name. What is hidden, of no size or
// `Accessible.ignored` is skipped, as are a control's own inner parts (a
// combo box's or a spin box's text).

import QtQuick

QtObject {
    // Signs that say nothing to a screen reader on their own.
    readonly property var signs: /^[\s×✕✓✔‹›«»◂▸▴▾⋮…+\-–—·•?!⇕↑↓←→=]*$/

    // Whether `item` is a control a person reaches.
    function isControl(item) {
        if (item.activeFocusOnTab === true)
            return true
        // A button of any kind (Button, ToolButton, CheckBox, RadioButton, Switch, ItemDelegate, TabButton…).
        if (typeof item.clicked === "function" && item.pressed !== undefined && item.checkable !== undefined)
            return true
        // A combo box; a slider or a spin box.
        if (item.currentIndex !== undefined && item.displayText !== undefined && item.popup !== undefined)
            return true
        if (item.stepSize !== undefined && item.value !== undefined && item.from !== undefined && item.to !== undefined)
            return true
        const role = item.Accessible.role
        return role === Accessible.Button || role === Accessible.Link || role === Accessible.CheckBox
            || role === Accessible.RadioButton || role === Accessible.PageTab || role === Accessible.ComboBox
    }

    // The name a screen reader is given for `item`, or "".
    function nameOf(item) {
        const said = item.Accessible.name
        if (typeof said === "string" && said.trim() !== "")
            return said
        if (typeof item.placeholderText === "string" && item.placeholderText.trim() !== "")
            return item.placeholderText
        // A field's own text is what is typed in it, never its name.
        const typed = item.cursorPosition !== undefined
        if (!typed && typeof item.displayText === "string" && item.displayText.trim() !== "")
            return item.displayText
        if (!typed && typeof item.text === "string" && item.text.trim() !== "")
            return item.text
        return ""
    }

    // A control's own inner part: the text of a combo box or a spin box.
    function innerPart(item) {
        for (let up = item.parent, steps = 0; up && steps < 3; up = up.parent, ++steps) {
            if (up.contentItem === item && (up.displayText !== undefined || up.valueFromText !== undefined))
                return true
        }
        return false
    }

    // Where an item is, for the message: its objectName, else its type; and its parent's.
    function where(item) {
        const one = i => i ? (i.objectName || String(i).replace(/\(0x[0-9a-f]+.*$/, "").replace(/_QMLTYPE_\d+/, "")) : ""
        return one(item) + " in " + one(item.parent)
    }

    // Each control shown under `root` with no name in words: "where (its words)".
    function unnamed(root) {
        const out = []
        const seen = []
        const walk = item => {
            if (!item || seen.indexOf(item) >= 0)
                return
            seen.push(item)
            if (item.visible === false || item.Accessible.ignored)
                return
            if (item.width > 0 && item.height > 0 && isControl(item) && !innerPart(item)) {
                const name = nameOf(item)
                if (name === "" || signs.test(name))
                    out.push(where(item) + " (" + JSON.stringify(name) + ")")
            }
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                walk(kids[i])
        }
        walk(root)
        return out
    }
}
