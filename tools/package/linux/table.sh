# shellcheck shell=sh disable=SC2154 # `table`: named by the script sourcing this
# tools/package/packages read with awk, for the scripts that run where no
# Python is (check.sh and install.sh, in a distribution's root or a CI
# container holding what the packages installed): sourced, with `table`
# naming the table. tools/package/packages.py reads it alike.

# Whether $1 is a tier: skwir-minimal alone, or one the table names.
is_tier() {
    [ "$1" = skwir-minimal ] ||
        awk -v t="$1" '$1 == "tier" && $2 == t { found = 1 } END { exit !found }' "$table"
}

# The packages installing $1 installs, itself and skwir-minimal included,
# one a line (packages.py's `closure`).
tier_packages() {
    { echo skwir-minimal; _closure "$1"; } | sort -u
}

_closure() {
    echo "$1"
    # shellcheck disable=SC2013 # the words of a line, package names
    for package in $(awk -v p="$1" '($1 == "tier" || $1 == "needs") && $2 == p { $1 = ""; $2 = ""; print }' "$table"); do
        _closure "$package"
    done
}
