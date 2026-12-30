-- Раскладки берём из /etc/default/keyboard: туда их пишет установщик.
-- Общий файл для рабочего стола и экрана входа.
local kb = {}
local file = io.open("/etc/default/keyboard")
if file then
    for line in file:lines() do
        local key, value = line:match('^%s*(XKB%u+)%s*=%s*"?([^"]*)"?')
        if key then kb[key] = value end
    end
    file:close()
end
return {
    kb_layout = kb.XKBLAYOUT or "us,ru",
    kb_variant = kb.XKBVARIANT or "",
    kb_model = kb.XKBMODEL or "",
    kb_options = kb.XKBOPTIONS or "grp:alt_shift_toggle",
    follow_mouse = 1,
}
