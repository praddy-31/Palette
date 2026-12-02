#!/bin/bash
# Palette bar: volume, battery, battery time, brightness, weather.
# SketchyBar calls: bash widgets.sh <volume|battery|battery_time|weather|brightness>
# Weather settings arrive as LOCATION and UNITS (C or F). Weather asks
# Open-Meteo, the only pill that uses the network, and only if you add it.
export PATH="$PATH:/opt/homebrew/bin:/usr/sbin"
export LC_NUMERIC=C
[ -f "$HOME/.config/palette/current/sketchybar.sh" ] && source "$HOME/.config/palette/current/sketchybar.sh"
IC_VAR="C_${ICON_KEY:-blue}"; IC=${!IC_VAR:-$BLUE}     # the bar's icon colour (ICON_KEY)

VOL_UP=$(printf '\xef\x80\xa8');       VOL_DOWN=$(printf '\xef\x80\xa7');   VOL_OFF=$(printf '\xef\x80\xa6')
BAT_FULL=$(printf '\xef\x89\x80');     BAT_3Q=$(printf '\xef\x89\x81');     BAT_HALF=$(printf '\xef\x89\x82')
BAT_1Q=$(printf '\xef\x89\x83');       BAT_EMPTY=$(printf '\xef\x89\x84');  BOLT=$(printf '\xef\x83\xa7')
HOURGLASS=$(printf '\xef\x89\x92');    STOPWATCH=$(printf '\xef\x8b\xb2')
HEADPHONES=$(printf '\xef\x80\xa5'); SPEAKER=$(printf '\xf3\xb0\x93\x83'); SCREEN=$(printf '\xef\x89\xac')
BRIGHT=$(printf '\xef\x81\x82')
SUN=$(printf '\xef\x86\x85');          MOON=$(printf '\xef\x86\x86')
PARTLY_DAY=$(printf '\xee\xbb\xb0');   PARTLY_NIGHT=$(printf '\xee\xbb\xaf')
CLOUD=$(printf '\xef\x83\x82');        FOG=$(printf '\xee\xbc\xa9')
RAIN=$(printf '\xee\xbc\x9c');         HEAVY_RAIN=$(printf '\xee\xbc\x9d')
SHOWER_DAY=$(printf '\xee\xbc\x9e');   SHOWER_NIGHT=$(printf '\xee\xbc\x9b')
STORM=$(printf '\xee\xbc\xac');        SNOW=$(printf '\xef\x8b\x9c')

ITEM=${NAME:-$1}

# Where sound goes: builtin, headphones, speaker, screen or other (nothing when it can't be read).
# A Bluetooth output is a speaker only if every entry of its name says so.
read_output() {
  system_profiler SPAudioDataType SPBluetoothDataType -json 2>/dev/null | jq -r '
    ((.SPAudioDataType[0]._items // [])
      | map(select(.coreaudio_default_audio_output_device == "spaudio_yes")) | .[0]) as $o
    | if $o == null then "other" else
        ($o.coreaudio_device_transport // "" | ltrimstr("coreaudio_device_type_")) as $t
      | ($o.coreaudio_output_source // "spaudio_default"
          | if . == "spaudio_default" then $o._name else . end | ascii_downcase) as $source
      | if $t == "bluetooth" then
          [.SPBluetoothDataType[0].device_connected[]? | to_entries[]
            | select(.key == $o._name) | .value.device_minorType // ""]
          | if length > 0 and all(.[]; . == "Speaker") then "speaker" else "headphones" end
        elif $t == "hdmi" or $t == "displayport" or $t == "airplay" then "screen"
        elif $t == "virtual" then "other"
        elif ($source | test("headphone|headset")) then "headphones"
        elif $t == "builtin" then "builtin"
        elif ($source | test("speaker")) then "speaker"
        else "other" end
      end' 2>/dev/null
}

# read_output takes 80 to 150 ms, so a volume step never waits for it: the pill draws the output
# last read, and one reader (a second later, however many steps came) redraws it if that changed.
OUTPUT="$HOME/Library/Caches/palette/output"
look_at_output() {
  local lock="$OUTPUT.lock" new
  [ -d "${OUTPUT%/*}" ] || mkdir -p "${OUTPUT%/*}"
  # A reader that died left its lock.
  [ -d "$lock" ] && [ -n "$(find "$lock" -prune -mmin +1)" ] && rmdir "$lock"
  mkdir "$lock" 2>/dev/null || return 0
  (
    sleep "${OUTPUT_WAIT:-1}"
    rmdir "$lock" # a step from here on gets a reader of its own
    new=$(read_output); new=${new:-other}
    [ "$new" = "$(cat "$OUTPUT" 2>/dev/null)" ] && exit
    echo "$new" > "$OUTPUT.new" && mv "$OUTPUT.new" "$OUTPUT"
    SENDER=output_read bash "$0" volume
  ) >/dev/null 2>&1 &
}

case "$1" in
volume)
  read -r VOL IS_MUTED < <(osascript -e 'set v to get volume settings' \
    -e '((output volume of v) as text) & " " & ((output muted of v) as text)')
  case "$VOL" in ''|*[!0-9]*) VOL=0 ;; esac
  COLOR=$IC
  OUT=; read -r OUT 2>/dev/null < "$OUTPUT"
  if [ "$IS_MUTED" = "true" ] || [ "$VOL" -eq 0 ]; then ICON=$VOL_OFF; COLOR=$GREY
  elif [ "$OUT" = headphones ]; then ICON=$HEADPHONES
  elif [ "$OUT" = speaker ]; then ICON=$SPEAKER
  elif [ "$OUT" = screen ]; then ICON=$SCREEN
  elif [ "$VOL" -lt 34 ]; then ICON=$VOL_DOWN
  else ICON=$VOL_UP; fi
  sketchybar --set "$ITEM" icon="$ICON" icon.color=$COLOR label="${VOL}"
  # An output switch sends volume_change too. After drawing, so a step shows no later.
  [ "$SENDER" = output_read ] || look_at_output
  ;;
battery)
  BATT=$(pmset -g batt)
  PCT=$(echo "$BATT" | grep -Eo '[0-9]+%' | head -1 | tr -d '%')
  case "$PCT" in ''|*[!0-9]*) exit 0 ;; esac
  if echo "$BATT" | grep -q 'AC Power'; then ICON=$BOLT; COLOR=$GREEN
  elif [ "$PCT" -ge 88 ]; then ICON=$BAT_FULL; COLOR=$IC
  elif [ "$PCT" -ge 63 ]; then ICON=$BAT_3Q; COLOR=$IC
  elif [ "$PCT" -ge 38 ]; then ICON=$BAT_HALF; COLOR=$IC
  elif [ "$PCT" -ge 13 ]; then ICON=$BAT_1Q; COLOR=$IC
  else ICON=$BAT_EMPTY; COLOR=$RED; fi
  # Low Power Mode: yellow, as macOS's own battery; red below 13 % still wins.
  if [ "$ICON" != "$BAT_EMPTY" ] && [[ "$(pmset -g 2>/dev/null)" =~ lowpowermode[[:space:]]+1 ]]; then
    COLOR=$YELLOW
  fi
  sketchybar --set "$ITEM" icon="$ICON" icon.color=$COLOR label="${PCT}"
  # Low Power Mode has no SketchyBar event, but powerd posts a notify key on every change: one
  # `notifyutil -w` per bar turns each post into the palette_power event. Started on a run from
  # SketchyBar (it sets SENDER), never from one the listener caused; it ends with the bar (the
  # trigger fails), and the next run starts a new one.
  if [ -n "$SENDER" ] && [ "$SENDER" != palette_power ] && command -v notifyutil >/dev/null 2>&1; then
    PIDF="${TMPDIR:-/tmp}/palette_power_feed"
    PID=""; read -r PID 2>/dev/null < "$PIDF"
    if [ -z "$PID" ] || ! kill -0 "$PID" 2>/dev/null; then
      set -m   # its own process group, so notifyutil goes with it
      nohup bash -c 'notifyutil -w com.apple.system.lowpowermode | while read -r _; do
        sketchybar --trigger palette_power || exit 0; done' >/dev/null 2>&1 &
      echo "$!" > "$PIDF"
      set +m
    fi
  fi
  ;;
battery_time)
  # macOS's own estimate, in tenths of an hour. It has none for a while after a plug change, and
  # says "not charging" until its next look (about a minute): so after a change, look again for a
  # few minutes (LOOK_AGAIN: after how many seconds each); until the last look the item stays.
  MARK="$HOME/Library/Caches/palette/plugged"
  if [ "$SENDER" = power_source_change ]; then
    mkdir -p "${MARK%/*}" && : > "$MARK"
    (
      for S in ${LOOK_AGAIN:-20 30 30 40 80}; do sleep "$S"; SENDER=again bash "$0" battery_time; done
      rm -f "$MARK"
      SENDER=again bash "$0" battery_time
    ) >/dev/null 2>&1 &
  fi
  [ -n "$(find "$MARK" -mmin -5 2>/dev/null)" ] && WAIT=1
  BATT=$(pmset -g batt)
  MIN=""
  [[ "$BATT" =~ ([0-9]+):([0-9][0-9])\ remaining ]] && MIN=$(( 10#${BASH_REMATCH[1]} * 60 + 10#${BASH_REMATCH[2]} ))
  case "$BATT" in
    *'; discharging;'*)
      ICON=$HOURGLASS
      if [ -z "$MIN" ]; then COLOR=$GREY
      elif [ "$MIN" -lt 20 ]; then COLOR=$RED
      elif [ "$MIN" -lt 60 ]; then COLOR=$YELLOW
      else COLOR=$IC; fi ;;
    *'; charging;'*|*'; finishing charge;'*)
      ICON=$STOPWATCH; COLOR=$GREEN
      [ "$MIN" = 0 ] && MIN="" ;;
    *'; not charging'*)
      if [ -z "$WAIT" ]; then sketchybar --set "$ITEM" drawing=off; exit 0; fi
      ICON=$STOPWATCH; COLOR=$GREEN; MIN="" ;;
    *) sketchybar --set "$ITEM" drawing=off; exit 0 ;;
  esac
  LABEL="--"
  if [ -n "$MIN" ]; then T=$(( (MIN + 3) / 6 )); LABEL="$(( T / 10 )).$(( T % 10 ))h"; fi
  sketchybar --set "$ITEM" drawing=on icon="$ICON" icon.color=$COLOR label="$LABEL"
  ;;
brightness)
  [ -z "$INFO" ] && exit 0
  sketchybar --set "$ITEM" icon="$BRIGHT" icon.color=$YELLOW label="$(printf '%.0f' "$INFO")"
  ;;
weather)
  # Open-Meteo (free, no key; wttr.in stopped answering on 2026-11-03). LOCATION is a place
  # name, looked up once with Open-Meteo's geocoding and kept in ~/.config/palette/cache,
  # or "lat,lon" as it is.
  CACHE="$HOME/.config/palette/cache/weather-place"
  PLACE=${LOCATION%%,*}
  if [[ "$LOCATION" =~ ^-?[0-9.]+,\ ?-?[0-9.]+$ ]]; then
    LAT=${LOCATION%%,*}; LON=${LOCATION##*,}; LON=${LON# }
  elif [ -f "$CACHE" ] && [ "$(head -1 "$CACHE")" = "$LOCATION" ]; then
    LAT=$(sed -n 2p "$CACHE"); LON=$(sed -n 3p "$CACHE")
  else
    GEO=$(curl -fsS -m 8 -G "https://geocoding-api.open-meteo.com/v1/search" \
      --data-urlencode "name=$PLACE" -d count=1 2>/dev/null \
      | jq -r '.results[0] | "\(.latitude) \(.longitude)"' 2>/dev/null)
    LAT=${GEO%% *}; LON=${GEO##* }
    case "$LAT" in ''|null) exit 0 ;; esac
    mkdir -p "${CACHE%/*}" && printf '%s\n%s\n%s\n' "$LOCATION" "$LAT" "$LON" > "$CACHE"
  fi
  if [ "$UNITS" = "F" ]; then T_UNIT=fahrenheit; else T_UNIT=celsius; fi
  DATA=$(curl -fsS -m 8 "https://api.open-meteo.com/v1/forecast?latitude=$LAT&longitude=$LON&current=temperature_2m,weather_code,is_day&temperature_unit=$T_UNIT" 2>/dev/null \
    | jq -r '.current | "\(.temperature_2m | round)|\(.weather_code)|\(.is_day)"' 2>/dev/null)
  [ -z "$DATA" ] && exit 0
  TEMP="${DATA%%|*}°"; REST=${DATA#*|}; CODE=${REST%%|*}; DAY=${REST##*|}
  case "$TEMP" in null*) exit 0 ;; esac
  NIGHT=0; [ "$DAY" = "0" ] && NIGHT=1
  # WMO weather codes (Open-Meteo's docs list them).
  case "$CODE" in
    0) if [ $NIGHT = 1 ]; then ICON=$MOON; COLOR=$PURPLE; else ICON=$SUN; COLOR=$YELLOW; fi ;;
    1|2) if [ $NIGHT = 1 ]; then ICON=$PARTLY_NIGHT; COLOR=$PURPLE; else ICON=$PARTLY_DAY; COLOR=$YELLOW; fi ;;
    3) ICON=$CLOUD; COLOR=$GREY ;;
    45|48) ICON=$FOG; COLOR=$GREY ;;
    95|96|99) ICON=$STORM; COLOR=$PURPLE ;;
    51|53|55|56|57|80) if [ $NIGHT = 1 ]; then ICON=$SHOWER_NIGHT; else ICON=$SHOWER_DAY; fi; COLOR=$CYAN ;;
    65|67|81|82) ICON=$HEAVY_RAIN; COLOR=$IC ;;
    71|73|75|77|85|86) ICON=$SNOW; COLOR=$CYAN ;;
    *) ICON=$RAIN; COLOR=$CYAN ;;
  esac
  sketchybar --set "$ITEM" icon="$ICON" icon.color=$COLOR label="$TEMP"
  ;;
esac
