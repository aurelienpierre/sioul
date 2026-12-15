// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The weather in the status line, in one colour, a button of the line
// (LineButton.qml): now, then hour by hour for the next two hours, each as an
// icon and a temperature (now alone when the window is narrow), the line's
// room kept for the rest; a tip says what they are. On a click, the next four
// hours, then the parts of the days to come, and where the data comes from.
// Without a place, a quiet icon that offers to choose one.
// The air beside it (docs/weather.md): in the line, its band in two words
// only while the hours to come ask for an easy ride (moderate and beyond),
// never on a narrow window; in the pop-up, its word beside each hour and
// part of a day, a calm line for cycling, and the switch that hides it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LineButton {
    id: applet

    required property var sioul
    // Its pop-up under it, the line at the window's top (a computer's title bar); else above it.
    property bool below: false
    readonly property var shown: applet.sioul.forecast ? JSON.parse(applet.sioul.forecast) : null
    readonly property var now: applet.shown && applet.shown.view.now ? applet.shown.view.now : null
    // The next two hours beside now, when the window has room for them (a
    // title bar shares its width with the window's buttons); the rest on a click.
    readonly property var hours: applet.now && !applet.compact && applet.Window.width >= (applet.below ? 1200 : 900) ? applet.shown.view.hours.slice(0, 2) : []
    property bool choosing: false
    readonly property var places: applet.sioul.placesFound ? JSON.parse(applet.sioul.placesFound) : []
    // The air quality asked for (`[weather] air_quality`, on unless set off).
    readonly property bool airOn: applet.shown === null || applet.shown.air_on !== false
    // The air over the hour under way and the next four; null without it.
    readonly property var air: applet.airOn && applet.shown && applet.shown.view.air ? applet.shown.view.air : null
    // Said in the line itself only when it asks for an easy ride, where there is room.
    readonly property bool airSaid: applet.air !== null && applet.air.matters && !applet.compact
    // The pop-up, once made (for the tests and the window's images).
    readonly property var popup: popupLoader.item

    // For the window's images: the forecast open, then as an image.
    function openForecast() {
        applet.choosing = false
        applet.openPopup()
    }

    function grab(path) {
        popupLoader.item.contentItem.grabToImage(result => result.saveToFile(path))
    }

    function openPopup() {
        popupLoader.active = true
        popupLoader.item.open()
    }

    // Its icon and the temperature, narrow too.
    display: AbstractButton.TextBesideIcon
    icon.name: applet.now ? applet.now.icon : "weather-none-available-symbolic"
    text: applet.now ? applet.now.temperature : ""
    name: applet.now ? [applet.now].concat(applet.hours).map(s => s.label + ": " + s.words + ", " + s.temperature).join("; ") + (applet.air ? ". " + applet.air.line : "") : applet.sioul.text("weather-choose")
    tip: applet.now ? applet.sioul.textWith(applet.hours.length > 0 ? "weather-tip-hours" : "weather-tip", "place", applet.shown.place) + "\n" + applet.now.words + (applet.air ? "\n" + applet.air.line : "") : applet.sioul.text("weather-choose")
    menuOpen: popupLoader.item !== null && (popupLoader.item as Popup).opened
    onChosen: {
        applet.choosing = applet.shown === null
        applet.openPopup()
    }

    contentItem: RowLayout {
        spacing: 4

        Label {
            visible: applet.hours.length > 0
            text: applet.now ? applet.now.label : ""
            textFormat: Text.PlainText
            font.pixelSize: 11
            color: applet.theme.muted
        }
        Icon {
            iconName: applet.icon.name
            color: applet.theme.muted
            size: 16
        }
        Label {
            visible: applet.text !== ""
            text: applet.text
            textFormat: Text.PlainText
            color: applet.theme.muted
            font.features: { "tnum": 1 }
        }
        // Hour by hour: its time, small, then the same icon and temperature.
        Repeater {
            model: applet.hours

            delegate: RowLayout {
                id: hour

                required property var modelData

                Layout.leftMargin: 8
                spacing: 3

                Label {
                    text: hour.modelData.label
                    textFormat: Text.PlainText
                    font.pixelSize: 11
                    font.features: { "tnum": 1 }
                    color: applet.theme.muted
                }
                Icon {
                    iconName: hour.modelData.icon
                    color: applet.theme.muted
                    size: 14
                }
                Label {
                    text: hour.modelData.temperature
                    textFormat: Text.PlainText
                    color: applet.theme.muted
                    font.features: { "tnum": 1 }
                }
            }
        }
        // The air, in two words, while it asks for an easy ride.
        Label {
            objectName: "airShort"
            visible: applet.airSaid
            Layout.leftMargin: 8
            text: applet.air ? applet.air.short : ""
            textFormat: Text.PlainText
            font.pixelSize: 11
            color: applet.theme.muted
        }
    }

    // Made the first time it opens, its rows with it.
    Loader {
        id: popupLoader

        active: false
        sourceComponent: Popup {
            id: popup

            y: applet.below ? applet.height + 6 : -height - 6
            x: Math.min(0, applet.parent ? applet.parent.width - applet.x - width : 0)
            // Wider with the air's words beside each hour, never wider than the window.
            width: Math.min(applet.air ? 420 : 360, Math.max(280, applet.Window.width - 16))
            padding: 12
            modal: false
            // Escape, and a phone's Back, close it first (SafePopup.qml).
            focus: true
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            onClosed: applet.choosing = false

            background: Rectangle {
                color: applet.theme.surface
                radius: applet.theme.radius
                border.color: applet.theme.line
            }

            contentItem: ColumnLayout {
                spacing: 6

                // The forecast.
                ColumnLayout {
                    visible: !applet.choosing && applet.shown !== null
                    Layout.fillWidth: true
                    spacing: 4

                    Label {
                        Layout.fillWidth: true
                        text: applet.shown ? applet.shown.place : ""
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.weight: Font.DemiBold
                        color: applet.theme.text
                    }
                    Repeater {
                        model: applet.shown ? (applet.now ? [applet.now] : []).concat(applet.shown.view.hours).concat(applet.shown.view.parts) : []

                        delegate: RowLayout {
                            id: slot

                            required property var modelData

                            Layout.fillWidth: true
                            spacing: 8

                            Label {
                                Layout.preferredWidth: applet.air ? 130 : 150
                                text: slot.modelData.label
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: applet.theme.muted
                            }
                            Icon {
                                iconName: slot.modelData.icon
                                color: applet.theme.text
                                size: 16
                                tip: slot.modelData.words
                            }
                            Label {
                                Layout.fillWidth: true
                                text: slot.modelData.temperature
                                textFormat: Text.PlainText
                                color: applet.theme.text
                                font.features: { "tnum": 1 }
                            }
                            Label {
                                text: slot.modelData.rain
                                textFormat: Text.PlainText
                                color: applet.theme.muted
                                font.features: { "tnum": 1 }
                            }
                            // The air then, in a word; over a part of a day, its worst hour's.
                            Label {
                                objectName: "airWord"
                                visible: applet.air !== null
                                Layout.preferredWidth: 84
                                text: slot.modelData.air || ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 11
                                color: applet.theme.muted
                            }
                        }
                    }
                    Label {
                        visible: applet.shown !== null && applet.now === null
                        text: applet.sioul.text("weather-none")
                        color: applet.theme.muted
                    }
                    // The air over the next hours, for cycling, in one calm line.
                    Label {
                        objectName: "airLine"
                        visible: applet.air !== null
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: applet.air ? applet.air.line : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: applet.theme.text
                    }
                    // What sets it, while it asks for an easy ride.
                    Label {
                        objectName: "airMostly"
                        visible: applet.air !== null && applet.air.matters && applet.air.mostly !== ""
                        Layout.fillWidth: true
                        text: applet.air ? applet.air.mostly : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 11
                        color: applet.theme.muted
                    }
                    Label {
                        objectName: "airNone"
                        visible: applet.airOn && applet.air === null && applet.now !== null
                        Layout.fillWidth: true
                        text: applet.sioul.text("air-none")
                        wrapMode: Text.Wrap
                        color: applet.theme.muted
                    }
                    // Credited where shown, as its licence asks.
                    Label {
                        Layout.topMargin: 4
                        text: "<a href=\"https://open-meteo.com/\">" + applet.theme.escaped(applet.shown ? applet.shown.credit : "") + "</a>"
                        textFormat: Text.RichText
                        font.pixelSize: 11
                        color: applet.theme.muted
                        linkColor: applet.theme.muted
                        onLinkActivated: link => Qt.openUrlExternally(link)
                    }
                    // Credited where shown, as the air's licences ask.
                    Label {
                        visible: applet.air !== null
                        Layout.fillWidth: true
                        text: "<a href=\"https://open-meteo.com/en/docs/air-quality-api\">" + applet.theme.escaped(applet.air ? applet.air.credit : "") + "</a>"
                        textFormat: Text.RichText
                        wrapMode: Text.Wrap
                        font.pixelSize: 11
                        color: applet.theme.muted
                        linkColor: applet.theme.muted
                        onLinkActivated: link => Qt.openUrlExternally(link)
                    }
                    // The one place of this setting: where the air is shown.
                    WrapCheckBox {
                        id: airSwitch

                        objectName: "airSwitch"
                        Layout.fillWidth: true
                        text: applet.sioul.text("air-show")
                        checked: applet.airOn
                        onToggled: {
                            applet.sioul.setWeatherAir(airSwitch.checked)
                            // The setting says, as written: back to it.
                            airSwitch.checked = Qt.binding(() => applet.airOn)
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: applet.sioul.text("air-privacy")
                        wrapMode: Text.Wrap
                        font.pixelSize: 11
                        color: applet.theme.muted
                    }
                    Button {
                        flat: true
                        text: applet.sioul.text("weather-change")
                        onClicked: applet.choosing = true
                    }
                }

                // Choosing a place: a name, then the place among its namesakes.
                ColumnLayout {
                    visible: applet.choosing || applet.shown === null
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        text: applet.sioul.text("weather-choose")
                        font.weight: Font.DemiBold
                        color: applet.theme.text
                    }
                    TextField {
                        id: placeName

                        Layout.fillWidth: true
                        placeholderText: applet.sioul.text("weather-search")
                        onAccepted: {
                            if (placeName.text.trim() !== "")
                                applet.sioul.findPlaces(placeName.text.trim())
                        }
                    }
                    Repeater {
                        model: Array.isArray(applet.places) ? applet.places : []

                        delegate: ItemDelegate {
                            id: found

                            required property var modelData

                            Layout.fillWidth: true
                            text: applet.theme.plain(found.modelData.name).replace(/&/g, "&&")
                            onClicked: {
                                applet.sioul.setWeatherPlace(found.modelData.name, found.modelData.latitude, found.modelData.longitude)
                                applet.choosing = false
                                popup.close()
                            }
                        }
                    }
                    Label {
                        visible: !Array.isArray(applet.places) && applet.places.error !== undefined
                        Layout.fillWidth: true
                        text: Array.isArray(applet.places) ? "" : applet.places.error || ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: applet.theme.warm
                    }
                    Label {
                        Layout.fillWidth: true
                        text: applet.sioul.text("weather-privacy")
                        wrapMode: Text.Wrap
                        font.pixelSize: 11
                        color: applet.theme.muted
                    }
                }
            }
        }
    }
}
