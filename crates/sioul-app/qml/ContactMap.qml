// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// OpenStreetMap, with a pin for each place given; a click on a pin says
// whose it is. Tiles come from this device's own relay (`tiles`, made by
// sioul-sync's tiles), which asks the server set in the Contacts settings
// (OpenStreetMap's by default) through Sioul's HTTP door, by name (Sioul and
// its site): Qt's map reaches the loopback alone. Only what is in view, never
// ahead (no prefetching: the tile policy forbids it), kept by Qt's cache;
// Qt's own lookup of map providers is turned off. Made only once the relay
// runs (`tiles` not empty): the plugin reads its address once.
// Still (`still`), it is a small map that neither pans nor zooms: an event's
// place (EventCard.qml). Its attribution in its corner, a tap opening the
// licence's page.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtLocation
import QtPositioning

MapView {
    id: view

    required property var theme
    // The relay's address, "http://127.0.0.1:<port>/<token>/": the map adds "<z>/<x>/<y>.png".
    property string tiles: ""
    // [{ key, name, address, lat, lon }].
    property var pins: []
    property string chosen: ""
    // A small map of one place: neither panned nor zoomed, at `zoomOne`.
    property bool still: false
    property real zoomOne: 15
    // OpenStreetMap's contributors, as their licence asks, in your language.
    property string attribution: "© OpenStreetMap contributors"

    signal pinClicked(string key)

    // Every pin in view: the map centred on them, as close as they allow.
    function fit() {
        // Asked a moment later (`Qt.callLater`): the map may have gone meanwhile with its page.
        if (!view || !view.map || view.pins.length === 0)
            return
        if (view.pins.length === 1) {
            view.map.center = QtPositioning.coordinate(view.pins[0].lat, view.pins[0].lon)
            view.map.zoomLevel = view.zoomOne
            return
        }
        let shape = QtPositioning.rectangle()
        const lats = view.pins.map(p => p.lat)
        const lons = view.pins.map(p => p.lon)
        shape = QtPositioning.rectangle(QtPositioning.coordinate(Math.max(...lats), Math.min(...lons)), QtPositioning.coordinate(Math.min(...lats), Math.max(...lons)))
        view.map.visibleRegion = shape
        view.map.zoomLevel = Math.min(view.map.zoomLevel - 0.3, 16)
    }

    map.plugin: Plugin {
        name: "osm"

        PluginParameter {
            name: "osm.useragent"
            value: "Sioul (https://sioul.aurelienpierre.com/)"
        }
        // Only the tiles in view: none fetched ahead.
        PluginParameter {
            name: "osm.mapping.prefetching_style"
            value: "NoPrefetching"
        }
        PluginParameter {
            name: "osm.mapping.providersrepository.disabled"
            value: true
        }
        PluginParameter {
            name: "osm.mapping.custom.host"
            value: view.tiles
        }
    }
    // The map of the tile server set: the plugin's custom one.
    map.activeMapType: {
        const types = view.map.supportedMapTypes
        for (let i = 0; i < types.length; ++i)
            if (types[i].style === MapType.CustomMap)
                return types[i]
        return types.length > 0 ? types[0] : view.map.activeMapType
    }
    // Still: no pan, no zoom (the map's own handlers off); its attribution still opens its page.
    map.enabled: !view.still
    map.zoomLevel: 5
    map.center: QtPositioning.coordinate(46.6, 2.4)
    onPinsChanged: Qt.callLater(view.fit)
    onWidthChanged: Qt.callLater(view.fit)
    Component.onCompleted: Qt.callLater(view.fit)

    MapItemView {
        parent: view.map
        model: view.pins

        delegate: MapQuickItem {
            id: marker

            required property var modelData

            coordinate: QtPositioning.coordinate(marker.modelData.lat, marker.modelData.lon)
            anchorPoint.x: pin.width / 2
            anchorPoint.y: pin.height

            sourceItem: Item {
                id: pin

                width: 22
                height: 30

                Rectangle {
                    width: 22
                    height: 22
                    radius: 11
                    color: view.chosen === marker.modelData.key ? view.theme.warm : view.theme.accent
                    border.color: view.theme.surface
                    border.width: 2
                }
                Rectangle {
                    x: 9
                    y: 20
                    width: 4
                    height: 10
                    color: view.chosen === marker.modelData.key ? view.theme.warm : view.theme.accent
                }
                ToolTip.visible: hover.hovered
                ToolTip.text: view.theme.plain(marker.modelData.name + "\n" + marker.modelData.address)
                ToolTip.delay: 200

                HoverHandler {
                    id: hover
                }
                TapHandler {
                    onTapped: view.pinClicked(marker.modelData.key)
                }
            }
        }
    }

    // OpenStreetMap's contributors, as their licence asks.
    Label {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 2
        padding: 2
        text: view.attribution
        textFormat: Text.PlainText
        font.pixelSize: 10
        color: "#333333"
        background: Rectangle {
            color: "#ccffffff"
        }

        TapHandler {
            cursorShape: Qt.PointingHandCursor
            onTapped: Qt.openUrlExternally("https://www.openstreetmap.org/copyright")
        }
    }
}
