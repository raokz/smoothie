import QtQml

QtObject {
    id: holder

    readonly property HeldItem held: HeldItem {}
    readonly property QtObject heldUntyped: held

    function accepts(item: HeldItem): bool {
        return item !== null
    }
    function passesItsItem(): bool {
        return accepts(held)
    }
    function castsItsItem(): bool {
        return (heldUntyped as HeldItem) !== null
    }
}
