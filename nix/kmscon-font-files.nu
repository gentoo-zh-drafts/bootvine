#!/usr/bin/env nu

def matched-font [family: string, style: string]: nothing -> record<families: list<string>, file: string> {
  let match = fc-match --format '%{family}|%{file}' $"($family):style=($style)" | parse "{families}|{file}" | first
  {families: ($match.families | split row ","), file: $match.file}
}

def main [family: string, output: path]: nothing -> nothing {
  $env.XDG_CACHE_HOME = $env.TMPDIR
  mkdir $output
  for style in [Regular Bold] {
    let font = matched-font $family $style
    if $family != "monospace" and $family not-in $font.families {
      error make {msg: $"font.name '($family)' matches no family in font.package; fontconfig picked ($font.families | str join ', ')"}
    }
    cp --preserve [] $font.file $output
  }
}
