-- Настройки Hyprland для SP Linux.
-- Справка: https://wiki.hypr.land/0.55.0/Configuring/Start/

-- Раскладки берём из /etc/default/keyboard: туда их пишет установщик
local function keyboard()
    local kb = {}
    local file = io.open("/etc/default/keyboard")
    if file then
        for line in file:lines() do
            local key, value = line:match('^%s*(XKB%u+)%s*=%s*"?([^"]*)"?')
            if key then kb[key] = value end
        end
        file:close()
    end
    return kb
end
local kb = keyboard()

-- Любой монитор: родное разрешение, масштаб подбирается сам
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })

hl.config({
    general = {
        gaps_in = 4,
        gaps_out = 8,
        border_size = 2,
        col = { active_border = "rgba(f2a65aff)", inactive_border = "rgba(2a2e37ff)" },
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
    input = {
        kb_layout = kb.XKBLAYOUT or "us,ru",
        kb_variant = kb.XKBVARIANT or "",
        kb_model = kb.XKBMODEL or "",
        kb_options = kb.XKBOPTIONS or "grp:alt_shift_toggle",
        follow_mouse = 1,
    },
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        force_default_wallpaper = 0,
        disable_hyprland_guiutils_check = true,
        background_color = "rgba(14161bff)",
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

-- Клавиши. SUPER - клавиша с логотипом Windows
local function app(cmd)
    -- Каждая программа живёт в своей группе systemd, отдельно от оболочки
    return hl.dsp.exec_cmd("systemd-run --user --scope --quiet --collect --slice=app.slice " .. cmd)
end

-- Нажать и отпустить SUPER: меню программ
hl.bind("SUPER + SUPER_L", hl.dsp.global("sp:launcher"), { release = true })
hl.bind("SUPER + Return", app("foot"))
hl.bind("SUPER + B", app("firefox-esr"))
hl.bind("SUPER + E", app("thunar"))

hl.bind("SUPER + Q", hl.dsp.window.close())
hl.bind("SUPER + F", hl.dsp.window.fullscreen())
hl.bind("SUPER + V", hl.dsp.window.float({ action = "toggle" }))
hl.bind("ALT + Tab", hl.dsp.window.cycle_next())

for _, dir in ipairs({ "left", "right", "up", "down" }) do
    hl.bind("SUPER + " .. dir, hl.dsp.focus({ direction = dir }))
    hl.bind("SUPER + SHIFT + " .. dir, hl.dsp.window.move({ direction = dir }))
end
for i = 1, 9 do
    hl.bind("SUPER + " .. i, hl.dsp.focus({ workspace = i }))
    hl.bind("SUPER + SHIFT + " .. i, hl.dsp.window.move({ workspace = i }))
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
