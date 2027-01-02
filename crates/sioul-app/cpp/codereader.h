// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Barcodes and QR codes read for supplies (docs/supplies.md, "Codes"), by
// ZXing-C++ (third_party/zxing-cpp, its readers alone): from an image opened,
// dropped or pasted, once; and from the camera's frames while `active`. Both
// on a thread of its own, never the window's: a large photo takes seconds
// (a 64-megapixel one 5.6 s on a computer, review of 5 December 2026), read
// at 4096 pixels on its long side at most; a frame is dropped while the last
// one is still being read.
// Each code found is a map: its text in GS1's human form ("(01)…(17)…" for a
// GS1 code), its content as read with GS1's separators (`raw`), its symbology's
// identifier ("]d2"), its format's name ("EAN-13", "QR Code"), whether it holds
// GS1 data, and its four corners where the view shows it (`points`, from 0 to 1,
// the frame turned and mirrored as drawn). On a computer, an image's code also has the
// picture around it, cut close and wider (`near`, JPEGs in base64, upright by the code), where its box may have its lot and its date printed: read there, by Rust
// (docs/supplies.md). What the text fills is Rust's
// (sioul_core::barcodes); which codes count (those in the aiming frame) and
// which one is used is the card's, and the person's (CodeCamera.qml, CodeScan.qml).

#pragma once

#include <QObject>
#include <QPointer>
#include <QThreadPool>
#include <QUrl>
#include <QVariantList>
#include <QVideoSink>
#include <QtQml/qqmlregistration.h>

#include <atomic>

class CodeReader : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    // A QVideoSink (VideoOutput.videoSink), typed QObject so that the module's types need not know Qt Multimedia's.
    Q_PROPERTY(QObject *videoSink READ videoSink WRITE setVideoSink NOTIFY videoSinkChanged)
    Q_PROPERTY(bool active READ active WRITE setActive NOTIFY activeChanged)
    // An image is being read (`readImage`, `readClipboard`): its codes come by `imageRead`.
    Q_PROPERTY(bool reading READ reading NOTIFY readingChanged)

public:
    explicit CodeReader(QObject *parent = nullptr);
    ~CodeReader() override;

    QObject *videoSink() const;
    void setVideoSink(QObject *sink);
    bool active() const;
    void setActive(bool active);
    bool reading() const;

    // The codes of an image file (a local file, or a phone's content:// address), given by `imageRead`.
    Q_INVOKABLE void readImage(const QUrl &file);
    // The codes of the image on the clipboard, given by `imageRead`; none when it holds no image.
    Q_INVOKABLE void readClipboard();
    // Whether the clipboard holds an image, for "Paste an image".
    Q_INVOKABLE bool clipboardHasImage() const;

Q_SIGNALS:
    void videoSinkChanged();
    void activeChanged();
    void readingChanged();
    // The codes of an image asked for (`readImage`, `readClipboard`); none found: an empty list.
    void imageRead(const QVariantList &codes);
    // The codes of a camera frame, when it held any.
    void found(const QVariantList &codes);

private:
    void frame(const QVideoFrame &frame);
    // The file at `path`, `bytes` (a file's) or `image` (the clipboard's) read on the reader's thread, then `imageRead`.
    void readLater(const QString &path, const QByteArray &bytes, const QImage &image);

    QPointer<QVideoSink> m_sink;
    bool m_active = false;
    int m_reading = 0;
    std::atomic<bool> m_busy{false};
    QThreadPool m_pool;
};
