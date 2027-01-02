-- Настройки Hyprland для SP Linux.
-- Справка: https://wiki.hypr.land/0.55.0/Configuring/Start/

-- Любой монитор: родное разрешение, масштаб подбирается сам
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })
-- То, что человек выбрал в настройках. Нет такого монитора - строка просто не сработает
dofile("/usr/share/sp-linux/monitors.lua")

hl.config({
    general = {
        gaps_in = 4,
        gaps_out = 8,
        border_size = 2,
        col = { active_border = "rgba(f2a65aff)", inactive_border = "rgba(34405cff)" },
        resize_on_border = true,
        layout = "dwindle",
    },
    decoration = {
        rounding = 10,
        -- Тень и размытие заметно нагружают видеокарту, а пользы мало
        shadow = { enabled = false },
        blur = { enabled = false },
    },
    dwindle = { preserve_split = true },
    input = dofile("/usr/share/sp-linux/keyboard.lua"),
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        force_default_wallpaper = 0,
        disable_hyprland_guiutils_check = true,
        -- Если оболочка упадёт при запертом экране, новая сможет запереть его снова
        allow_session_lock_restore = true,
        background_color = "rgba(24375cff)",
    },
    ecosystem = { no_update_news = true, no_donation_nag = true },
})

-- Установщик: отдельное окно по центру, а не плитка рядом с другими программами
hl.window_rule({
    name = "installer",
    match = { class = "io.calamares.calamares" },
    float = true,
    size = "940 640",
    center = true,
})

-- Короткие анимации: видно, что куда делось, но ждать не приходится
hl.curve("sp", { type = "bezier", points = { { 0.2, 0.9 }, { 0.3, 1 } } })
hl.animation({ leaf = "global", enabled = true, speed = 2, bezier = "sp" })
hl.animation({ leaf = "windowsIn", enabled = true, speed = 2, bezier = "sp", style = "popin 92%" })
hl.animation({ leaf = "workspaces", enabled = true, speed = 2.5, bezier = "sp", style = "slide" })

dofile("/usr/share/sp-linux/games.lua")
dofile("/usr/share/sp-linux/desks.lua")

-- Клавиши. SUPER - клавиша с логотипом Windows
local function app(cmd)
    -- Каждая программа живёт в своей группе systemd, отдельно от оболочки
    return hl.dsp.exec_cmd("systemd-run --user --scope --quiet --collect --slice=app.slice " .. cmd)
end

-- Сочетания берём из keys.conf, сначала общего, потом личного: личное важнее
local keys = {}
local function read_keys(path, pattern)
    local file = io.open(path)
    if not file then return end
    for line in file:lines() do
        local id, combo = line:match(pattern)
        if id then keys[id] = combo end
    end
    file:close()
end
local config = os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")
read_keys("/usr/share/sp-linux/keys.conf", "^([%w]+) | ([^|]-) | ")
read_keys(config .. "/sp-linux/keys.conf", "^([%w]+) = (.+)$")

local function key(id, action)
    if not keys[id] or keys[id] == "нет" then return end
    -- Ошибка в одном сочетании не должна оставить без остальных
    if not pcall(hl.bind, keys[id], action) then print("sp-linux: не понял сочетание " .. id .. ": " .. keys[id]) end
end

-- Нажать и отпустить SUPER: меню программ
hl.bind("SUPER + SUPER_L", hl.dsp.global("sp:launcher"), { release = true })
key("terminal", app("foot"))
key("browser", app("firefox-esr"))
key("files", app("sp-open files"))
key("settings", app("sp-open settings"))
key("games", app("sp-open games"))
key("ai", app("sp-open ai"))
key("monitor", app("sp-open monitor"))
-- Окна оболочки
for _, name in ipairs({ "overview", "keys", "notifications", "control", "lock", "fps" }) do
    key(name, hl.dsp.global("sp:" .. name))
end

key("close", hl.dsp.window.close())
key("fullscreen", hl.dsp.window.fullscreen())
key("float", hl.dsp.window.float({ action = "toggle" }))
key("cycle", hl.dsp.window.cycle_next())
key("mode", function() desks.toggle_mode() end)
-- Пустой режим: в нём сочетания не работают, поэтому настройки могут записать новое
-- Совсем пустой режим Hyprland не создаёт, поэтому в нём одна клавиша, которой нет на клавиатурах
hl.define_submap("sp-record", function() hl.bind("SUPER + CTRL + ALT + SHIFT + F24", hl.dsp.submap("reset")) end)

for _, dir in ipairs({ "left", "right", "up", "down" }) do
    hl.bind("SUPER + " .. dir, hl.dsp.focus({ direction = dir }))
    hl.bind("SUPER + SHIFT + " .. dir, hl.dsp.window.move({ direction = dir }))
end
-- Столы: у каждого монитора свои, подробности в desks.lua
for i = 1, 7 do
    hl.bind("SUPER + " .. i, function() desks.go(i) end)
    hl.bind("SUPER + SHIFT + " .. i, function() desks.send(i) end)
end
hl.bind("SUPER + mouse_down", function() desks.step(1) end)
hl.bind("SUPER + mouse_up", function() desks.step(-1) end)

-- Перейти на соседний монитор или перенести туда окно
for _, dir in ipairs({ "left", "right" }) do
    hl.bind("SUPER + CTRL + " .. dir, hl.dsp.focus({ monitor = dir:sub(1, 1) }))
    hl.bind("SUPER + CTRL + SHIFT + " .. dir, hl.dsp.window.move({ monitor = dir:sub(1, 1) }))
end
hl.bind("SUPER + mouse:272", hl.dsp.window.drag(), { mouse = true })
hl.bind("SUPER + mouse:273", hl.dsp.window.resize(), { mouse = true })

local sink = "@DEFAULT_AUDIO_SINK@"
hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("wpctl set-volume -l 1 " .. sink .. " 5%+"), { repeating = true })
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("wpctl set-volume " .. sink .. " 5%-"), { repeating = true })
hl.bind("XF86AudioMute", hl.dsp.exec_cmd("wpctl set-mute " .. sink .. " toggle"))

-- Запуск оболочки: передаём окружение systemd и включаем sp-session.target
hl.on("hyprland.start", function()
    hl.exec_cmd("dbus-update-activation-environment --systemd --all && systemctl --user start sp-session.target")
end)
hl.on("hyprland.shutdown", function()
    os.execute("systemctl --user stop sp-session.target")
end)
