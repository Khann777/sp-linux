import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    title: "Вид"

    Card {
        title: "Тема"
        Choices {
            options: [{ value: true, label: "Тёмная" }, { value: false, label: "Светлая" }]
            value: Settings.dark
            onChosen: value => Settings.dark = value
        }
    }
    Card {
        title: "Цвет"
        RowLayout {
            spacing: 6
            Repeater {
                model: Object.keys(Theme.accents)
                Swatch {
                    required property string modelData
                    tint: Theme.accentOf(modelData)
                    chosen: Settings.accent === modelData
                    onClicked: Settings.accent = modelData
                }
            }
        }
    }
    Card {
        title: "Размер текста"
        Choices {
            options: [{ value: 13, label: "Мелкий" }, { value: 14, label: "Обычный" }, { value: 16, label: "Крупный" }, { value: 18, label: "Очень крупный" }]
            value: Settings.textSize
            onChosen: value => Settings.textSize = value
        }
    }
    Card {
        SwitchRow {
            icon: "bell-off"
            label: "Не беспокоить"
            note: "Уведомления копятся в списке, но не всплывают"
            on: Settings.quiet
            onClicked: Settings.quiet = !Settings.quiet
        }
    }
}
