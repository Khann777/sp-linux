-- Мониторы, настроенные человеком в разделе «Экраны». Лежат в ~/.config/sp-linux/monitors.conf,
-- по строке на разъём: имя|разрешение@частота|место|масштаб|поворот или имя|off
local config = os.getenv("XDG_CONFIG_HOME") or ((os.getenv("HOME") or "") .. "/.config")
local file = io.open(config .. "/sp-linux/monitors.conf")
if file then
    for line in file:lines() do
        local name, mode, place, scale, turn = line:match("^([^|]+)|([^|]+)|([^|]+)|([^|]+)|(%d)$")
        if name then
            hl.monitor({ output = name, mode = mode, position = place, scale = tonumber(scale) or "auto", transform = tonumber(turn) })
        elseif line:match("^[^|]+|off$") then
            hl.monitor({ output = line:match("^[^|]+"), disabled = true })
        end
    end
    file:close()
end
