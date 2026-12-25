#!/usr/bin/env bash
# Sign an unsigned Suzatary APK with a keystore a CI job holds as two secrets. The
# keystore is written to a private file for the one signing call and removed after it, whether
# or not signing succeeded. The workflow of a
# user repository and the public app's (.github/workflows/android.yml) run this as `apk-sign-secrets`.
#
# Usage:  sign-apk-secrets.sh <unsigned.apk> <signed.apk>
# Needs:  suzatary-sign-apk on PATH (the flake's wrapper supplies it), and ANDROID_KEYSTORE_B64
#         and ANDROID_KEYSTORE_PASSWORD in the environment. How to mint them: scripts/sign-apk.sh.
set -euo pipefail

IN="${1:?usage: sign-apk-secrets.sh <unsigned.apk> <signed.apk>}"
OUT="${2:?usage: sign-apk-secrets.sh <unsigned.apk> <signed.apk>}"

# An unsigned APK cannot be installed, so a missing key fails the job and nothing is published.
for name in ANDROID_KEYSTORE_B64 ANDROID_KEYSTORE_PASSWORD; do
  if [ -z "${!name:-}" ]; then
    echo "sign-apk-secrets: the secret $name is not set. Your own app: add it as an Actions secret of your repository; scripts/sign-apk.sh in the app shows how to mint the keystore. The public app: scripts/train.sh core-settings sets it in the environment android." >&2
    exit 1
  fi
done

umask 077
keystore="$(mktemp)"
trap 'rm -f "$keystore"' EXIT
printf '%s' "$ANDROID_KEYSTORE_B64" | base64 -d > "$keystore"
SUZATARY_KEYSTORE="$keystore" \
SUZATARY_KEYSTORE_PASSWORD="$ANDROID_KEYSTORE_PASSWORD" \
  suzatary-sign-apk "$IN" "$OUT"
