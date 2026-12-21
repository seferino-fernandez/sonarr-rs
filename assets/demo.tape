# Demo GIF for the README.
#
# Regenerate with `vhs assets/demo.tape` from the repository root, against a
# throwaway Sonarr with a /tv root folder and a few series already added, and
# with SONARR_BASE_URL and SONARR_API_KEY exported in the calling shell. The
# tape adds The Bear, so run it against a library that does not have it yet.

Output assets/demo.gif

Require sonarr
Require jq

Set Shell "bash"
Set FontSize 16
Set Width 1280
Set Height 560
Set Padding 24
Set TypingSpeed 40ms
Set Theme "Catppuccin Mocha"

Hide
Type "export PS1='$ ' && clear"
Enter
Show

Type "sonarr status"
Sleep 500ms
Enter
Sleep 3s

Type "clear && sonarr series lookup 'the bear' | head -9"
Sleep 500ms
Enter
Sleep 4s

Type "clear && sonarr series add tvdbid:403294 --quality-profile-id 4 --root-folder /tv --monitored"
Sleep 500ms
Enter
Sleep 4s

Type "clear && sonarr series list"
Sleep 500ms
Enter
Sleep 4s

Type `sonarr -o json series list | jq -r '.[] | [.year, .title] | @tsv'`
Sleep 500ms
Enter
Sleep 5s
