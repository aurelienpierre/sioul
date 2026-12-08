// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The screen before the window's object (storegate.rs), stood in for the QML
// tests: a first sealing waiting at `begin`, each call recorded in order, the
// sealing counted, and counted apart when it was asked before the code was
// confirmed kept (which the real one refuses). Fiction only.

import QtQuick

QtObject {
    property string stage: ""
    property string said: ""
    property int done: 0
    property int total: 0
    property string answer: ""
    property bool busy: false
    property var calls: []
    property int sealed: 0
    property int sealedTooSoon: 0
    property bool codeMade: false
    property bool codeKept: false

    function note(call) { calls = calls.concat([call]) }
    function text(key) { return key }
    function textCounted(key, n) { return key }
    function begin() { note("begin"); stage = "first" }
    function passphraseSaid() { return "" }
    function storeWays() { return JSON.stringify({ sealed: true, ways: codeMade ? ["code"] : [], sharing: false, versions: 2 }) }
    function keepPassphraseWay(passphrase, sharing) { note("passphrase"); return "" }
    function makeRecoveryCode() { note("code"); codeMade = true; codeKept = false; return "ABCD-EFGH-JKMN" }
    function confirmCode() { note("confirm"); if (codeMade) codeKept = true; return codeMade }
    function seal() {
        note("seal")
        if (!codeKept) {
            sealedTooSoon++
            return false
        }
        sealed++
        stage = "moving"
        return true
    }
    function saveRecoveryCode(url, code) { note("save"); return "" }
    function keepCardWay() { return "" }
    function forgetWay(kind) { return "" }
    function usePassphrase(passphrase) {}
    function useCode(code) {}
    function useCard(pin) {}
    function startAgain() {}
}
