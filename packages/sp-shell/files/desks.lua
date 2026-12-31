-- Столы SP Linux: у каждого монитора свои, от 1 до 7. Подключается из hyprland.lua.
--
-- Внутри Hyprland номера столов общие для всех мониторов. Поэтому первому монитору
-- достаются номера 1...7, второму 11...17, третьему 21...27. Последняя цифра и есть
-- номер, который видит человек.
local COUNT = 7

desks = {}

-- Состояние лежит в файле: его читает оболочка, и оно переживает перезагрузку настроек.
-- Первая строка: номера столов, где включены обычные окна (остальные работают плиткой).
-- Дальше по строке на монитор: его место и имя разъёма.
-- Если монитор отключить и подключить снова, он получит обратно свои столы с окнами.
local state_path = (os.getenv("XDG_RUNTIME_DIR") or "/tmp") .. "/sp-desks"
local free, slots, slot_count = {}, {}, 0
do
    local file = io.open(state_path)
    if file then
        for id in (file:read("l") or ""):gmatch("%d+") do free[tonumber(id)] = true end
        for line in file:lines() do
            local index, name = line:match("^(%d+) (.+)$")
            if index then
                slots[name] = tonumber(index)
                slot_count = math.max(slot_count, slots[name] + 1)
            end
        end
        file:close()
    end
end

local function save()
    local ids, lines = {}, {}
    for id in pairs(free) do ids[#ids + 1] = id end
    table.sort(ids)
    for name, index in pairs(slots) do lines[#lines + 1] = index .. " " .. name end
    table.sort(lines)
    local file = io.open(state_path, "w")
    if file then
        file:write(table.concat(ids, " "), "\n", table.concat(lines, "\n"), "\n")
        file:close()
    end
end

local ruled = {}

local function slot(monitor)
    local index = slots[monitor.name]
    if not index then
        index = slot_count
        slots[monitor.name] = index
        slot_count = slot_count + 1
        save()
    end
    if not ruled[index] then
        ruled[index] = true
        for n = 1, COUNT do
            hl.workspace_rule({ workspace = tostring(index * 10 + n), monitor = monitor.name, default = n == 1 })
        end
    end
    return index
end

-- Hyprland сам даёт новому монитору ближайший свободный номер, например 2.
-- Переводим такой монитор на его первый стол.
local function settle()
    local monitors = hl.get_monitors()
    table.sort(monitors, function(a, b) return a.id < b.id end)
    local focused = hl.get_active_monitor()
    for _, monitor in ipairs(monitors) do
        local base = slot(monitor) * 10
        local current = monitor.active_workspace
        if current and current.id > 0 and (current.id <= base or current.id > base + COUNT) then
            hl.dispatch(hl.dsp.focus({ monitor = monitor.name }))
            hl.dispatch(hl.dsp.focus({ workspace = base + 1 }))
        end
    end
    if focused then hl.dispatch(hl.dsp.focus({ monitor = focused.name })) end
end

local function desk_id(n)
    local monitor = hl.get_active_monitor()
    return monitor and slot(monitor) * 10 + n
end

function desks.go(n)
    local id = desk_id(n)
    if id then hl.dispatch(hl.dsp.focus({ workspace = id })) end
end

-- Стол для игры: тот, что открыт на мониторе, если на нём пусто, иначе последний пустой
function desks.quiet(monitor)
    local base, busy = slot(monitor) * 10, {}
    for _, workspace in ipairs(hl.get_workspaces()) do busy[workspace.id] = workspace.windows > 0 end
    local current = monitor.active_workspace
    if current and current.id > base and not busy[current.id] then return current.id end
    for n = COUNT, 1, -1 do
        if not busy[base + n] then return base + n end
    end
    return base + COUNT
end

function desks.send(n)
    local id = desk_id(n)
    if id and hl.get_active_window() then hl.dispatch(hl.dsp.window.move({ workspace = id })) end
end

-- Соседний стол этого монитора, по кругу
function desks.step(delta)
    local current = hl.get_active_workspace()
    if current and current.id > 0 then desks.go((current.id % 10 - 1 + delta) % COUNT + 1) end
end

-- Обычные окна или плитка для целого стола. Окна, которые были обычными сами по себе
-- (диалоги, установщик), остаются обычными: отмечаем только те, что освободили мы.
local TAG = "sp_free"

local function has_tag(window)
    local tags = window.tags
    if type(tags) == "string" then return tags:find(TAG, 1, true) ~= nil end
    for _, tag in ipairs(tags or {}) do
        if tag:gsub("%*$", "") == TAG then return true end
    end
    return false
end

-- Плитка занимает весь экран, поэтому освобождённому окну даём разумный размер
-- и ставим со сдвигом от предыдущего, чтобы были видны все
local BAR = 36
local cascade = 0

local function arrange(window)
    local monitor = window.monitor
    if not monitor then return end
    local width, height = monitor.width / monitor.scale, monitor.height / monitor.scale - BAR
    local w, h = math.floor(width * 0.62), math.floor(height * 0.72)
    local shift = cascade % 5
    cascade = cascade + 1
    hl.dispatch(hl.dsp.window.resize({ x = w, y = h, window = window }))
    hl.dispatch(hl.dsp.window.move({
        x = math.floor(monitor.x + width * 0.06 + shift * width * 0.07),
        y = math.floor(monitor.y + BAR + height * 0.05 + shift * height * 0.05),
        window = window,
    }))
end

local function release(window)
    if window.floating or window.fullscreen ~= 0 then return end
    hl.dispatch(hl.dsp.window.tag({ tag = "+" .. TAG, window = window }))
    hl.dispatch(hl.dsp.window.float({ action = "on", window = window }))
    arrange(window)
end

local function tile(window)
    if not has_tag(window) then return end
    hl.dispatch(hl.dsp.window.tag({ tag = "-" .. TAG, window = window }))
    hl.dispatch(hl.dsp.window.float({ action = "off", window = window }))
end

local function apply(window, id)
    if free[id] then release(window) else tile(window) end
end

function desks.toggle_mode()
    local workspace = hl.get_active_workspace()
    if not workspace or workspace.id < 1 then return end
    free[workspace.id] = not free[workspace.id] or nil
    save()
    for _, window in ipairs(hl.get_workspace_windows(workspace)) do
        if not games.is(window) then apply(window, workspace.id) end
    end
end

-- Новое или перенесённое окно подчиняется режиму стола, на который попало
local function adopt(window)
    -- Игра сама решает, какого размера ей быть
    if window and games.adopt(window) then return end
    if window and window.workspace then apply(window, window.workspace.id) end
end
hl.on("window.open", adopt)
hl.on("window.move_to_workspace", adopt)

hl.on("monitor.added", settle)
hl.on("hyprland.start", settle)
hl.on("config.reloaded", settle)
