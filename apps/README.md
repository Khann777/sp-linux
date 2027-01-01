Свои приложения на Qt 6 / QML: `settings` (настройки), `programs` (SP Install) и `games` (игры).

Запускаются через Quickshell отдельным процессом, только пока открыто окно. Точки входа лежат в
`shell/settings.qml`, `shell/programs.qml` и `shell/games.qml`: так у приложений и оболочки общие цвета, кнопки и службы.
