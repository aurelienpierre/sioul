// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A domain's mark (card-unity, 24 December 2026; drawn again on 28 December 2026, the owner's
// decision of 22 December: « the disc keeps its three wedges and « Ménage » is its centre »): a
// disc whose ring is cut in one wedge per domain said among work, admin and leisure, in that
// order clockwise from the top, each in its domain's colour (Theme.qml, `areaColour`: the
// Week's), and « Ménage », when said, a disc at its centre. « Travail » alone: a full disc in
// work's colour; « Loisirs, Travail »: two halves. A gap of the ground's colour between the
// parts and a thin edge around them keep the parts apart at 16 points. Drawn as vectors
// (QtQuick.Shapes), sharp at any scale and on any screen. Nothing known: nothing drawn (the
// pill keeps its grey icon, Pill.qml). The pill's word says the domains beside it: the colour
// is never the only sign.

import QtQuick
import QtQuick.Shapes

Item {
    id: mark

    // The window's colours (Theme.qml).
    required property var theme
    // The domains said, by their ids, in any order; an id the theme does not know is left out.
    property var domains: []
    // What the mark stands on: its gaps are drawn in it.
    property color ground: mark.theme.surface
    // The ring's wedges' colours, in the order drawn: work, admin, leisure.
    readonly property var parts: ["work", "admin", "leisure"].filter(a => (mark.domains || []).indexOf(a) >= 0).map(a => String(mark.theme.areaColour(a)))
    // The centre's colour, « Ménage » said; "" none.
    readonly property string centre: (mark.domains || []).indexOf("household") >= 0 ? String(mark.theme.areaColour("household")) : ""

    readonly property real side: Math.min(mark.width, mark.height)
    readonly property real cx: mark.width / 2
    readonly property real cy: mark.height / 2
    readonly property real radius: Math.max(0, mark.side / 2 - mark.edgeWidth / 2)
    // The centre's radius: room for a ring around it.
    readonly property real inner: mark.radius * (mark.parts.length > 0 ? 0.44 : 0.62)
    readonly property real gapWidth: Math.max(1, mark.side / 14)
    readonly property real edgeWidth: Math.max(0.75, mark.side / 22)

    objectName: "areaMark"
    implicitWidth: 16
    implicitHeight: 16
    Accessible.ignored: true

    // Wedge `i` of the ring: its colour, or nothing past the wedges said.
    function wedgeColour(i: int): color {
        return i < mark.parts.length ? mark.parts[i] : "transparent"
    }
    function wedgeStart(i: int): real {
        return -90 + i * 360 / Math.max(1, mark.parts.length)
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        // The ring's three wedges at most, each from the centre; a gap of the ground between
        // two (one alone needs none).
        ShapePath {
            fillColor: mark.wedgeColour(0)
            strokeColor: mark.parts.length > 1 ? mark.ground : "transparent"
            strokeWidth: mark.gapWidth
            joinStyle: ShapePath.RoundJoin
            startX: mark.cx
            startY: mark.cy
            PathAngleArc {
                centerX: mark.cx
                centerY: mark.cy
                radiusX: mark.radius
                radiusY: mark.radius
                startAngle: mark.wedgeStart(0)
                sweepAngle: mark.parts.length > 0 ? 360 / mark.parts.length : 0
                moveToStart: false
            }
            PathLine {
                x: mark.cx
                y: mark.cy
            }
        }
        ShapePath {
            fillColor: mark.wedgeColour(1)
            strokeColor: mark.parts.length > 1 ? mark.ground : "transparent"
            strokeWidth: mark.gapWidth
            joinStyle: ShapePath.RoundJoin
            startX: mark.cx
            startY: mark.cy
            PathAngleArc {
                centerX: mark.cx
                centerY: mark.cy
                radiusX: mark.radius
                radiusY: mark.radius
                startAngle: mark.wedgeStart(1)
                sweepAngle: mark.parts.length > 1 ? 360 / mark.parts.length : 0
                moveToStart: false
            }
            PathLine {
                x: mark.cx
                y: mark.cy
            }
        }
        ShapePath {
            fillColor: mark.wedgeColour(2)
            strokeColor: mark.parts.length > 2 ? mark.ground : "transparent"
            strokeWidth: mark.gapWidth
            joinStyle: ShapePath.RoundJoin
            startX: mark.cx
            startY: mark.cy
            PathAngleArc {
                centerX: mark.cx
                centerY: mark.cy
                radiusX: mark.radius
                radiusY: mark.radius
                startAngle: mark.wedgeStart(2)
                sweepAngle: mark.parts.length > 2 ? 360 / mark.parts.length : 0
                moveToStart: false
            }
            PathLine {
                x: mark.cx
                y: mark.cy
            }
        }
        // « Ménage », the centre, with a gap of the ground around it when a ring is there.
        ShapePath {
            fillColor: mark.centre !== "" ? mark.centre : "transparent"
            strokeColor: mark.centre !== "" && mark.parts.length > 0 ? mark.ground : "transparent"
            strokeWidth: mark.gapWidth
            startX: mark.cx + mark.inner
            startY: mark.cy
            PathAngleArc {
                centerX: mark.cx
                centerY: mark.cy
                radiusX: mark.inner
                radiusY: mark.inner
                startAngle: 0
                sweepAngle: mark.centre !== "" ? 360 : 0
            }
        }
        // A thin edge around what is drawn, the window's own line colour.
        ShapePath {
            fillColor: "transparent"
            strokeColor: mark.parts.length > 0 ? mark.theme.edge : mark.centre !== "" ? mark.theme.edge : "transparent"
            strokeWidth: mark.edgeWidth
            startX: mark.cx + (mark.parts.length > 0 ? mark.radius : mark.inner)
            startY: mark.cy
            PathAngleArc {
                centerX: mark.cx
                centerY: mark.cy
                radiusX: mark.parts.length > 0 ? mark.radius : mark.inner
                radiusY: mark.parts.length > 0 ? mark.radius : mark.inner
                startAngle: 0
                sweepAngle: mark.parts.length > 0 || mark.centre !== "" ? 360 : 0
            }
        }
    }
}
