#!/bin/bash
# Render step: same /usr/bin/pdftoppm flags on preview page 1 and the edited
# clean oracle's selected page at 150 and 300 dpi. Exits recorded per command.
set -uo pipefail
EVID=/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012
ROOT="$EVID/primary"
RENDER="$EVID/render"
PREVIEW="$ROOT/preview/preview-a.pdf"
CLEAN="$ROOT/oracle1/main.pdf"
SELECTED=$(sed -n 's/^selected_index=//p' "$ROOT/edited-facts.txt")
cd "$RENDER"
{
  echo "renderer=$(/usr/bin/pdftoppm -v 2>&1 | head -1)"
  echo "selected_index=$SELECTED"
  echo "render_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} > COMMANDS.txt
for dpi in 150 300; do
  /usr/bin/pdftoppm -png -r "$dpi" -f 1 -l 1 -singlefile "$PREVIEW" "preview-$dpi" > "preview-$dpi.stdout" 2> "preview-$dpi.stderr"
  echo $? > "preview-$dpi.exit"
  /usr/bin/pdftoppm -png -r "$dpi" -f "$SELECTED" -l "$SELECTED" -singlefile "$CLEAN" "clean-p2-$dpi" > "clean-p2-$dpi.stdout" 2> "clean-p2-$dpi.stderr"
  echo $? > "clean-p2-$dpi.exit"
  echo "pdftoppm -png -r $dpi -f 1 -l 1 -singlefile preview-a.pdf preview-$dpi" >> COMMANDS.txt
  echo "pdftoppm -png -r $dpi -f $SELECTED -l $SELECTED -singlefile oracle1/main.pdf clean-p2-$dpi" >> COMMANDS.txt
done
/usr/bin/pdftoppm -v > pdftoppm-version.stdout 2> pdftoppm-version.stderr
echo $? > pdftoppm-version.exit
cat "$RENDER"/*.exit
