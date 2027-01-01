# Shared host validation for setup and deployment. Accept ASCII DNS labels
# (including punycode), not schemes, IP literals, wildcards, paths or ports.
valid_domain() {
  local LC_ALL=C host="$1" label
  local -a labels
  [[ ${#host} -le 253 && "$host" == *.* && "$host" != *. && "$host" != *..* ]] || return 1
  [[ "$host" =~ ^[A-Za-z0-9.-]+$ && "${host##*.}" =~ [A-Za-z] ]] || return 1
  IFS=. read -r -a labels <<< "$host"
  for label in "${labels[@]}"; do
    [[ "$label" =~ ^[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?$ ]] || return 1
  done
}

# Change the managed origin only. Preserve explicitly configured extra origins.
managed_origins() {
  local previous="$1" current="$2" list="$3" item result="$2"
  local -a entries
  IFS=, read -r -a entries <<< "$list"
  for item in "${entries[@]}"; do
    item="${item//[[:space:]]/}"
    case "$item" in
      ""|"*"|"https://"|"$previous"|"$current") continue ;;
    esac
    result="${result:+$result,}$item"
  done
  printf '%s' "$result"
}
