-- Hyprland для экрана входа: ни клавиш, ни программ, только само окно входа.
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })
hl.config({
    animations = { enabled = false },
    xwayland = { enabled = false },
    input = dofile("/usr/share/sp-linux/keyboard.lua"),
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        force_default_wallpaper = 0,
        disable_hyprland_guiutils_check = true,
        background_color = "rgba(24375cff)",
    },
    ecosystem = { no_update_news = true, no_donation_nag = true },
})
hl.on("hyprland.start", function()
    -- Отметка говорит sp-greeter, что окно закрылось само после входа, а не упало
    hl.exec_cmd("quickshell --path /usr/share/sp-shell/greeter.qml --no-color && touch \"$XDG_RUNTIME_DIR/sp-greeter-ok\"; hyprctl dispatch 'hl.dsp.exit()'")
end)
