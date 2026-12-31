# Run in WSL: builds the image of the trial from this folder alone.
set -eu
cd "$(dirname "$0")"
docker build -t fdash-clip-trial . 
