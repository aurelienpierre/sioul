// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's TextSpacing (cpp/textspacing.h), stood in for the QML tests:
// its two properties, and nothing done with them, its one edit, and the text written. With it, a test loads a
// file that imports the window's module for that type alone (TaskPanel.qml).

import QtQml

QtObject {
    property var document: null
    property real spacing: 1

    function replace(field, start, end, text) {
        if (end > start)
            field.remove(start, end)
        field.insert(start, text)
    }

    // The document's own characters are out of QML's reach: those of `given` around what
    // changed since, as they were.
    function written(field, given) {
        const now = field.text
        const was = given.replace(/\u00a0/g, " ")
        let head = 0
        while (head < now.length && head < was.length && now[head] === was[head])
            head += 1
        let tail = 0
        while (tail < now.length - head && tail < was.length - head && now[now.length - 1 - tail] === was[was.length - 1 - tail])
            tail += 1
        return given.slice(0, head) + now.slice(head, now.length - tail) + given.slice(given.length - tail)
    }
}
