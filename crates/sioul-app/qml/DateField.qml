// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A date, typed as 2026-10-05 or picked from a month: the calendar button or
// Alt+Down opens the month, a click on a day closes it, a click outside keeps
// the date and Esc gives back the earlier one, as ClockField's panel does. Under
// the field on a computer, the focus left in the field; a bottom sheet on a touch
// screen, with no soft keyboard. Tab goes past the button: the field does all it
// does. Beside an hour (`hourField`), a day picked moves on to that hour.
//
// On a touch screen the field has no input mask. A phone's keyboard takes back what it believes it
// typed and writes it again: a mask keeps its dashes and its places when that is taken out, so the
// digits written again fell in other places and some were lost. There the text stays as it was typed
// until the field is left, and `read` finds the date in it: digits alone, or with what separates them.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: field

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The window's words, for the month arrows' names; without them, the month alone.
    property var sioul: null
    // Month and day names in Sioul's language.
    property var locale: Qt.locale()
    // "2026-10-05"; "--10-05" while `yearless`.
    property string date: ""
    // The date its form holds, in a list of one, where the form keeps what is typed and the field
    // stays: followed each time its form is read again, so that a date refused is put back too. A
    // binding on `date` ends at the first digit typed.
    property var given: []
    // Typed in since the keyboard came: the digits that follow are still to come, even where those
    // there already read as a day ("2026-11-15" on the way to "2026-10-15").
    property bool typed: false
    // Its form was read again meanwhile: shown once the field is left.
    property bool waiting: false
    // Nothing, or a day that exists: what a form that keeps each digit may keep. Half typed over, a
    // date has its form and is no day ("2026-19-15").
    function settled(): bool {
        return !/[0-9]/.test(field.date) || field.isDay(field.date)
    }
    // The keyboard brought to it, as by Tab.
    function enter(): void {
        text.forceActiveFocus(Qt.TabFocusReason)
    }
    // A day that exists, written whole.
    function isDay(said): bool {
        const parts = /^([0-9]{4}|-)-([0-9]{2})-([0-9]{2})$/.exec(said)
        if (parts === null)
            return false
        // A day without its year: any leap year's.
        const day = new Date(Date.UTC(parts[1] === "-" ? 2000 : Number(parts[1]), Number(parts[2]) - 1, Number(parts[3])))
        return day.getUTCMonth() === Number(parts[2]) - 1 && day.getUTCDate() === Number(parts[3])
    }
    // The text on a touch screen, as it was typed.
    property string raw: ""
    // Emptied on a touch screen, its form not told yet: a phone's keyboard takes the date selected
    // out before it writes the first digit over it. Told once the field is left empty.
    property bool untold: false
    // What the field shows: never rewritten under a phone's keyboard.
    readonly property string shown: field.sheet && field.typed ? field.raw : field.date
    // What was typed as a date, whole or on its way ("202810" is "2028-10"); "" without a digit.
    // Year, month, day in this order. Digits too many stay, without dashes: no reader then takes
    // the day at their start. `left`: nothing more comes, and a month on one digit is whole, as is
    // the day after it (« 2028-1-5 »).
    function read(typed, left = false): string {
        const groups = String(typed).match(/[0-9]+/g)
        if (groups === null)
            return ""
        const before = field.yearless ? "--" : ""
        const places = field.yearless ? 2 : 3
        const digits = groups.join("")
        const year = field.yearless ? 0 : 4
        if (digits.length > year + 4)
            return before + digits
        const split = before + [digits.slice(0, year), digits.slice(year, year + 2), digits.slice(year + 2)].filter(part => part !== "").join("-")
        // Eight digits that are no day year first, and are one day first (« 31/10/2026 »): that day,
        // as the inventory reads them.
        if (digits.length === 8 && !field.yearless && !field.isDay(split)) {
            const turned = [digits.slice(4), digits.slice(2, 4), digits.slice(0, 2)].join("-")
            // Of a year one types today: a day that is none (« 2011-02-29 ») is not one of the year 229.
            if (/^(19|20)/.test(turned) && field.isDay(turned))
                return turned
        }
        if (groups.length === places) {
            if (left && groups[places - 2].length === 1)
                for (const at of [places - 2, places - 1])
                    groups[at] = groups[at].padStart(2, "0")
            return before + groups.join("-")
        }
        return split
    }
    // The field is left, or Enter typed: what was typed is read whole, and an emptied date is told.
    function finish(): void {
        if (!field.sheet || !field.typed)
            return
        const whole = field.read(field.raw, true)
        const fuller = whole !== field.date && field.isDay(whole)
        const emptied = field.untold && field.date === ""
        field.untold = false
        if (fuller)
            field.date = whole
        if (fuller || emptied)
            field.edited()
    }
    function follow(): void {
        if (!Array.isArray(field.given) || field.given.length === 0)
            return
        field.waiting = text.activeFocus && field.typed
        if (!field.waiting)
            field.date = field.given[0] || ""
    }
    // A day and a month alone, the year left out ("--05-12", as a vCard's birthday may say it):
    // the mask holds no year, a day picked gives its day and month (card-unity step 13b).
    property bool yearless: false
    // The first place a digit is typed in: after the mask's two dashes while `yearless`.
    readonly property int firstPlace: field.yearless ? 2 : 0
    // What the date is, for a screen reader: the field's own name, "" where its form gives none.
    property string name: ""
    // The calendar button's name, said on hover and to screen readers.
    property string pickLabel: ""
    // The month shown by the picker (month 0 is January).
    property int shownYear: 2026
    // The month the picker shows, 0 for January, in `shownYear`.
    property int shownMonth: 0
    // The ClockField beside this date, if any (EventDialog, the task form): a day picked moves on to it.
    property var hourField: null
    // The date when the month opened, for Esc.
    property string earlier: ""
    // Fingers rather than a mouse: a bottom sheet with no keyboard.
    readonly property bool sheet: field.theme.touch === true
    // The month's popup, once made (null until it first opens), and whether it shows.
    readonly property Popup monthPopup: pickerMaker.item as Popup
    readonly property bool monthOpen: field.monthPopup !== null && field.monthPopup.visible

    // The date was typed or picked: the form saves it.
    signal edited

    // A number on two digits, "05".
    function pad(n) {
        return n < 10 ? "0" + n : String(n)
    }

    // A date as 2026-10-05; as --10-05 while `yearless`.
    function iso(d) {
        return (field.yearless ? "-" : d.getFullYear()) + "-" + field.pad(d.getMonth() + 1) + "-" + field.pad(d.getDate())
    }

    // A month arrow's name, for a screen reader and its tip: "Previous month:
    // September 2026" (`step` -1), "Next month: November 2026" (+1).
    function arrowName(step) {
        const month = new Date(field.shownYear, field.shownMonth + step, 1).toLocaleDateString(field.locale, "MMMM yyyy")
        return field.sioul ? field.sioul.textWith(step < 0 ? "date-month-previous" : "date-month-next", "month", month) : month
    }

    function openMonth() {
        // A date not whole yet (being typed, emptied, or a day that is none) opens on today's
        // month: read as it stood, it gave no year at all, and the month opened on January 1900.
        // A day without its year opens on its month of this year.
        const whole = /^--[0-9]{2}-[0-9]{2}$/.test(field.date) ? new Date().getFullYear() + field.date.slice(1) : field.date
        const typed = /^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(whole) ? new Date(whole + "T12:00:00") : null
        const shown = typed !== null && !isNaN(typed.getTime()) && typed.getFullYear() >= 1900 ? typed : new Date(Date.now() + (field.sioul && typeof field.sioul.zoneOffset === "function" ? field.sioul.zoneOffset(Date.now() / 1000) + new Date(Date.now()).getTimezoneOffset() * 60000 : 0))
        field.shownYear = shown.getFullYear()
        field.shownMonth = shown.getMonth()
        field.earlier = field.date
        // A phone's keyboard comes with the focus, and comes back with it when the sheet closes.
        if (field.sheet)
            text.focus = false
        else
            text.forceActiveFocus()
        pickerMaker.active = true
        field.monthPopup.open()
    }

    // Esc: the earlier date back, the month closed.
    function cancelMonth() {
        if (field.date !== field.earlier) {
            field.typed = false
            field.date = field.earlier
            field.edited()
        }
        field.monthPopup.close()
    }

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight

    // The typed text's mask: while a date is typed or held, none on an empty field at rest.
    // Qt says a new mask as an edit of the text (`textEdited`), which is not the person's:
    // `masking` keeps it from the date.
    property bool masking: false
    function remask() {
        const mask = field.sheet ? "" : text.activeFocus || /[0-9]/.test(field.date) ? (field.yearless ? "--99-99" : "9999-99-99") : ""
        if (text.inputMask.replace(/;.*$/, "") === mask)
            return
        field.masking = true
        text.inputMask = mask
        field.masking = false
        // The date as it was given, the mask's blanks around it put back as before.
        if (text.text !== field.date)
            text.text = Qt.binding(() => field.shown)
    }
    onDateChanged: {
        // Given from outside while one types: shown in the place of what was typed.
        if (field.sheet && field.typed && field.date !== field.read(field.raw) && field.date !== field.read(field.raw, true)) {
            field.typed = false
            field.untold = false
        }
        field.remask()
    }
    onYearlessChanged: field.remask()
    onGivenChanged: field.follow()

    // The form closed or the field hidden, the month goes with it.
    onVisibleChanged: {
        if (!field.visible && field.monthOpen)
            field.monthPopup.close()
    }

    RowLayout {
        id: row

        anchors.fill: parent
        spacing: 4

        TextField {
            id: text

            // A finger is on the field; `entered`: that same press gave it the caret.
            property bool down: false
            property bool entered: false
            function selectHeld(): void {
                if (text.activeFocus && !field.typed)
                    text.selectAll()
            }

            objectName: "dateText"
            Accessible.name: field.name
            // A phone's row has an hour beside it, and a date needs no more.
            Layout.preferredWidth: field.sheet ? 110 : 130
            text: field.shown
            // Digits, and what separates them: the keys of a date on a phone.
            inputMethodHints: Qt.ImhDate | Qt.ImhNoPredictiveText
            // Its form, never a date of its own: an example date read as one asked (16 December 2026).
            placeholderText: field.sioul ? field.sioul.text("date-format-hint") : "YYYY-MM-DD"
            // The mask while a date is typed or held. An empty field at rest has none, and shows
            // its form instead of the mask's bare dashes. Set by hand as the date or the focus
            // changes (`remask`): as a binding, setting it changed what the binding read, and Qt
            // said a binding loop (the Tasks head's « Plus de critères… », 22 December 2026).
            Component.onCompleted: field.remask()
            onTextEdited: {
                if (field.masking)
                    return
                if (field.sheet) {
                    field.raw = text.text
                    field.typed = true
                    field.date = field.read(field.raw)
                    field.untold = field.date === ""
                    if (!field.untold)
                        field.edited()
                    return
                }
                // Dashes alone are no date: the field was emptied, and is typed again from its first place.
                field.typed = true
                const emptied = !/[0-9]/.test(text.text)
                field.date = emptied ? "" : text.text
                if (emptied)
                    text.cursorPosition = field.firstPlace
                field.edited()
            }
            // By Tab the whole date is selected, so that the first digit starts over: the
            // mask keeps every place and a cursor at its end would swallow what is typed.
            onAccepted: field.finish()
            onActiveFocusChanged: {
                if (!text.activeFocus)
                    field.finish()
                // Left: what its form holds is shown, also where what was typed is no day.
                const shows = !text.activeFocus && (field.waiting || field.typed && !field.settled())
                field.typed = false
                if (shows)
                    field.follow()
                field.remask()
                // An empty field, however it was entered, is typed from its first place (a click
                // puts the cursor where it fell, where the digits typed were lost: see onReleased).
                if (!field.sheet && text.activeFocus && !/[0-9]/.test(field.date))
                    text.cursorPosition = field.firstPlace
                // By a tap: whether its release has come yet or not, its cursor is placed first.
                if (field.sheet && text.activeFocus)
                    Qt.callLater(text.selectHeld)
                text.entered = text.activeFocus && text.down
                if (text.activeFocus && (text.focusReason === Qt.TabFocusReason || text.focusReason === Qt.BacktabFocusReason))
                    text.selectAll()
                else if (!text.activeFocus && !field.sheet && field.monthOpen)
                    field.monthPopup.close()
            }
            // A click on an empty field: the cursor back to its first place, once the click placed it.
            // On a touch screen, the tap that enters the field selects the date whole: with no mask,
            // the digits typed would otherwise come beside those there. A later tap places the cursor.
            onPressed: text.down = true
            onReleased: {
                text.down = false
                if (field.sheet) {
                    // Once the tap has placed the cursor.
                    if (text.entered)
                        Qt.callLater(text.selectHeld)
                    text.entered = false
                } else if (!/[0-9]/.test(field.date)) {
                    text.cursorPosition = field.firstPlace
                }
            }
            // Esc belongs to the month while it is open, not to the dialog around the field.
            Keys.onShortcutOverride: event => event.accepted = field.monthOpen && event.key === Qt.Key_Escape
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Down && (event.modifiers & Qt.AltModifier) !== 0 && !field.monthOpen) {
                    field.openMonth()
                    event.accepted = true
                } else if (event.key === Qt.Key_Escape && field.monthOpen) {
                    field.cancelMonth()
                    event.accepted = true
                }
            }
        }
        ToolButton {
            objectName: "dateButton"
            // No higher than the field, which then stands level with the others of its row.
            Layout.preferredHeight: text.implicitHeight
            focusPolicy: Qt.NoFocus
            activeFocusOnTab: false
            icon.name: "view-calendar"
            icon.color: field.theme.text
            Accessible.name: field.pickLabel
            ToolTip.visible: hovered
            ToolTip.text: field.theme.plain(field.pickLabel)
            onClicked: field.monthOpen ? field.monthPopup.close() : field.openMonth()
        }
    }

    // Made the first time it opens, then kept: a page of forms holds many dates.
    Loader {
        id: pickerMaker

        active: false

        sourceComponent: Component {
            SafePopup {
                id: picker

                parent: field.sheet ? Overlay.overlay : field
                // A sheet stands alone over the dimmed form. Under the field, the form stays
                // in reach: the press that closes the month also reaches what is under it.
                modal: field.sheet
                dim: field.sheet
                focus: field.sheet
                safeGap: field.sheet ? 0 : 8
                x: field.sheet ? (picker.parent.width - picker.width) / 2 : 0
                y: field.sheet ? picker.parent.height - picker.height - (picker.safeArea ? picker.safeArea.bottom : 0) : field.height
                width: field.sheet ? picker.roomWidth : implicitWidth
                padding: 8
                // A press on the field or its button leaves the month to them: the button
                // closes what it opened. A sheet holds the focus: Esc, and a phone's Back,
                // close it, and it has changed nothing until a day closes it.
                closePolicy: field.sheet ? Popup.CloseOnEscape | Popup.CloseOnPressOutside : Popup.CloseOnPressOutsideParent

                background: PopupGround {
                    theme: field.theme
                }

                // The month is made when the picker opens: a month is 42 days worked out in local time.
                Loader {
                    active: picker.visible
                    width: field.sheet ? picker.availableWidth : implicitWidth

                    sourceComponent: Component {
                        ColumnLayout {
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true

                                ToolButton {
                                    focusPolicy: Qt.NoFocus
                                    text: "◂"
                                    Accessible.name: field.arrowName(-1)
                                    ToolTip.visible: hovered
                                    ToolTip.text: field.theme.plain(field.arrowName(-1))
                                    onClicked: {
                                        if (field.shownMonth === 0) {
                                            field.shownMonth = 11
                                            field.shownYear -= 1
                                        } else {
                                            field.shownMonth -= 1
                                        }
                                    }
                                }
                                Label {
                                    Layout.fillWidth: true
                                    horizontalAlignment: Text.AlignHCenter
                                    text: new Date(field.shownYear, field.shownMonth, 1).toLocaleDateString(field.locale, "MMMM yyyy")
                                    textFormat: Text.PlainText
                                    color: field.theme.text
                                }
                                ToolButton {
                                    objectName: "dateNextMonth"
                                    focusPolicy: Qt.NoFocus
                                    text: "▸"
                                    Accessible.name: field.arrowName(1)
                                    ToolTip.visible: hovered
                                    ToolTip.text: field.theme.plain(field.arrowName(1))
                                    onClicked: {
                                        if (field.shownMonth === 11) {
                                            field.shownMonth = 0
                                            field.shownYear += 1
                                        } else {
                                            field.shownMonth += 1
                                        }
                                    }
                                }
                            }
                            DayOfWeekRow {
                                Layout.fillWidth: true
                                locale: grid.locale
                            }
                            MonthGrid {
                                id: grid

                                objectName: "dateMonth"
                                Layout.fillWidth: true
                                // Rows a fingertip tall on a phone, within a screen held sideways with the month's head.
                                Layout.preferredHeight: field.sheet ? Math.min(6 * 44 + 5 * spacing + topPadding + bottomPadding, picker.roomHeight - 110) : implicitHeight
                                locale: field.locale
                                year: field.shownYear
                                month: field.shownMonth
                                onClicked: day => {
                                    field.typed = false
                                    field.untold = false
                                    field.date = field.iso(day)
                                    field.edited()
                                    picker.close()
                                    if (field.hourField)
                                        field.hourField.moveHere()
                                }

                                delegate: Label {
                                    id: cell

                                    required property var model

                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                    padding: 6
                                    text: cell.model.day
                                    textFormat: Text.PlainText
                                    opacity: cell.model.month === grid.month ? 1 : 0.35
                                    font.weight: field.iso(cell.model.date) === field.date ? Font.Bold : Font.Normal
                                    color: field.iso(cell.model.date) === field.date ? field.theme.accent : field.theme.text
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
