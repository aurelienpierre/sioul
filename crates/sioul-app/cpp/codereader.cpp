// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// See codereader.h. The conversions of a QImage and of a QVideoFrame to what
// ZXing-C++ reads follow its own Qt wrapper (ZXingQt.h, Apache-2.0), without
// its QObject classes: a camera frame's luminance plane is read where it is,
// with no conversion to RGB.

#include "codereader.h"

#include <QBuffer>
#include <QClipboard>
#include <QFile>
#include <QGuiApplication>
#include <QImage>
#include <QImageReader>
#include <QMimeData>
#include <QPainter>
#include <QPointF>
#include <QVideoFrame>
#include <QVideoFrameFormat>

#include <algorithm>
#include <cmath>
#include <exception>
#include <vector>

// By its path in the repository: the compiler finds ZXing's own headers beside it.
#include "../../../third_party/zxing-cpp/src/ReadBarcode.h"

namespace {

// An image's long side read at most: a phone's photo (4000 × 3000) whole, a larger one scaled down.
constexpr int LONGEST = 4096;
// A file larger than this is no photo of a code: not read.
constexpr qint64 MOST_BYTES = 64 * 1024 * 1024;
// The codes of one image: as many as ZXing gives at once (it counts them on a byte).
constexpr int MOST_IN_IMAGE = 255;
// The codes of one camera frame: more than one frame holds at a size that reads. ZXing stops
// early once it has them, and looks at the whole frame when there are fewer: a higher limit
// costs nothing on a frame of one code.
constexpr int MOST_IN_FRAME = 16;
// The codes of one image whose surroundings are kept to be read: each takes a second or two to read.
constexpr int MOST_NEAR = 40;

// How a frame is turned to be shown (QVideoFrame and its format, as Qt Multimedia
// draws it): clockwise degrees, and mirrored after the turn.
struct Shown
{
    int width = 0;
    int height = 0;
    int degrees = 0;
    bool mirrored = false;
};

// A point of the read image, `x` and `y` in its pixels, where it shows: from 0 to 1 across
// and down the picture as the view draws it (turned, mirrored), before any crop.
QPointF shownAt(double x, double y, const Shown &shown)
{
    double u = shown.width > 0 ? x / shown.width : 0;
    double v = shown.height > 0 ? y / shown.height : 0;
    double tu = u;
    double tv = v;
    switch (shown.degrees) {
    case 90: tu = 1 - v, tv = u; break;
    case 180: tu = 1 - u, tv = 1 - v; break;
    case 270: tu = v, tv = 1 - u; break;
    default: break;
    }
    if (shown.mirrored)
        tu = 1 - tu;
    return {tu, tv};
}

// Each code read: its text in GS1's human form when ZXing can write it (`text`), its
// content as read with GS1's separators kept (`raw`, a group separator, 0x1D, between
// fields: what `text` falls back from when ZXing cannot write a GS1 code's human form),
// the symbology's identifier (`symbology`, "]d2" a GS1 Data Matrix), its format's name,
// whether it holds GS1 data, and its four corners where it shows (`points`, x and y from
// 0 to 1 across the shown picture: top left, top right, bottom right, bottom left),
// and that picture's size as shown (`shown`, [width, height], turned).
QVariantList mapped(const ZXing::Barcodes &codes, const Shown &shown)
{
    QVariantList out;
    for (const auto &code : codes) {
        if (!code.isValid())
            continue;
        QVariantMap one;
        one.insert(QStringLiteral("text"), QString::fromStdString(code.text(ZXing::TextMode::HRI)));
        one.insert(QStringLiteral("raw"), QString::fromStdString(code.text(ZXing::TextMode::Plain)));
        one.insert(QStringLiteral("symbology"), QString::fromStdString(code.symbologyIdentifier()));
        one.insert(QStringLiteral("format"), QString::fromStdString(ZXing::ToString(code.format())));
        one.insert(QStringLiteral("gs1"), code.contentType() == ZXing::ContentType::GS1);
        QVariantList points;
        const auto &position = code.position();
        for (int i = 0; i < 4; ++i) {
            const QPointF at = shownAt(position[i].x, position[i].y, shown);
            points.append(at.x());
            points.append(at.y());
        }
        one.insert(QStringLiteral("points"), points);
        // The picture's width and height as shown (turned): where the points land in a cropped view.
        const bool turned = shown.degrees == 90 || shown.degrees == 270;
        one.insert(QStringLiteral("shown"), QVariantList{turned ? shown.height : shown.width, turned ? shown.width : shown.height});
        out.append(one);
    }
    return out;
}

#ifndef Q_OS_ANDROID
// What lies around a code, upright by it, `across` and `down` times as wide as the code; the code
// is made 470 pixels wide, where the small print beside one is as high as Tesseract reads best.
// A JPEG in base64, "" when the code has no size.
QString nearOf(const QImage &image, const ZXing::Position &position, double across, double down)
{
    const QPointF left = (QPointF(position[0].x, position[0].y) + QPointF(position[3].x, position[3].y)) / 2;
    const QPointF right = (QPointF(position[1].x, position[1].y) + QPointF(position[2].x, position[2].y)) / 2;
    const QPointF along = right - left;
    const double wide = std::hypot(along.x(), along.y());
    if (wide < 20)
        return {};
    const double scale = qMin(470.0 / wide, 3.0);
    QImage out(static_cast<int>(wide * across * scale), static_cast<int>(wide * down * scale), QImage::Format_Grayscale8);
    out.fill(Qt::white);
    QPainter painter(&out);
    painter.setRenderHint(QPainter::SmoothPixmapTransform);
    painter.translate(out.width() / 2.0, out.height() / 2.0);
    painter.scale(scale, scale);
    painter.rotate(-std::atan2(along.y(), along.x()) * 180 / M_PI);
    painter.translate(-(left + right) / 2);
    painter.drawImage(0, 0, image);
    painter.end();
    QByteArray bytes;
    QBuffer buffer(&bytes);
    buffer.open(QIODevice::WriteOnly);
    if (!out.save(&buffer, "JPEG", 90))
        return {};
    return QString::fromLatin1(bytes.toBase64());
}
#endif

// One image, no hurry: every effort.
ZXing::ReaderOptions imageOptions()
{
    ZXing::ReaderOptions options;
    options.setTryHarder(true).setTryRotate(true).setTryInvert(true).setTryDownscale(true).setTextMode(ZXing::TextMode::HRI).setMaxNumberOfSymbols(MOST_IN_IMAGE);
    return options;
}

// An image in black and white, each point against the mean of those around it: a photo of several
// boxes is darker on one side than on the other, and a code there is missed by one measure for
// the whole image.
QImage evened(const QImage &image)
{
    const QImage grey = image.convertToFormat(QImage::Format_Grayscale8);
    const int width = grey.width();
    const int height = grey.height();
    const int reach = qMax(8, qMax(width, height) / 100);
    QImage out(width, height, QImage::Format_Grayscale8);
    if (grey.isNull() || out.isNull())
        return {};
    // The sums of each column over the lines within reach, moved down a line at a time.
    std::vector<int> sums(width, 0);
    const auto add = [&](int line, int sign) {
        const uchar *from = grey.constScanLine(line);
        for (int x = 0; x < width; ++x)
            sums[x] += sign * from[x];
    };
    for (int y = 0; y < qMin(reach, height); ++y)
        add(y, 1);
    for (int y = 0; y < height; ++y) {
        if (y + reach < height)
            add(y + reach, 1);
        if (y - reach - 1 >= 0)
            add(y - reach - 1, -1);
        const int lines = qMin(height - 1, y + reach) - qMax(0, y - reach) + 1;
        const uchar *from = grey.constScanLine(y);
        uchar *to = out.scanLine(y);
        qint64 sum = 0;
        for (int x = 0; x < qMin(reach, width); ++x)
            sum += sums[x];
        for (int x = 0; x < width; ++x) {
            if (x + reach < width)
                sum += sums[x + reach];
            if (x - reach - 1 >= 0)
                sum -= sums[x - reach - 1];
            const qint64 points = qint64(lines) * (qMin(width - 1, x + reach) - qMax(0, x - reach) + 1);
            // Darker than four fifths of its surroundings: ink.
            to[x] = qint64(from[x]) * points * 5 < sum * 4 ? 0 : 255;
        }
    }
    return out;
}

// Whether two codes read in one image are one: the same content, at the same place. Two boxes
// that bear the same code are further apart than their codes are high.
bool sameCode(const ZXing::Barcode &a, const ZXing::Barcode &b)
{
    if (a.format() != b.format() || a.text() != b.text())
        return false;
    const auto middle = [](const ZXing::Position &p) { return QPointF(p[0].x + p[1].x + p[2].x + p[3].x, p[0].y + p[1].y + p[2].y + p[3].y) / 4; };
    const auto &p = a.position();
    const QPointF along(p[1].x - p[0].x, p[1].y - p[0].y);
    const double wide = std::hypot(along.x(), along.y());
    const QPointF apart = middle(b.position()) - middle(p);
    if (wide < 1)
        return std::hypot(apart.x(), apart.y()) < 1;
    return std::abs(QPointF::dotProduct(apart, along)) / wide < wide * 0.5 && std::abs(apart.x() * along.y() - apart.y() * along.x()) / wide < wide * 0.6;
}

// Every code of an image, each once: read as it is, then evened (`evened`).
ZXing::Barcodes allOf(const ZXing::ImageView &view, const QImage &image, const ZXing::ReaderOptions &options)
{
    ZXing::Barcodes out;
    const auto add = [&out](const ZXing::Barcodes &codes) {
        for (const auto &code : codes)
            if (code.isValid() && std::none_of(out.begin(), out.end(), [&code](const ZXing::Barcode &one) { return sameCode(one, code); }))
                out.push_back(code);
    };
    add(ZXing::ReadBarcodes(view, options));
    const QImage even = evened(image);
    if (!even.isNull()) {
        ZXing::ReaderOptions inked = options;
        inked.setBinarizer(ZXing::Binarizer::FixedThreshold);
        add(ZXing::ReadBarcodes({even.constBits(), even.width(), even.height(), ZXing::ImageFormat::Lum, static_cast<int>(even.bytesPerLine())}, inked));
    }
    return out;
}

// A camera's frames, many a second: the quick way, a frame missed is the next one's.
ZXing::ReaderOptions frameOptions()
{
    ZXing::ReaderOptions options;
    options.setTryHarder(false).setTryRotate(true).setTryInvert(false).setTryDownscale(true).setTextMode(ZXing::TextMode::HRI).setMaxNumberOfSymbols(MOST_IN_FRAME);
    return options;
}

QVariantList readQImage(const QImage &given, const ZXing::ReaderOptions &options, const Shown &shown = {}, bool whole = false)
{
    if (given.isNull())
        return {};
    ZXing::ImageFormat format = ZXing::ImageFormat::None;
    switch (given.format()) {
    case QImage::Format_ARGB32:
    case QImage::Format_RGB32:
#if Q_BYTE_ORDER == Q_LITTLE_ENDIAN
        format = ZXing::ImageFormat::BGRA;
#else
        format = ZXing::ImageFormat::ARGB;
#endif
        break;
    case QImage::Format_RGB888: format = ZXing::ImageFormat::RGB; break;
    case QImage::Format_RGBX8888:
    case QImage::Format_RGBA8888: format = ZXing::ImageFormat::RGBA; break;
    case QImage::Format_Grayscale8: format = ZXing::ImageFormat::Lum; break;
    default: break;
    }
    const QImage image = format == ZXing::ImageFormat::None ? given.convertToFormat(QImage::Format_Grayscale8) : given;
    if (format == ZXing::ImageFormat::None)
        format = ZXing::ImageFormat::Lum;
    // ZXing says what it cannot read by an exception (an image it refuses): no code, never the window's end.
    try {
        const ZXing::ImageView view{image.constBits(), image.width(), image.height(), format, static_cast<int>(image.bytesPerLine())};
        const auto codes = whole ? allOf(view, image, options) : ZXing::ReadBarcodes(view, options);
        QVariantList out = mapped(codes, shown.width > 0 ? shown : Shown{image.width(), image.height(), 0, false});
#ifndef Q_OS_ANDROID
        // `allOf` gives only codes that hold: one for each of `out`.
        for (qsizetype at = 0; whole && at < qMin<qsizetype>(MOST_NEAR, out.size()); ++at) {
            QVariantMap one = out.at(at).toMap();
            // Three cuts of it: read apart, they say the same or they are not believed.
            one.insert(QStringLiteral("near"), QVariantList{nearOf(image, codes[at].position(), 2, 1.6), nearOf(image, codes[at].position(), 2.4, 2), nearOf(image, codes[at].position(), 3, 2.5)});
            out.replace(at, one);
        }
#endif
        return out;
    } catch (const std::exception &) {
        return {};
    }
}

QVariantList readFrame(const QVideoFrame &given)
{
    ZXing::ImageFormat format = ZXing::ImageFormat::None;
    int pixStride = 0;
    int pixOffset = 0;
    switch (given.pixelFormat()) {
    case QVideoFrameFormat::Format_ARGB8888:
    case QVideoFrameFormat::Format_ARGB8888_Premultiplied:
    case QVideoFrameFormat::Format_XRGB8888: format = ZXing::ImageFormat::ARGB; break;
    case QVideoFrameFormat::Format_BGRA8888:
    case QVideoFrameFormat::Format_BGRA8888_Premultiplied:
    case QVideoFrameFormat::Format_BGRX8888: format = ZXing::ImageFormat::BGRA; break;
    case QVideoFrameFormat::Format_ABGR8888:
    case QVideoFrameFormat::Format_XBGR8888: format = ZXing::ImageFormat::ABGR; break;
    case QVideoFrameFormat::Format_RGBA8888:
    case QVideoFrameFormat::Format_RGBX8888: format = ZXing::ImageFormat::RGBA; break;
    case QVideoFrameFormat::Format_P010:
    case QVideoFrameFormat::Format_P016: format = ZXing::ImageFormat::Lum, pixStride = 1; break;
    case QVideoFrameFormat::Format_YUV420P:
    case QVideoFrameFormat::Format_YUV422P:
    case QVideoFrameFormat::Format_NV12:
    case QVideoFrameFormat::Format_NV21:
    case QVideoFrameFormat::Format_IMC1:
    case QVideoFrameFormat::Format_IMC2:
    case QVideoFrameFormat::Format_IMC3:
    case QVideoFrameFormat::Format_IMC4:
    case QVideoFrameFormat::Format_YV12:
    case QVideoFrameFormat::Format_Y8: format = ZXing::ImageFormat::Lum; break;
    case QVideoFrameFormat::Format_AYUV_Premultiplied:
    case QVideoFrameFormat::Format_AYUV: format = ZXing::ImageFormat::Lum, pixStride = 4, pixOffset = 1; break;
    case QVideoFrameFormat::Format_UYVY: format = ZXing::ImageFormat::Lum, pixStride = 2, pixOffset = 1; break;
    case QVideoFrameFormat::Format_YUYV: format = ZXing::ImageFormat::Lum, pixStride = 2; break;
    case QVideoFrameFormat::Format_Y16: format = ZXing::ImageFormat::Lum, pixStride = 2, pixOffset = 1; break;
    default: break;
    }
    // As the view draws the frame: the format's turn and mirror, then the frame's own.
    const QVideoFrameFormat surface = given.surfaceFormat();
    const int degrees = (static_cast<int>(surface.rotation()) + static_cast<int>(given.rotation())) % 360;
    const Shown shown{given.width(), given.height(), degrees, surface.isMirrored() != given.mirrored()};
    if (format == ZXing::ImageFormat::None) {
        // A frame Qt converts: its turn may come already applied (its sides swapped), then not again.
        const QImage image = given.toImage();
        const bool applied = (degrees == 90 || degrees == 270) && image.width() == given.height() && image.height() == given.width();
        return readQImage(image, frameOptions(), applied ? Shown{image.width(), image.height(), 0, false} : shown);
    }
    QVideoFrame frame = given;
    if (!frame.isValid() || !frame.map(QVideoFrame::ReadOnly))
        return {};
    QVariantList codes;
    if (frame.bits(0) != nullptr) {
        try {
            codes = mapped(ZXing::ReadBarcodes({frame.bits(0) + pixOffset, frame.width(), frame.height(), format, frame.bytesPerLine(0), pixStride}, frameOptions()), shown);
        } catch (const std::exception &) {
        }
    }
    frame.unmap();
    return codes;
}

// The bytes of a file an image is read from; none when it does not open or is past `MOST_BYTES`.
QByteArray bytesOf(const QString &path)
{
    QFile opened(path);
    if (!opened.open(QIODevice::ReadOnly) || opened.size() > MOST_BYTES)
        return {};
    return opened.read(MOST_BYTES);
}

} // namespace

CodeReader::CodeReader(QObject *parent)
    : QObject(parent)
{
    // One frame at a time: a phone's cores stay free for the window.
    m_pool.setMaxThreadCount(1);
}

CodeReader::~CodeReader()
{
    m_active = false;
    if (m_sink)
        disconnect(m_sink, nullptr, this, nullptr);
    // The images not begun yet are let go: the window waits for the one being read alone.
    m_pool.clear();
    m_pool.waitForDone();
}

QObject *CodeReader::videoSink() const
{
    return m_sink;
}

void CodeReader::setVideoSink(QObject *given)
{
    QVideoSink *sink = qobject_cast<QVideoSink *>(given);
    if (m_sink == sink)
        return;
    if (m_sink)
        disconnect(m_sink, nullptr, this, nullptr);
    m_sink = sink;
    if (m_sink)
        connect(m_sink, &QVideoSink::videoFrameChanged, this, &CodeReader::frame);
    Q_EMIT videoSinkChanged();
}

bool CodeReader::active() const
{
    return m_active;
}

void CodeReader::setActive(bool active)
{
    if (m_active == active)
        return;
    m_active = active;
    Q_EMIT activeChanged();
}

void CodeReader::frame(const QVideoFrame &frame)
{
    if (!m_active || !frame.isValid())
        return;
    bool idle = false;
    if (!m_busy.compare_exchange_strong(idle, true))
        return;
    QPointer<CodeReader> self(this);
    m_pool.start([self, frame, this]() {
        const QVariantList codes = readFrame(frame);
        m_busy = false;
        if (!codes.isEmpty() && self)
            QMetaObject::invokeMethod(self, [self, codes]() {
                if (self && self->m_active)
                    Q_EMIT self->found(codes);
            }, Qt::QueuedConnection);
    });
}

bool CodeReader::reading() const
{
    return m_reading > 0;
}

void CodeReader::readImage(const QUrl &file)
{
    // A file of this computer is read on the reader's thread, when its turn comes: of many given
    // together, one at a time is held. A phone's content:// address is Android's, whose bytes are
    // read here, on the window's thread; they too are decoded on the reader's.
    if (file.isLocalFile())
        readLater(file.toLocalFile(), QByteArray(), QImage());
    else
        readLater(QString(), bytesOf(file.toString()), QImage());
}

void CodeReader::readClipboard()
{
    const QClipboard *clipboard = QGuiApplication::clipboard();
    const QMimeData *data = clipboard != nullptr ? clipboard->mimeData() : nullptr;
    if (data != nullptr && data->hasImage()) {
        readLater(QString(), QByteArray(), qvariant_cast<QImage>(data->imageData()));
        return;
    }
    // A file copied in a file manager: its address.
    if (data != nullptr && data->hasUrls() && !data->urls().isEmpty()) {
        readImage(data->urls().first());
        return;
    }
    readLater(QString(), QByteArray(), QImage());
}

void CodeReader::readLater(const QString &path, const QByteArray &given, const QImage &image)
{
    ++m_reading;
    if (m_reading == 1)
        Q_EMIT readingChanged();
    QPointer<CodeReader> self(this);
    m_pool.start([self, path, given, image]() {
        const QByteArray bytes = path.isEmpty() ? given : bytesOf(path);
        QImage read = image;
        if (!bytes.isEmpty()) {
            QBuffer buffer;
            buffer.setData(bytes);
            buffer.open(QIODevice::ReadOnly);
            QImageReader reader(&buffer);
            reader.setAutoTransform(true);
            const QSize size = reader.size();
            if (size.isValid() && qMax(size.width(), size.height()) > LONGEST)
                reader.setScaledSize(size.scaled(LONGEST, LONGEST, Qt::KeepAspectRatio));
            read = reader.read();
        } else if (!read.isNull() && qMax(read.width(), read.height()) > LONGEST) {
            read = read.scaled(LONGEST, LONGEST, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        }
        const QVariantList codes = readQImage(read, imageOptions(), {}, true);
        QMetaObject::invokeMethod(self, [self, codes]() {
            if (!self)
                return;
            --self->m_reading;
            if (self->m_reading == 0)
                Q_EMIT self->readingChanged();
            Q_EMIT self->imageRead(codes);
        }, Qt::QueuedConnection);
    });
}

bool CodeReader::clipboardHasImage() const
{
    const QClipboard *clipboard = QGuiApplication::clipboard();
    const QMimeData *data = clipboard != nullptr ? clipboard->mimeData() : nullptr;
    return data != nullptr && (data->hasImage() || (data->hasUrls() && !data->urls().isEmpty()));
}
