pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: view

    required property var report
    required property real maxHeight

    spacing: Tokens.gap

    ScrollBox {
        id: logBox
        width: view.width - code.width - Tokens.gap
        maxHeight: view.maxHeight

        Txt {
            width: parent.width
            role: view.report.failed ? "danger" : view.report.text === undefined ? "sub" : "caption"
            mono: view.report.text !== undefined
            wrapMode: Text.WrapAnywhere
            text: view.report.failed ? InstallerWords.finish.unreadable
                : view.report.text ?? InstallerWords.finish.reading
            onTextChanged: logBox.toEnd(false)
        }
    }
    Column {
        id: code
        spacing: Tokens.controlGap
        visible: (view.report.link ?? "") !== ""

        QrTile {
            box: Math.min(Tokens.installerReportQrSize, view.maxHeight - codeCaption.height - code.spacing)
            paper: true
            rows: code.visible ? QrMatrix.rowsOf(view.report.link) : []
            Accessible.role: Accessible.Graphic
            Accessible.name: InstallerWords.finish.code
        }
        Txt {
            id: codeCaption
            width: Tokens.installerReportQrSize
            role: "caption"
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: InstallerWords.finish.codeCaption
        }
    }
}
