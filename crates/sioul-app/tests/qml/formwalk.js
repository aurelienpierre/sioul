// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a form or a card shows to type in, choose from or press, found by what each can do and
// never by name, so that a new field is measured and typed in with no change here
// (tst_rowheights.qml, tst_typing.qml).

.pragma library

// Every visible item under `item` that `test` takes, top first.
function shown(item, test, out) {
    out = out || []
    if (!item || item.visible !== true)
        return out
    if (test(item))
        out.push(item)
    const kids = item.children || []
    for (let i = 0; i < kids.length; ++i)
        shown(kids[i], test, out)
    return out
}

function isField(item) {
    return item.cursorPosition !== undefined && item.selectByMouse !== undefined && typeof item.insert === "function"
}
// A field of one line (StyleTextField.qml), with its own drawing.
function isLine(item) {
    return isField(item) && item.echoMode !== undefined && item.topInset !== undefined
}
function isCombo(item) {
    return item.displayText !== undefined && item.popup !== undefined && typeof item.incrementCurrentIndex === "function"
}
function isSpin(item) {
    return item.stepSize !== undefined && item.up !== undefined && typeof item.increase === "function"
}
// A button: not a menu's line, a row of a list, a tab or a tick.
function isButton(item) {
    return item.flat !== undefined && item.checkable !== undefined && item.topInset !== undefined && item.highlighted !== undefined && typeof item.click === "function"
}

// A card's pill (Pill.qml), which has a height of its own.
function isPill(item) {
    return isButton(item) && item.word !== undefined && item.wordsWidth !== undefined && item.chosen !== undefined
}

// The name to say of an item: its own, else its nearest named parent's with its type.
function named(item) {
    const type = String(item).replace(/_QML.*|\(.*/, "")
    let at = item
    while (at && !at.objectName)
        at = at.parent
    return at === item ? item.objectName : type + " in " + (at ? at.objectName : "?")
}

// Whether `item` is there and has the keyboard: one taken away answers nothing.
function holds(item) {
    try {
        return item.activeFocus === true
    } catch (e) {
        return false
    }
}

// Types in every field shown, key by key as a person does, and says what was lost on the way,
// each once: a field that no longer has the keyboard after a letter (its row was made again, and
// a phone hides its keyboard), whose words are not those typed, whose caret jumped, or whose saving
// takes the keyboard from the field Tab goes on to. A combo
// box is moved by its arrow, which leaves it the keyboard too. What it returns: the faults
// (`lost`) and how many fields were typed in (`typed`).
//
// `test`: the TestCase, whose keys are pressed. `tops`: gives what to look under, asked again for
// each field (the form, and the window's popups). `more`: `skip(item)`, a field left out;
// `between()`, what happens while one types, called after each key (an exchange with another
// device, the minute's tick).
function typeInAll(test, tops, more) {
    const ask = more || {}
    const lost = []
    const say = words => {
        if (lost.indexOf(words) < 0)
            lost.push(words)
    }
    const found = () => {
        const out = []
        for (const top of tops())
            shown(top, i => i.enabled && (isCombo(i) && !i.editable || isField(i) && !i.readOnly) && !(ask.skip && ask.skip(i)), out)
        return out
    }
    const press = key => {
        test.keyClick(key)
        test.wait(5)
        if (ask.between) {
            ask.between()
            test.wait(5)
        }
    }
    const count = found().length
    let typed = 0
    for (let at = 0; at < count; ++at) {
        const field = found()[at]
        if (!field)
            break
        const name = named(field)
        field.forceActiveFocus()
        if (!holds(field))
            continue
        typed += 1
        if (isCombo(field)) {
            if (field.count > 1) {
                const wanted = field.currentIndex < field.count - 1 ? field.currentIndex + 1 : field.currentIndex - 1
                press(wanted > field.currentIndex ? 0x01000015 : 0x01000013) // Down, Up
                if (!holds(field))
                    say(name + ": the keyboard lost by a choice")
            }
            continue
        }
        // A field that takes digits alone (an hour, a date, a number, a code) is typed in digits.
        const digits = !!field.inputMask || !!field.validator || (field.inputMethodHints & 0x3f0000) !== 0
        const words = digits ? "123" : "abc"
        if (!digits)
            field.cursorPosition = field.text.length
        const from = field.cursorPosition
        for (let n = 0; n < words.length; ++n) {
            press(words[n])
            if (!holds(field)) {
                // An hour or a date whole moves on by itself.
                if (!digits || n === 0)
                    say(name + ": the keyboard lost after " + (n + 1) + (n === 0 ? " letter" : " letters"))
                break
            }
            if (!digits && field.text.substr(from, n + 1) !== words.slice(0, n + 1))
                say(name + ": « " + words.slice(0, n + 1) + " » typed, « " + field.text + " » held")
            else if (!digits && field.cursorPosition !== from + n + 1)
                say(name + ": the caret at " + field.cursorPosition + ", not " + (from + n + 1))
        }
        // On to the next one by Tab: its words are saved, and the field reached keeps the keyboard.
        if (at < count - 1 && holds(field) && field.echoMode !== undefined) {
            press(0x01000001) // Tab
            test.wait(20)
            if (!tops().some(top => shown(top, i => i.activeFocus && (i.activeFocusOnTab || isField(i))).length > 0))
                say(name + ": the keyboard lost by going on to the next field")
        }
    }
    return { lost: lost, typed: typed }
}

// The same as one list to compare with []: what was lost, and a form that shows fewer fields than
// `least`, which would prove nothing.
function typingLost(test, least, tops, more) {
    const said = typeInAll(test, tops, more)
    return said.typed < least ? said.lost.concat(["only " + said.typed + " fields typed in, not " + least]) : said.lost
}
