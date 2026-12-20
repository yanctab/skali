# skali: every task goes through a recipe. `just --list` shows them.

import 'skali.just'

# list the recipes
[default]
list:
    @{{ just_executable() }} --justfile "{{ justfile() }}" --list
