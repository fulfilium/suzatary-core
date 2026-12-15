#!/usr/bin/env bash
# Sign an unsigned Suzatary APK with a keystore a CI job holds as two Actions secrets. The
# keystore is written to a private file for the one signing call and removed after it, whether
# or not signing succeeded. A user repository's workflow runs this as `apk-sign-secrets`.
#
# Usage:  sign-apk-secrets.sh <unsigned.apk> <signed.apk>
# Needs:  suzatary-sign-apk on PATH (the flake's wrapper supplies it), and ANDROID_KEYSTORE_B64
#         and ANDROID_KEYSTORE_PASSWORD in the environment. How to mint them: scripts/sign-apk.sh.
set -euo pipefail

IN="${1:?usage: sign-apk-secrets.sh <unsigned.apk> <signed.apk>}"
OUT="${2:?usage: sign-apk-secrets.sh <unsigned.apk> <signed.apk>}"

# An unsigned APK cannot be installed, so a missing key fails the job and nothing is published.
if [ -z "${ANDROID_KEYSTORE_B64:-}" ] || [ -z "${ANDROID_KEYSTORE_PASSWORD:-}" ]; then
  echo "sign-apk-secrets: ANDROID_KEYSTORE_B64 and ANDROID_KEYSTORE_PASSWORD are not set. Add both as Actions secrets of this repository; scripts/sign-apk.sh in the app shows how to mint the keystore." >&2
  exit 1
fi

umask 077
keystore="$(mktemp)"
trap 'rm -f "$keystore"' EXIT
printf '%s' "$ANDROID_KEYSTORE_B64" | base64 -d > "$keystore"
SUZATARY_KEYSTORE="$keystore" \
SUZATARY_KEYSTORE_PASSWORD="$ANDROID_KEYSTORE_PASSWORD" \
  suzatary-sign-apk "$IN" "$OUT"
