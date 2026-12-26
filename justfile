# skali: every task goes through a recipe. `just --list` shows them.

import 'skali.just'

# list the recipes
[default]
list:
    @{{ just_executable() }} --justfile "{{ justfile() }}" --list

# compare a repo's GitHub settings with .github/settings.json, and set them with --apply (the maintainer, with an admin login)
[positional-arguments]
github-settings *args:
    @"{{ justfile_directory() }}/scripts/github-settings.sh" "$@"
