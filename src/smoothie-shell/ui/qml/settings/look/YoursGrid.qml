pragma ComponentBehavior: Bound
import QtQuick

WallpaperTiles {
    id: grid

    required property var kept
    required property string current
    required property list<string> colours
    required property bool recolour
    required property real defaultStrength
    required property bool choosing
    required property InFlight pictureTry
    required property ScrollBox box
    required property bool steady
    required property var removeKept
    signal adding()
    signal dropped(string path)
    signal picked(string path)
    signal tuning(string path)

    readonly property list<string> keptPaths: kept.map(picture => picture.path)

    function shownPaths(): list<string> {
        const paths = []
        for (let i = 0; i < shown.count; ++i)
            paths.push(shown.get(i).keptPath)
        return paths
    }
    function dropGone(): void {
        for (let i = shown.count - 1; i >= 0; --i)
            if (!keptPaths.includes(shown.get(i).keptPath))
                shown.remove(i)
    }
    function addNew(): void {
        const had = shownPaths()
        const added = kept.filter(picture => !had.includes(picture.path))
        for (const picture of added.reverse())
            shown.insert(0, { keptPath: picture.path, keptName: picture.name ?? "", keptStrength: picture.strength ?? grid.defaultStrength })
    }
    function followOrder(): void {
        const order = shownPaths()
        for (let at = 0; at < keptPaths.length; ++at) {
            const from = order.indexOf(keptPaths[at])
            if (from === at)
                continue
            shown.move(from, at, 1)
            order.splice(at, 0, order.splice(from, 1)[0])
        }
    }
    function refreshed(): void {
        for (let i = 0; i < shown.count; ++i) {
            const picture = kept.find(picture => picture.path === shown.get(i).keptPath)
            const name = picture?.name ?? ""
            const strength = picture?.strength ?? grid.defaultStrength
            if (shown.get(i).keptName !== name)
                shown.setProperty(i, "keptName", name)
            if (shown.get(i).keptStrength !== strength)
                shown.setProperty(i, "keptStrength", strength)
        }
    }
    function sync(): void {
        dropGone()
        refreshed()
        addNew()
        if (!steady)
            followOrder()
    }
    onKeptChanged: sync()
    onSteadyChanged: if (!steady) followOrder()
    Component.onCompleted: sync()

    ListModel { id: shown }

    DropZone {
        width: grid.tileWidth
        height: grid.tileHeight
        glyph: Tokens.glyphPlus
        text: "Add picture"
        busy: grid.choosing
        onClicked: grid.adding()
        onDropped: path => grid.dropped(path)
    }

    Repeater {
        model: shown
        WallpaperTile {
            id: tile
            required property string keptPath
            required property string keptName
            required property real keptStrength
            readonly property bool wanted: grid.visible && nearness.near
            property bool seen: false
            onWantedChanged: if (wanted) seen = true
            Component.onCompleted: if (wanted) seen = true
            NearView {
                id: nearness
                box: grid.box
                item: tile
                ahead: Tokens.wallpaperSeenAhead
            }
            InFlight { id: removal }
            width: grid.tileWidth
            height: grid.tileHeight
            source: tile.seen && grid.visible ? Tokens.fileUrl(tile.keptPath) : ""
            colours: grid.colours
            recolour: grid.recolour
            strength: tile.keptStrength
            name: tile.keptName
            chosen: "file:" + tile.keptPath === grid.current
            busy: grid.pictureTry.runsFor(tile.keptPath) || removal.running
            removable: true
            tunable: grid.recolour
            onTuneAsked: grid.tuning(tile.keptPath)
            onPicked: grid.picked(tile.keptPath)
            onRemoved: removal.run(tile.keptPath, done => grid.removeKept(tile.keptPath, done))
        }
    }
}
