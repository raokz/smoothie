pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: yours

    required property var kept
    required property string current
    required property list<string> colours
    required property bool recolour
    required property real defaultStrength
    required property string schemeName
    required property string editing
    required property InFlight pictureTry
    required property var run
    required property ScrollBox box
    required property bool steady
    signal opened(string path)
    signal cancelled()
    signal used(string path, real strength)
    signal picked(string path)

    readonly property real editingStrength: kept.find(picture => picture.path === editing)?.strength ?? defaultStrength
    readonly property real editorPad: editing === "" ? 0 : Tokens.settingsCardPad

    function choose(): void {
        fileChoice.run("", done => yours.run("wallpaper.choose", {}, (ok, reply) => {
            done(ok, reply)
            if (ok && reply.path)
                yours.opened(reply.path)
        }))
    }
    function remove(path: string, done: var): void {
        yours.run("wallpaper.yours_remove", { path: path }, done)
    }

    topPadding: editorPad
    bottomPadding: editorPad

    InFlight { id: fileChoice }

    YoursGrid {
        x: Tokens.settingsCardPad
        width: yours.width - 2 * Tokens.settingsCardPad
        visible: yours.editing === ""
        kept: yours.kept
        current: yours.current
        colours: yours.colours
        recolour: yours.recolour
        defaultStrength: yours.defaultStrength
        choosing: fileChoice.running
        pictureTry: yours.pictureTry
        box: yours.box
        steady: yours.steady
        removeKept: (path, done) => yours.remove(path, done)
        onAdding: yours.choose()
        onDropped: path => yours.opened(path)
        onPicked: path => yours.picked(path)
        onTuning: path => yours.opened(path)
    }
    WallpaperEditor {
        x: Tokens.settingsCardPad
        width: yours.width - 2 * Tokens.settingsCardPad
        visible: yours.editing !== ""
        path: yours.editing
        colours: yours.colours
        startStrength: yours.editingStrength
        schemeName: yours.schemeName
        onCancelled: yours.cancelled()
        onUsed: strength => yours.used(yours.editing, strength)
    }
}
