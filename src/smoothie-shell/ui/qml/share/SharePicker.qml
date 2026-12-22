pragma ComponentBehavior: Bound
import QtQuick

LayerSurface {
    id: picker

    property bool isOpen: false
    property string here: ""
    property var chosen: null
    property bool answering: false
    property rect drawn
    property bool drawing: false
    property bool previewing: false
    property int previewActive: 1
    property real swipeShift: 0
    property int swipeFrom: 0
    property int swipeTo: 0
    readonly property var waiting: prompts.list.find(p => p.kind === "share") ?? null
    readonly property var asked: waiting ?? (previewing ? preview : null)
    readonly property bool unasked: prompts.ready && !asked
    readonly property var preview: ({
        id: "",
        requester: { app: "Zen Browser", icon: "zen", process: "zen-bin", site: "meet.example.com" },
        screens: [{
            name: Shell.pinnedOutput !== "" ? Shell.pinnedOutput : Shell.outputs[0] ?? "",
            width: width,
            height: height,
            focused: true,
            active: previewActive,
            workspaces: [
                { num: 1, label: "1", key: "1", windows: [
                    { handle: 11, title: "Weekly sync", app: "Zen Browser", icon: "zen", x: 8, y: 40, w: width / 2 - 12, h: height - 48 },
                    { handle: 12, title: "Documents", app: "Files", icon: "org.gnome.Nautilus", x: width / 2 + 4, y: 40, w: width / 2 - 12, h: height / 2 - 26 },
                    { late: true, app: "Terminal", icon: "com.mitchellh.ghostty", x: width / 2 + 4, y: height / 2 + 22, w: width / 2 - 12, h: height / 2 - 30 }
                ] },
                { num: 2, label: "2", key: "2", windows: [
                    { handle: 21, title: "slides.odp", app: "Slides", icon: "libreoffice-impress", x: 8, y: 40, w: width - 16, h: height - 48 }
                ] },
                { num: 3, label: "3", key: "3", windows: [
                    { handle: 31, title: "Alice", app: "Messages", icon: "smoothie-inbox", x: 8, y: 40, w: width / 3, h: height - 48 },
                    { handle: 32, title: "Plan", app: "Notes", icon: "text-editor", x: width / 3 + 16, y: 40, w: 2 * width / 3 - 24, h: height - 48 }
                ] }
            ]
        }]
    })
    readonly property var requester: asked?.requester ?? null
    readonly property string appName: requester?.app ?? ""
    readonly property var asker: ({ name: appName !== "" ? appName : null, site: appName !== "" ? requester?.site ?? null : null })
    readonly property string who: Format.inUseName(asker) + Format.inBrowser(asker)
    readonly property var screens: asked?.screens ?? []
    readonly property var screen: screens.find(s => s.name === here) ?? null
    readonly property var workspaces: screen?.workspaces ?? []
    readonly property int active: screen?.active ?? 0
    readonly property var showing: workspaces.find(w => w.num === active) ?? null
    readonly property var windows: showing?.windows ?? []
    readonly property bool swiping: swipeFrom !== 0
    readonly property bool swipeShowsNeighbour: swiping && swipeTo !== swipeFrom && swipeShift !== 0
    readonly property var chosenWindow: chosen?.kind === "window" ? windowOf(chosen.handle) : null
    readonly property bool screenChosen: chosen?.kind === "screen" && chosen.output === here
    readonly property real veilAlpha: 0.18
    readonly property int dragFrom: 6
    readonly property int smallestArea: 8
    readonly property int edge: 24
    readonly property int enterAfterMs: 300
    readonly property int workspaceSlideMs: 260
    signal gone()

    name: "share"
    layer: LayerSurface.Overlay
    anchors: LayerSurface.AnchorTop | LayerSurface.AnchorBottom | LayerSurface.AnchorLeft | LayerSurface.AnchorRight
    exclusiveZone: -1
    keyboard: LayerSurface.KeyboardExclusive
    output: here

    function send(args: var): void {
        if (args[0] === "preview" && !waiting) {
            previewing = true
            open([])
        }
    }
    function open(a: var): void {
        if (isOpen)
            return
        isOpen = true
        here = startingScreen()
        enterGuard.restart()
        shown = true
        Shell.setShown(name, true)
        scope.forceActiveFocus()
        if (unasked)
            close()
    }
    function close(): void {
        if (!isOpen)
            return
        isOpen = false
        shown = false
        Shell.setShown(name, false)
        chosen = null
        drawing = false
        answering = false
        releaseSwipe()
        previewing = false
        previewActive = 1
        gone()
    }
    function startingScreen(): string {
        const names = screens.map(s => s.name)
        if (names.includes(Shell.pinnedOutput))
            return Shell.pinnedOutput
        if (names.includes(Shell.focusedOutput))
            return Shell.focusedOutput
        return screens.find(s => s.focused)?.name ?? names[0] ?? ""
    }
    function windowOf(handle: int): var {
        for (const space of workspaces)
            for (const window of space.windows)
                if (window.handle === handle)
                    return Object.assign({ num: space.num }, window)
        return null
    }
    function windowsOf(num: int): var {
        return workspaces.find(w => w.num === num)?.windows ?? []
    }
    function indexAt(x: real, y: real): int {
        for (let i = windows.length - 1; i >= 0; --i) {
            const w = windows[i]
            if (x >= w.x && x < w.x + w.w && y >= w.y && y < w.y + w.h)
                return i
        }
        return -1
    }
    function windowAt(x: real, y: real): var {
        return windows[indexAt(x, y)] ?? null
    }
    function followSwipe(to: int, shift: real): void {
        if (!swiping)
            swipeFrom = active
        swipeTo = to
        swipeShift = shift
    }
    function releaseSwipe(): void {
        swipeFrom = 0
        swipeTo = 0
        swipeShift = 0
    }
    function chooseScreen(): void { chosen = { kind: "screen", output: here } }
    function chooseWindow(window: var): void { chosen = { kind: "window", handle: window.handle } }
    function chooseArea(r: rect): void {
        chosen = { kind: "region", output: here, x: r.x, y: r.y, w: r.width, h: r.height }
    }
    function moveTo(output: string): void {
        if (output === here || !screens.some(s => s.name === output))
            return
        here = output
        chosen = null
        drawing = false
        scope.forceActiveFocus()
    }
    function view(num: int): void {
        if (num === active || !workspaces.some(w => w.num === num))
            return
        if (!waiting) {
            previewActive = num
            return
        }
        Core.call("hypr.focus_workspace", { num: num }, Core.logged("share: view workspace"))
    }
    function viewKeyed(typed: string): bool {
        const space = workspaces.find(w => typed !== "" && w.key === typed)
        if (!space)
            return false
        view(space.num)
        return true
    }
    function share(): void {
        if (!asked || answering)
            return
        if (!chosen)
            chooseScreen()
        if (!waiting) {
            close()
            return
        }
        const log = Core.logged("share: answer")
        answering = true
        Core.call("prompt.answer", { id: asked.id, target: chosen }, (ok, reply) => {
            log(ok, reply)
            picker.answering = false
            if (!ok)
                picker.chosen = null
        })
    }
    function cancel(): void {
        if (waiting)
            Core.call("prompt.cancel", { id: waiting.id }, Core.logged("share: cancel"))
        else
            close()
    }
    function stepBack(): void {
        pointer.spent = pointer.pressed
        if (drawing)
            drawing = false
        else if (chosen)
            chosen = null
        else
            cancel()
    }
    function labelOf(choice: var): string {
        if (!choice)
            return ""
        if (choice.kind === "screen")
            return "the whole screen"
        if (choice.kind === "region")
            return "this part"
        return windowOf(choice.handle)?.app ?? "this window"
    }

    onWaitingChanged: {
        if (!waiting || !previewing)
            return
        previewing = false
        previewActive = 1
        chosen = null
        drawing = false
        here = startingScreen()
    }
    onUnaskedChanged: {
        if (unasked)
            close()
    }
    onAskedChanged: {
        if (asked && !screens.some(s => s.name === here))
            here = startingScreen()
    }
    onScreensChanged: {
        if (chosen && chosen.kind !== "window" && !screens.some(s => s.name === chosen.output))
            chosen = null
    }
    onChosenWindowChanged: {
        if (chosen?.kind === "window" && !chosenWindow)
            chosen = null
    }

    onActiveChanged: {
        if (!swiping)
            settling.restart()
    }

    Timer {
        id: enterGuard
        interval: picker.enterAfterMs
    }

    Timer {
        id: settling
        interval: picker.workspaceSlideMs
    }

    WorkspaceSwipe {
        output: picker.here
        listening: picker.isOpen
        onFollowed: (to, shift) => picker.followSwipe(to, shift)
        onReleased: picker.releaseSwipe()
    }

    Topic {
        id: prompts
        name: "prompts"
    }

    OtherScreens {
        active: picker.isOpen
        name: "share.elsewhere"
        here: picker.here
        shown: picker.shown
        onPressed: (output, button, x, y) => picker.moveTo(output)
    }

    FocusScope {
        id: scope
        objectName: "share.keys"
        width: picker.width
        height: picker.height
        focus: true
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape)
                picker.stepBack()
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                if (!enterGuard.running)
                    picker.share()
            }
            else if (!picker.viewKeyed(event.text))
                return
            event.accepted = true
        }

        RoundedBox {
            anchors.fill: parent
            visible: picker.chosen?.kind !== "region" && !picker.drawing
            color: Theme.alpha("black", picker.veilAlpha)
        }

        ShareArea {
            anchors.fill: parent
            visible: picker.drawing || (picker.chosen?.kind === "region" && picker.chosen.output === picker.here)
            hole: picker.drawing ? picker.drawn
                : picker.chosen?.kind === "region" ? Qt.rect(picker.chosen.x, picker.chosen.y, picker.chosen.w, picker.chosen.h)
                : Qt.rect(0, 0, 0, 0)
        }

        Component {
            id: windowFrame
            ShareFrame {
                required property var modelData
                required property int index
                x: modelData.x
                y: modelData.y
                width: modelData.w
                height: modelData.h
                late: modelData.late === true
                label: late ? `Opened after ${picker.who} asked` : `Share ${modelData.app}`
                chosen: !late && picker.chosen?.kind === "window" && picker.chosen.handle === modelData.handle
                hovered: !picker.screenChosen && !picker.swiping && pointer.containsMouse && pointer.under === index
            }
        }

        Item {
            anchors.fill: parent
            visible: !picker.drawing && picker.chosen?.kind !== "region"
            opacity: settling.running ? 0 : 1
            Behavior on opacity { NumberAnimation { duration: Tokens.stateMs } }

            Item {
                width: picker.width
                height: picker.height
                x: picker.swiping ? -picker.swipeShift * picker.width : 0
                Repeater {
                    model: picker.swiping ? picker.windowsOf(picker.swipeFrom) : picker.windows
                    delegate: windowFrame
                }
            }
            Item {
                width: picker.width
                height: picker.height
                visible: picker.swipeShowsNeighbour
                x: (Math.sign(picker.swipeShift) - picker.swipeShift) * picker.width
                Repeater {
                    model: picker.swipeShowsNeighbour ? picker.windowsOf(picker.swipeTo) : []
                    delegate: windowFrame
                }
            }
        }

        ShareFrame {
            anchors.fill: parent
            visible: picker.screenChosen
            corner: Tokens.window
            label: picker.screens.length > 1 ? `Whole screen: ${picker.here}` : "Whole screen"
            chosen: true
        }

        MouseArea {
            id: pointer
            objectName: "share.pointer"
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            hoverEnabled: true
            preventStealing: true
            cursorShape: picker.drawing ? Qt.CrossCursor : underOffered ? Qt.PointingHandCursor : Qt.ArrowCursor
            property point start
            property bool spent: false
            readonly property int under: picker.indexAt(mouseX, mouseY)
            readonly property bool underOffered: under >= 0 && picker.windows[under].late !== true

            onPressed: mouse => {
                start = Qt.point(mouse.x, mouse.y)
                spent = false
            }
            onPositionChanged: mouse => {
                if (!pressed || spent)
                    return
                const x = Math.max(0, Math.min(mouse.x, picker.width))
                const y = Math.max(0, Math.min(mouse.y, picker.height))
                const w = Math.abs(x - start.x)
                const h = Math.abs(y - start.y)
                if (!picker.drawing && w + h < picker.dragFrom)
                    return
                picker.drawing = true
                picker.drawn = Qt.rect(Math.min(x, start.x), Math.min(y, start.y), w, h)
            }
            onReleased: mouse => {
                if (spent)
                    return
                if (picker.drawing) {
                    picker.drawing = false
                    if (picker.drawn.width >= picker.smallestArea && picker.drawn.height >= picker.smallestArea)
                        picker.chooseArea(picker.drawn)
                    return
                }
                const window = picker.windowAt(mouse.x, mouse.y)
                if (window && window.late !== true) {
                    picker.chooseWindow(window)
                    if (!enterGuard.running)
                        picker.share()
                } else
                    picker.chooseScreen()
            }
            onCanceled: picker.drawing = false
        }

        ShareNote {
            picker: picker
            x: (picker.width - width) / 2
            y: picker.edge
            shown: picker.shown && !picker.drawing
        }

        ShareStrip {
            picker: picker
            x: (picker.width - width) / 2
            y: picker.height - height - picker.edge
            shown: picker.shown && !picker.drawing && picker.workspaces.length > 1
        }
    }
}
