// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A domain's mark (card-unity, 24 December 2026): the domains' disc of the filter's icon, cut
// in one part per domain said, each in its domain's colour (Theme.qml, `areaColour`: the
// Week's), in the order Sioul writes them (work, admin, household, leisure), clockwise from
// the top. « Travail » alone: a full disc in work's colour; « Loisirs, Travail »: two halves.
// Nothing known: nothing drawn (the pill keeps its grey icon, Pill.qml). The pill's word says
// the domains beside it: the colour is never the only sign. One small item, drawn again only
// when the domains or the theme's colours change.

import QtQuick

Canvas {
    id: mark

    // The window's colours (Theme.qml).
    required property var theme
    // The domains said, by their ids, in any order; an id the theme does not know is left out.
    property var domains: []
    // Their colours, in the order drawn.
    readonly property var parts: mark.theme.areaIds.filter(a => (mark.domains || []).indexOf(a) >= 0).map(a => String(mark.theme.areaColour(a)))

    objectName: "areaMark"
    implicitWidth: 16
    implicitHeight: 16
    Accessible.ignored: true

    onPartsChanged: mark.requestPaint()
    onAvailableChanged: mark.requestPaint()
    Component.onCompleted: mark.requestPaint()
    onWidthChanged: mark.requestPaint()
    onHeightChanged: mark.requestPaint()
    onPaint: {
        const ctx = mark.getContext("2d")
        ctx.reset()
        const n = mark.parts.length
        if (n === 0)
            return
        const cx = mark.width / 2
        const cy = mark.height / 2
        const r = Math.min(mark.width, mark.height) / 2 - 1
        for (let i = 0; i < n; ++i) {
            const from = -Math.PI / 2 + i * 2 * Math.PI / n
            ctx.beginPath()
            ctx.moveTo(cx, cy)
            ctx.arc(cx, cy, r, from, from + 2 * Math.PI / n, false)
            ctx.closePath()
            ctx.fillStyle = mark.parts[i]
            ctx.fill()
        }
    }
}
