-- Игровой режим SP Linux. Подключается из hyprland.lua перед desks.lua.
--
-- Окно игры открывается на своём столе игрового монитора. Пока игра открыта, мышь на соседнем
-- мониторе не отбирает у неё клавиатуру: для этого там нужно щёлкнуть. Игра при этом
-- не сворачивается. Последняя игра закрылась, и всё возвращается как было.
--
-- Настройки в ~/.config/sp-linux/games.conf, их пишет раздел «Игры»:
--   mode = on|off      игровой режим
--   monitor = DP-1     на каком мониторе играть, пусто - на том, где открылась
--   confine = on|off   не выпускать мышь из игры
--   vrr = on|off       частота монитора подстраивается под игру (FreeSync)
--   tearing = on|off   показывать кадр сразу, не дожидаясь монитора
games = {}

local TAG = "sp_game"
local state_path = os.getenv("XDG_RUNTIME_DIR") .. "/sp-game"

local function settings()
    local found = { mode = "on", monitor = "" }
    local config = os.getenv("XDG_CONFIG_HOME") or ((os.getenv("HOME") or "") .. "/.config")
    local file = io.open(config .. "/sp-linux/games.conf")
    if file then
        for line in file:lines() do
            local key, value = line:match("^(%w+) = (.*)$")
            if key then found[key] = value end
        end
        file:close()
    end
    return found
end

-- Свойства окна игры. Правила включаются по метке и только те, что выбраны
local look = hl.window_rule({ name = "sp-game", match = { tag = TAG }, no_anim = true, rounding = 0, border_size = 0, idle_inhibit = "fullscreen" })
-- Вид содержимого Hyprland принимает только до появления окна, метки тогда ещё нет
hl.window_rule({ name = "sp-game-content", match = { class = "^(steam_app_[0-9]+|gamescope)$" }, content = "game" })
local confine = hl.window_rule({ name = "sp-game-confine", match = { tag = TAG }, confine_pointer = true })
local tearing = hl.window_rule({ name = "sp-game-tearing", match = { tag = TAG }, immediate = true })

local function has_tag(window)
    local tags = window.tags
    if type(tags) == "string" then return tags:find(TAG, 1, true) ~= nil end
    for _, tag in ipairs(tags or {}) do
        if tag:gsub("%*$", "") == TAG then return true end
    end
    return false
end
-- Метка остаётся и при выключенном режиме: включат снова, и игра уже известна
function games.is(window) return settings().mode == "on" and has_tag(window) end

-- Steam передаёт каждой игре её номер в переменной SteamAppId. Так узнаём и игры
-- для Linux, у которых имя окна может быть любым.
local function from_steam(pid)
    local file = pid and pid > 0 and io.open("/proc/" .. pid .. "/environ", "rb")
    if not file then return false end
    local text = "\0" .. (file:read("a") or "")
    file:close()
    local id = text:match("%zSteamAppId=(%d+)")
    return id ~= nil and id ~= "0" and id ~= "769"
end

local function detect(window)
    local class = (window.class or ""):lower()
    if class == "steam" or class == "steamwebhelper" then return false end
    return class:match("^steam_app_%d+$") ~= nil or class == "gamescope" or from_steam(window.pid)
end

-- Общие настройки на время игры. Оболочка узнаёт об игре из файла: в нём имя монитора
local last
local function refresh(closing)
    local monitor
    for _, window in ipairs(hl.get_windows()) do
        if has_tag(window) and window.address ~= closing and window.monitor then monitor = window.monitor.name end
    end
    local chosen = settings()
    local playing = monitor ~= nil and chosen.mode == "on"
    look:set_enabled(chosen.mode == "on")
    confine:set_enabled(playing and chosen.confine == "on")
    tearing:set_enabled(playing and chosen.tearing == "on")
    hl.config({
        -- 2: клавиатура остаётся у игры, пока не щёлкнули в другом окне
        input = { follow_mouse = playing and 2 or 1 },
        -- 2: только для окон на весь экран
        misc = { vrr = playing and chosen.vrr == "on" and 2 or 0 },
        general = { allow_tearing = playing and chosen.tearing == "on" },
    })
    local text = playing and monitor or ""
    if text == last then return end
    last = text
    local file = io.open(state_path, "w")
    if file then
        file:write(text, "\n")
        file:close()
    end
end
games.refresh = refresh

-- Новое окно. Ответ true: это игра, размерами окон на столе она не управляется
function games.adopt(window)
    local chosen = settings()
    if chosen.mode ~= "on" then return false end
    if has_tag(window) then return true end
    if not detect(window) then return false end
    hl.dispatch(hl.dsp.window.tag({ tag = "+" .. TAG, window = window }))
    local monitor = chosen.monitor ~= "" and hl.get_monitor(chosen.monitor) or window.monitor
    if monitor then
        -- Второе окно той же игры идёт к первому
        local place
        for _, other in ipairs(hl.get_windows()) do
            if other.address ~= window.address and has_tag(other) and other.workspace and other.monitor and other.monitor.name == monitor.name then place = other.workspace.id end
        end
        local current = window.workspace
        local alone = current and window.monitor and window.monitor.name == monitor.name and current.windows <= 1
        place = place or alone and current.id or desks.quiet(monitor)
        if not current or current.id ~= place then hl.dispatch(hl.dsp.window.move({ workspace = place, window = window })) end
    end
    refresh()
    return true
end

hl.on("window.destroy", function(window) refresh(window and window.address) end)
hl.on("window.move_to_workspace", function(window)
    if window and has_tag(window) then refresh() end
end)
hl.on("config.reloaded", function() refresh() end)
