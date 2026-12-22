pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: removal

    required property Menu menu
    property bool shown: false
    property list<string> names
    property string asked
    property string jobNotice
    signal started()
    signal failed(string problem)

    readonly property var job: flow.job
    readonly property bool jobRuns: flow.ourJobRuns
    readonly property bool busy: asked !== "" || jobRuns

    function works(name: string): bool {
        return asked === name || (jobRuns && job.title === name)
    }
    function blockedWords(name: string): string {
        return busy && !works(name) ? "Another removal is under way" : ""
    }
    function stageOf(name: string): string {
        return jobRuns && job.title === name ? Format.storeStage(job) : ""
    }
    function progressOf(name: string): real {
        const share = jobRuns && job.title === name ? job.fraction : null
        return share === null || share === undefined ? -1 : share
    }
    function ask(button: Item, pkg: string, name: string): void {
        menu.confirm(button, "Remove", `Remove ${name} from this computer?`, () => removal.remove(pkg, name))
    }
    function remove(pkg: string, name: string): void {
        started()
        jobNotice = ""
        asked = name
        flow.askWith("store.plan", { kind: "packages", title: name, remove: [pkg] }, "remove", "")
    }
    function cancel(): void {
        Core.call("store.cancel", { job: flow.job.id }, Core.logged("extensions: cancel a removal"))
    }
    function ended(problem: string, notice: string): void {
        if (problem !== "")
            failed(problem)
        jobNotice = notice
        asked = ""
    }

    PlanFlow {
        id: flow
        follows: removal.shown || removal.asked !== ""
        seeing: removal.shown
        jobTitles: removal.names
        changedWords: "The extension was removed"
        onDropped: removal.asked = ""
        onOurJobEnded: (ended, problem, notice) => removal.ended(problem, notice)
    }
}
