// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Whether the window's C++ was compiled with its text read as UTF-8
// (src/lib.rs, `source_text_kept`). The QML's strings reach the window
// through C++ that qmlcachegen writes in UTF-8 and the same compiler, with
// the same options, compiles beside this file (build.rs): read in another
// code page, a caret "▸" came out as "â–¸" (MSVC without `/utf-8`, issue #5).

#include <QString>

extern "C" bool sioul_source_text_kept()
{
    // The same words twice: as written, and as UTF-8's bytes, which no code page changes.
    return QStringLiteral("▸ ▾ été") == QString::fromUtf8("\xe2\x96\xb8 \xe2\x96\xbe \xc3\xa9t\xc3\xa9");
}
