// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// On Windows, the window's log file (lib.rs, `windows_log`). Sioul is a
// window program there: what it writes on its error output went nowhere
// unless it was started from a terminal with a redirection, and Qt sent its
// own messages to the debugger's channel alone. Here the C runtime's error
// output (which Qt writes to) and Windows' error handle (which Rust writes
// to) both go to the file, unbuffered, appended; Qt's messages are written
// there too (or to the error output a terminal redirected), with the graphics backend and adapter chosen at the window's
// start (`qt.scenegraph.general`, `qt.rhi.general`), unless the environment
// sets its own rules (QT_LOGGING_RULES).

#include <QByteArray>
#include <QLoggingCategory>
#include <QtCore/qlogging.h>
#include <QString>
#include <QtGlobal>
#include <cstdio>

#ifdef Q_OS_WIN
#include <io.h>
#include <windows.h>

namespace {
void toFile(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    const QByteArray line = qFormatLogMessage(type, context, message).toUtf8();
    std::fprintf(stderr, "%s\n", line.constData());
}
}
#endif

// The file behind `handle` begun with UTF-8's byte order mark when it is a
// file on a disk, empty, at its start: the error output a terminal sends to
// a new file (`2> sioul-err.txt`, PowerShell's `Start-Process …
// -RedirectStandardError`), as the log file is (lib.rs, `begin_log`).
// Notepad and PowerShell 5's `Get-Content` then read Qt's French "n'est pas
// installé" as written, where they showed "installÃ©" (issue #5). A pipe, the
// console, or a file that holds lines (`2>>`) is left as it is. True when marked.
extern "C" bool sioul_begin_utf8(void *handle)
{
#ifdef Q_OS_WIN
    const HANDLE out = static_cast<HANDLE>(handle);
    LARGE_INTEGER size{}, at{}, here{};
    if (!out || out == INVALID_HANDLE_VALUE || GetFileType(out) != FILE_TYPE_DISK)
        return false;
    if (!GetFileSizeEx(out, &size) || size.QuadPart != 0 || !SetFilePointerEx(out, here, &at, FILE_CURRENT) || at.QuadPart != 0)
        return false;
    DWORD written = 0;
    return WriteFile(out, "\xEF\xBB\xBF", 3, &written, nullptr) && written == 3;
#else
    (void)handle;
    return false;
#endif
}

// `path`: the log file, UTF-16, ending with a zero; null when the error
// output was redirected already (`2> file`), which then stays as it is. Qt's
// messages go to the error output in both cases, QML's `qml:` lines among
// them (web pages' `js:` lines are filtered out below): Qt's own handler sends them to the debugger's channel alone in
// a program without a console (issue #5). True when done.
extern "C" bool sioul_log_to_file(const wchar_t *path)
{
#ifdef Q_OS_WIN
    if (path) {
        if (!_wfreopen(path, L"a", stderr))
            return false;
        std::setvbuf(stderr, nullptr, _IONBF, 0);
        SetStdHandle(STD_ERROR_HANDLE, reinterpret_cast<HANDLE>(_get_osfhandle(_fileno(stderr))));
    } else {
        // Redirected by a terminal: marked as UTF-8 when the file is new, before any line.
        sioul_begin_utf8(GetStdHandle(STD_ERROR_HANDLE));
    }
    qInstallMessageHandler(toFile);
    // Web pages' console lines (the `js` category: sign-in pages, captured sites) never reach the file.
    if (qEnvironmentVariableIsEmpty("QT_LOGGING_RULES"))
        QLoggingCategory::setFilterRules(QStringLiteral("qt.scenegraph.general=true\nqt.rhi.general=true\njs=false"));
    return true;
#else
    (void)path;
    return false;
#endif
}
