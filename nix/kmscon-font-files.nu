#!/usr/bin/env nu

def matched-font [family: string, style: string]: nothing -> record<families: list<string>, file: string> {
  let match = fc-match --format '%{family}|%{file}' $"($family):style=($style)" | parse "{families}|{file}" | first
  {families: ($match.families | split row ","), file: $match.file}
}

const NERD_FONT_SPINNER_START = 0xee06

def covers-nerd-font-spinner []: string -> bool {
  fc-query --format '%{charset}' $in
  | split row " "
  | where $it != ""
  | each {|charset_range| $charset_range | split row "-" | each {|bound| $"0x($bound)" | into int } }
  | any {|bounds| ($bounds | first) <= $NERD_FONT_SPINNER_START and $NERD_FONT_SPINNER_START <= ($bounds | last) }
}

def main [family: string, output: path]: nothing -> nothing {
  $env.XDG_CACHE_HOME = $env.TMPDIR
  mkdir $output
  for style in [Regular Bold] {
    let font = matched-font $family $style
    if $family != "monospace" and $family not-in $font.families {
      error make {msg: $"font.name '($family)' matches no family in font.package; fontconfig picked ($font.families | str join ', ')"}
    }
    if $style == "Regular" and $family != "monospace" and not ($font.file | covers-nerd-font-spinner) {
      print --stderr $"warning: font.name '($family)' \(($font.file | path basename)\) has no Nerd Font glyphs: bootvine draws no icons and a | / - \\ spinner; a Nerd Font family such as '($family) Nerd Font Mono' adds them"
    }
    cp --preserve [] $font.file $output
  }
}
