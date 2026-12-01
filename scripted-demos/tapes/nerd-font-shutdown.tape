Output recordings/nerd-font-shutdown.gif

Require scripted-shutdown

Set Shell bash
Set FontFamily "JetBrainsMono Nerd Font Mono"
Set FontSize 22
Set Width 1380
Set Height 980
Set Padding 16
Set Theme "Monokai Vivid"
Set TypingSpeed 0
Set Framerate 10

Hide
Type "clear && scripted-shutdown --nerd-font"
Enter
Show

Wait+Screen@60s /0 running.*0 waiting/
Sleep 2s
Hide
