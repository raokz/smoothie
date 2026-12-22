#include "enginesetup.h"

#include <QCoreApplication>
#include <QQmlEngine>

#include "design/appiconimage.h"
#include "design/blurhashimage.h"
#include "design/icons.h"
#include "design/keptappiconimage.h"
#include "design/paletteimage.h"

#if !defined(Q_OS_WASM)
#include "pdf/pdfpageimage.h"
#endif

using namespace Qt::StringLiterals;

namespace {

constexpr auto kInstalledQmlPlugins = u"/../lib/smoothie/qml";

}

void setUpEngine(QQmlEngine &engine)
{
    engine.addImportPath(QCoreApplication::applicationDirPath() + kInstalledQmlPlugins);
    engine.addImageProvider(u"icon"_s, new IconProvider);
    engine.addImageProvider(AppIconImageProvider::providerId(), new AppIconImageProvider);
    engine.addImageProvider(KeptAppIconImageProvider::providerId(), new KeptAppIconImageProvider);
    engine.addImageProvider(u"palette"_s, new PaletteImageProvider);
    engine.addImageProvider(u"blurhash"_s, new BlurHashImageProvider);
#if !defined(Q_OS_WASM)
    engine.addImageProvider(PdfPageImageProvider::providerId(), new PdfPageImageProvider);
#endif
}
