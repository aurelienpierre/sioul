// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One person as a message's header names them (Reader.qml): a name or an
// address you can select with the mouse and copy with the system's copy
// keys, as plain text. A right click, or a long press on a phone, opens a
// menu of three copies: the name, the address, and "Name <address>"; with no
// name, the address alone. The long press selects the words too, as a phone
// selects text. What the message says of itself stays plain text: a "<"
// opens no tag. The values of every card are copied the same way
// (CopyText.qml, which this is with the kind "person").

import QtQuick

CopyText {
    kind: "person"
}
