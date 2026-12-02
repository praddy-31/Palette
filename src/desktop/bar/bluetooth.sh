#!/bin/bash
# Palette bar: connected Bluetooth devices and their batteries, from Apple's own commands.
# bash bluetooth.sh draw   sets the item (SketchyBar runs it): the device lowest on battery, hidden
#     when none is connected. LOOK level|ring|shape, PERCENT 1|0 (ring and shape), ICON_KEY and
#     TEXT_KEY (the bar's colour names), LP and RP (the space at the item's two sides), CW (a
#     character of the number, in tenths of a point), ICON_W, FACE, SIZE and RING_SIZE (the font),
#     PIC (the ring's diameter and the shape's height, in points). The pictures (ring, shape, and
#     the level look's line, drawn as the item's background) come from rings.js, kept in
#     ~/Library/Caches/palette/bluetooth (the newest 100). POPUP=1: also fills the list's ROWS row slots (bluetooth.row.N, sliders in the
#     item's popup); with more devices the last counts them. When the mouse leaves, the list closes.
# bash bluetooth.sh read   prints one line per device, tab separated:
#     name  type  percent  charging
# type: headset|speaker|keyboard|mouse|trackpad|other; percent: 0-100 or empty; charging: 1 or 0.
# Lowest first, then no battery, then by name. A field can be empty, so split on each tab
# (bash's `IFS=<tab> read` merges two tabs into one).
# Batteries come from `pmset -g accps`; types and what's connected from `system_profiler` through
# jq. Without jq, or when either command fails, it prints what the other one knows. A device with
# neither a type nor a battery (a phone) is left out. Names are only ever data: control
# characters are removed and they are cut to 40 characters.
export PATH="$PATH:/usr/sbin:/opt/homebrew/bin"
export LC_ALL=en_US.UTF-8   # names are cut by characters, not bytes
MAX_NAME=40
SEP=$'\037'                 # between fields in here: no cleaned name has it, and `read` keeps empty ones
JQ=${PALETTE_JQ:-jq}

# One row per paired device: C(onnected) name type main left right case, or N(ot connected) name.
PROFILE_ROWS='
def clean: gsub("\\p{Cc}"; "");
def level: . // "" | tostring | rtrimstr("%");
.SPBluetoothDataType[]?
| (.device_connected[]? | to_entries[]
    | ["C", (.key | clean), (.value.device_minorType // "" | tostring | clean),
       (.value | .device_batteryLevelMain, .device_batteryLevelLeft,
                 .device_batteryLevelRight, .device_batteryLevelCase | level)]),
  (.device_not_connected[]? | to_entries[] | ["N", (.key | clean)])
| join("\u001f")'

# Joins the two lists into: sort key, name, type, percent, charging.
MERGE='
function number(v) { return (v ~ /^[0-9]+$/ && v + 0 <= 100) ? v + 0 : "" }
function lower_of(a, b) { return a == "" || (b != "" && b < a) ? b : a }
function type_of(t) {
  t = tolower(t)
  if (t == "") return ""
  if (t ~ /head|ear|hands-?free/) return "headset"
  if (t ~ /speaker/) return "speaker"
  if (t ~ /keyboard/) return "keyboard"
  if (t ~ /mouse/) return "mouse"
  if (t ~ /trackpad/) return "trackpad"
  return "other"
}
function row(name, type, pct, charging) {
  print (pct == "" ? 101 : pct), name, (type == "" ? "other" : type), pct, charging + 0
}
BEGIN { FS = OFS = "\037" }
side == "profile" && $1 == "C" {
  n++; name[n] = $2; type[n] = type_of($3); main[n] = number($4)
  left[n] = number($5); right[n] = number($6); box[n] = number($7); connected[$2] = 1
}
side == "profile" && $1 == "N" { idle[$2] = 1 }
# " -Name (id=12)<tab>70%; discharging present: true". The name may hold anything, so the
# last "(id=...)" ends it.
side == "accps" && /^ -/ {
  rest = substr($0, 3); s = rest; at = 0; done = 0
  while (match(s, /\(id=-?[0-9]+\)/)) {
    at = done + RSTART; len = RLENGTH; done += RSTART + RLENGTH - 1; s = substr(s, RSTART + RLENGTH)
  }
  if (!at) next
  who = substr(rest, 1, at - 1); sub(/ $/, "", who)
  gsub(/[\001-\037\177]|\302[\200-\237]/, "", who)
  tail = substr(rest, at + len)
  if (who ~ /^InternalBattery-[0-9]+$/ || tail ~ /present: false/) next
  if (!match(tail, /^[ \t]*[0-9]+%;/)) next
  pct = substr(tail, 1, RLENGTH); gsub(/[^0-9]/, "", pct)
  if (number(pct) == "") next
  m++; acc[m] = who; level[m] = number(pct)
  charge[m] = substr(tail, RLENGTH + 1) ~ /^ *(charging|finishing charge)/
}
END {
  # "Buds Left", "Buds Right", "Buds Case" are parts of "Buds" when macOS knows "Buds", or when
  # two such parts are there; a device that is itself called "... Left" is left alone.
  for (k = 1; k <= m; k++) {
    if ((acc[k] in connected) || (acc[k] in idle)) continue
    if (!match(tolower(acc[k]), / (- )?\(?(left|right|case)\)?$/)) continue
    base[k] = substr(acc[k], 1, RSTART - 1)
    kind[k] = substr(tolower(acc[k]), RSTART); gsub(/[^a-z]/, "", kind[k])
    if (!seen[base[k], kind[k]]++) parts[base[k]]++
  }
  for (k = 1; k <= m; k++)
    if ((k in base) && ((base[k] in connected) || (base[k] in idle) || parts[base[k]] > 1)) acc[k] = base[k]
    else kind[k] = ""

  for (i = 1; i <= n; i++) {
    who = name[i]; pct = lower_of(left[i], right[i]); charging = 0
    if (pct != "") {
      # Earbuds: take every line of this name. One at the case level is the case.
      skipped = 0
      for (k = 1; k <= m; k++) if (acc[k] == who) {
        used[k] = 1
        if (kind[k] == "case") continue
        if (kind[k] == "" && !skipped && level[k] == box[i] && box[i] != left[i] && box[i] != right[i]) { skipped = 1; continue }
        if (charge[k]) charging = 1
      }
    } else {
      for (k = 1; k <= m; k++) if (acc[k] == who && kind[k] != "") {
        used[k] = 1
        if (kind[k] != "case") { pct = lower_of(pct, level[k]); if (charge[k]) charging = 1 }
      }
      for (k = 1; k <= m && pct == ""; k++) if (acc[k] == who && !used[k]) {
        used[k] = 1; pct = level[k]; charging = charge[k]
      }
      if (pct == "") pct = main[i]
    }
    if (pct != "" || type[i] != "") row(who, type[i], pct, charging)
  }

  # What system_profiler does not know at all (or it failed). One it lists as connected has had
  # its line above; one it lists only as not connected is gone.
  for (k = 1; k <= m; k++) {
    who = acc[k]
    if (used[k] || (who in connected) || (who in idle)) continue
    if (kind[k] == "") row(who, "", level[k], charge[k])
    else if (kind[k] != "case") {
      if (!(who in bud)) order[++b] = who
      bud[who] = lower_of(bud[who], level[k]); if (charge[k]) budcharge[who] = 1
    }
  }
  for (i = 1; i <= b; i++) row(order[i], "", bud[order[i]], budcharge[order[i]])
}'

read_devices() {
  local accps profile rows="" key name type pct charging
  accps=$(pmset -g accps 2>/dev/null) || accps=""
  if command -v "$JQ" >/dev/null 2>&1 && profile=$(system_profiler SPBluetoothDataType -json 2>/dev/null); then
    rows=$(printf '%s' "$profile" | "$JQ" -r "$PROFILE_ROWS" 2>/dev/null) || rows=""
  fi
  LC_ALL=C awk "$MERGE" side=profile <(printf '%s\n' "$rows") side=accps <(printf '%s\n' "$accps") |
    LC_ALL=C sort -t "$SEP" -k1,1n -k2,2f -k2 |
    while IFS=$SEP read -r key name type pct charging; do
      [ -n "$name" ] || name="Unnamed device"
      printf '%s\t%s\t%s\t%s\n' "${name:0:$MAX_NAME}" "$type" "$pct" "$charging"
    done
}

TAB=$'\t'
CACHE="$HOME/Library/Caches/palette/bluetooth"
KEEP=100                     # pictures kept; one is about 2 KB, a theme needs up to 21 a shape
ROWS=8                       # as render.rs adds them (BLUETOOTH_ROWS)
ROW_NAME=20                  # characters of a name in the list
BOLT=$(printf '\xef\x83\xa7')

glyph() {
  case "$1" in
  headset) printf '\xf3\xb0\x8b\x8b' ;;
  speaker) printf '\xf3\xb0\x93\x83' ;;
  keyboard) printf '\xf3\xb0\x8c\x8c' ;;
  mouse) printf '\xf3\xb0\x8d\xbd' ;;
  trackpad) printf '\xf3\xb0\x9f\xb8' ;;
  *) printf '\xf3\xb0\x82\xaf' ;;
  esac
}

# Red below 20 %, yellow below 60 %, green from there.
band() {
  if [ "$1" -lt 20 ]; then printf '%s' "$RED"
  elif [ "$1" -lt 60 ]; then printf '%s' "$YELLOW"
  else printf '%s' "$GREEN"; fi
}

# The text colour at an alpha (two hex digits): 0xffRRGGBB -> 0x38RRGGBB.
faded() { printf '0x%s%s' "$1" "${TEXT#0x??}"; }

# picture <look> <type> <percent> <fill> <track> <points>: the file's path, drawn only when it
# isn't there. The line is the same for every type.
picture() {
  local pct=$(( $3 / 5 * 5 )) kind="-$2" file new old
  [ "$1" = line ] && kind=""
  file="$CACHE/$1$kind-$pct-$4-$5-$6.png"
  if [ ! -s "$file" ]; then
    mkdir -p "$CACHE" || return 1
    new="$CACHE/new.$$.png"
    osascript -l JavaScript "${0%/*}/rings.js" "$1" "$2" "$pct" "$4" "$5" "$new" "$6" >/dev/null 2>&1
    if [ ! -s "$new" ]; then rm -f "$new"; return 1; fi
    mv -f "$new" "$file" || return 1
    ls -t "$CACHE"/*.png | tail -n +$(( KEEP + 1 )) | while IFS= read -r old; do rm -f "$old"; done
  fi
  printf '%s' "$file"
}

# Adds the list's rows to `args`, from draw's names, types, pcts and charges.
rows() {
  local slot i name pct fill track label colour
  for (( slot = 1; slot <= ROWS; slot++ )); do
    i=$(( slot - 1 ))
    args+=(--set "$item.row.$slot")
    if [ "$i" -ge "$n" ]; then args+=(drawing=off); continue; fi
    pct=${pcts[i]}; fill=0x00000000; track=0x00000000
    if [ "$slot" -eq "$ROWS" ] && [ "$n" -gt "$ROWS" ]; then
      args+=(drawing=on icon="+$(( n - ROWS + 1 )) more" icon.color="$GREY" label=""
        slider.percentage=0 slider.highlight_color=$fill slider.background.color=$track)
      continue
    fi
    name=${names[i]}
    [ "${#name}" -gt "$ROW_NAME" ] && name="${name:0:ROW_NAME-1}…"
    if [ -z "$pct" ]; then
      label="—"; colour=$GREY
    else
      fill=$(band "$pct"); track=$(faded 2e); label="$pct%"; colour=$fill
      [ "${charges[i]}" = 1 ] && label="$BOLT $label" && colour=$GREEN
    fi
    args+=(drawing=on icon="$(glyph "${types[i]}")  $name" icon.color="$TEXT"
      slider.percentage="${pct:-0}" slider.highlight_color="$fill" slider.background.color="$track"
      label="$label" label.color="$colour")
  done
}

draw() {
  local item=${NAME:-bluetooth} line rest
  if [ "$SENDER" = mouse.exited.global ]; then
    sketchybar --set "$item" popup.drawing=off
    return
  fi
  [ -f "$HOME/.config/palette/current/sketchybar.sh" ] && source "$HOME/.config/palette/current/sketchybar.sh"
  local var="C_${ICON_KEY:-blue}"; local accent=${!var:-$BLUE}
  var="C_${TEXT_KEY:-bright_foreground}"; TEXT=${!var:-0xffffffff}

  local names=() types=() pcts=() charges=() n=0
  while IFS= read -r line; do
    names[n]=${line%%"$TAB"*}; rest=${line#*"$TAB"}
    types[n]=${rest%%"$TAB"*}; rest=${rest#*"$TAB"}
    pcts[n]=${rest%%"$TAB"*}; charges[n]=${rest#*"$TAB"}
    n=$(( n + 1 ))
  done < <(read_devices)

  # The first line is the lowest on battery.
  local type=${types[0]} pct=${pcts[0]} charging=${charges[0]}
  local args=(--set "$item") label="" colour=$TEXT
  if [ "$n" -eq 0 ]; then
    args+=(drawing=off)
    [ "$POPUP" = 1 ] && args+=(popup.drawing=off)
    sketchybar "${args[@]}"
    return
  fi
  [ "$charging" = 1 ] && colour=$GREEN
  args+=(drawing=on)

  if [ "$LOOK" = level ]; then
    if [ -z "$pct" ]; then
      args+=(icon="$(glyph "$type")" icon.color="$accent" icon.padding_right=0 label.drawing=off
        background.drawing=off)
    else
      label=$pct
      local chars=${#pct}
      [ "$charging" = 1 ] && label="$BOLT $pct" && chars=$(( chars + 2 ))
      # The line under the icon and number is the item's background: a picture of the track and
      # its fill, as wide as the two (the icon, 3 points, the number).
      local width=$(( ICON_W + 3 + (chars * CW + 9) / 10 )) file icon_colour=$accent
      local track; track=$(faded 38)
      args+=(background.drawing=on)
      if file=$(picture line "$type" "$pct" "$(band "$pct")" "$track" "$width"); then
        args+=(background.color=0x00000000 background.image="$file" background.image.scale=0.5
          background.image.drawing=on)
      else
        # The bare track, and the level said by the icon's colour.
        icon_colour=$(band "$pct")
        args+=(background.color="$track" background.image.drawing=off)
      fi
      args+=(icon="$(glyph "$type")" icon.color="$icon_colour" icon.padding_right=3
        label="$label" label.color="$colour" label.drawing=on)
    fi
  else
    local file="" icon_colour=$accent size=$SIZE track=38
    [ "$LOOK" = shape ] && track=59
    if [ -n "$pct" ]; then
      icon_colour=$TEXT
      file=$(picture "$LOOK" "$type" "$pct" "$(band "$pct")" "$(faded $track)" "$PIC") ||
        icon_colour=$(band "$pct")
    fi
    if [ -n "$file" ]; then
      local icon=" "
      [ "$LOOK" = ring ] && icon=$(glyph "$type") && size=$RING_SIZE
      args+=(icon="$icon" icon.background.drawing=on icon.background.image="$file"
        icon.background.image.scale=0.5 icon.background.image.drawing=on)
    else
      args+=(icon="$(glyph "$type")" icon.background.drawing=off)
    fi
    args+=(icon.font="$FACE:$size" icon.color="$icon_colour")
    [ "$PERCENT" = 1 ] && label=$pct
    [ "$charging" = 1 ] && label="$BOLT${label:+ $label}"
    if [ -n "$label" ]; then args+=(label="$label" label.color="$colour" label.drawing=on)
    else args+=(label="" label.drawing=off); fi
  fi
  [ "$POPUP" = 1 ] && rows
  sketchybar "${args[@]}"
}

case "$1" in
read) read_devices ;;
draw) draw ;;
esac
