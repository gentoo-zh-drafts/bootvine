Output recordings/boot-on-vt.gif

Require boot-on-vt

Set Shell bash
Set FontFamily "JetBrainsMono Nerd Font Mono"
Set FontSize 22
Set Width 1380
Set Height 980
Set Padding 16
Set Theme "Builtin Dark"
Set TypingSpeed 0
Set Framerate 10

Hide
Type "clear && boot-on-vt"
Enter
Show

Wait+Screen@60s /0 running.*0 waiting/
Sleep 2s
Hide
