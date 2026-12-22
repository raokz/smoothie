pragma ComponentBehavior: Bound
import QtQuick

AppPairList {
    id: categoryPage

    required property var category

    property string chip: ""
    readonly property string categoryId: category?.id ?? ""
    readonly property var chips: category?.chips ?? []
    readonly property string listed: chip === "" ? Core.segment(categoryId) : `${Core.segment(categoryId)}/${Core.segment(chip)}`

    onCategoryIdChanged: {
        chip = ""
        cursor = -1
        toTop()
    }

    rows: categoryTopic.rows

    Topic {
        id: categoryTopic
        name: categoryPage.categoryId !== "" ? `store.category/${categoryPage.listed}` : ""
    }

    header: Column {
        width: categoryPage.columnWidth
        topPadding: Tokens.storePageTop
        bottomPadding: Tokens.storeGap
        spacing: Tokens.storeTitleBelow

        Txt {
            width: parent.width
            role: "display"
            wrapMode: Text.Wrap
            text: categoryPage.category?.name ?? ""
        }
        PillRow {
            width: parent.width
            visible: categoryPage.chips.length > 0
            choices: [{ key: "", name: "All" }].concat(categoryPage.chips.map(subcategory => ({ key: subcategory.id, name: subcategory.name })))
            chosen: categoryPage.chip
            onPicked: key => categoryPage.chip = key
        }
        Txt {
            width: parent.width
            visible: categoryTopic.ready && categoryPage.shownCount === 0
            topPadding: Tokens.storeEmptyPad
            bottomPadding: Tokens.storeEmptyPad
            role: "empty"
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: "No apps here yet"
        }
    }
}
