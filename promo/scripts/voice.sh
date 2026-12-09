#!/bin/zsh
# Records every line said in the promo with a Mac voice into public/voice,
# trimmed of silence, then writes src/voice.json (lengths and loudness per frame).
# Run from promo/: ./scripts/voice.sh [voice]
set -e
VOICE=${1:-Samantha}
TMP=$(mktemp -d)
mkdir -p public/voice
line() {
  say -v "$VOICE" -r "$3" -o "$TMP/$1.aiff" "$2"
  ffmpeg -loglevel error -y -i "$TMP/$1.aiff" \
    -af "silenceremove=start_periods=1:start_threshold=-50dB,areverse,silenceremove=start_periods=1:start_threshold=-50dB,areverse" \
    -ar 48000 -ac 1 "public/voice/$1.wav"
}
line main "Ship the new onboarding Thursday and loop in Priya on the copy." 225
line mail "Can you send the copy by Wednesday?" 225
line chat "Demo's ready, pushing it now." 225
line handsfree "Okay, notes for the retro. A few things went really well this sprint." 215
line messy "Meet at five, no, six, and uh, bring the, the deck." 225
line list "First the deck, second the demo, third the launch post." 225
line card "Pick up milk and eggs on the way home." 225
rm -rf "$TMP"
node scripts/voice-data.mjs
