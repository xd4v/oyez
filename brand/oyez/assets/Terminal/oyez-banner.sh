#!/bin/sh
# OYEZ. terminal banner: the top of 'oyez --help', from the text masters beside this script.
# They are the box as oyez draws it (crates/core/src/banner.rs, from Logos' outlines), in
# quadrants for a cell twice as tall as wide; oyez itself draws it for the cell it is printed in.
# Bone in true colour, otherwise your terminal's own text colour.
here=$(dirname "$0")
cols=$(tput cols 2>/dev/null || echo 80)
if [ "$COLORTERM" = truecolor ] || [ "$COLORTERM" = 24bit ]; then on='\033[38;2;236;232;223m'; else on=''; fi
off='\033[0m'; bold='\033[1m'; rev='\033[7m'
if [ "$TERM" = dumb ]; then printf 'OYEZ. 1.0.0\n'; exit 0; fi
if [ "$cols" -ge 80 ]; then
  while IFS= read -r row; do printf "$on%s$off\n" "$row"; done < "$here/banner-80.txt"
  printf "${bold}%-75s%s${off}\n" "NEVER LEAVE AN AGENT WAITING." "1.0.0"
elif [ "$cols" -ge 40 ]; then
  while IFS= read -r row; do printf "$on%s$off\n" "$row"; done < "$here/banner-40.txt"
  printf "${bold}NEVER LEAVE AN AGENT WAITING.${off}\n"
else
  printf "${rev}${bold} OYEZ. ${off} 1.0.0\n"
fi
printf "Your agents work. You decide.\n\n"
