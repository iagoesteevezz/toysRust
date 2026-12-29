#!/usr/bin/env bash
# Waits for the VirusTotal analyses in $ANALYSIS (`file=url,file=url`) and fails if an engine flags a file.
# Copies to clean/ the files of dist/ that none flags.
set -euo pipefail
IFS=',' read -ra pairs <<< "$ANALYSIS"
[ "${#pairs[@]}" -gt 0 ]
flagged=0
mkdir -p clean
for pair in "${pairs[@]}"; do
  id=$(sed -E 's#.*/file-analysis/([^/]+).*#\1#' <<< "${pair#*=}")
  for _ in $(seq 30); do
    # The free key allows four requests a minute.
    sleep 30
    report=$(curl -sSf --retry 5 --retry-delay 20 --retry-all-errors -H "x-apikey: $VT_API_KEY" "https://www.virustotal.com/api/v3/analyses/$id")
    status=$(jq -r .data.attributes.status <<< "$report")
    [ "$status" = completed ] && break
  done
  [ "$status" = completed ] || { echo "::error::VirusTotal did not finish"; exit 1; }
  echo "$(basename "${pair%%=*}"): $(jq -c .data.attributes.stats <<< "$report")"
  # An engine that did not answer has not said that the file is clean; of Microsoft's, the one on every Windows, we want to know.
  jq -r '.data.attributes.results[] | select(.category == "timeout" or .category == "failure") | "  \(.engine_name): no answer"' <<< "$report"
  bad=$(jq -r '.data.attributes.results[] | select(.category == "malicious" or .category == "suspicious" or (.engine_name == "Microsoft" and .category != "undetected" and .category != "harmless")) | "  \(.engine_name): \(.result)"' <<< "$report")
  if [ -n "$bad" ]; then echo "$bad"; flagged=1; else cp "dist/$(basename "${pair%%=*}")" clean/; fi
done
exit $flagged
