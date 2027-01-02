import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Имя для новой папки или переименования
Dialog {
    id: root
    property string button
    property var action

    // selected - сколько первых букв выделить: окончание файла обычно не меняют
    function ask(title: string, name: string, selected: int, button: string, action: var): void {
        [root.title, root.button, root.action, root.visible] = [title, button, action, true];
        field.text = name;
        field.input.forceActiveFocus();
        field.input.select(0, selected);
    }
    function apply(): void {
        const name = field.text.trim();
        if (name === "")
            return;
        close();
        action(name);
    }
    Field { id: field; onAccepted: root.apply() }
    Label { visible: field.text.includes("/"); text: "В имени нельзя использовать знак /"; color: Theme.danger }
    RowLayout {
        spacing: 8
        Item { Layout.fillWidth: true }
        Button { label: "Отмена"; onClicked: root.close() }
        Button { label: root.button; main: true; enabled: field.text.trim() !== "" && !field.text.includes("/"); onClicked: root.apply() }
    }
}
