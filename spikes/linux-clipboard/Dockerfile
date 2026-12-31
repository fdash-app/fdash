FROM rust:1-bookworm AS fuse
WORKDIR /src
COPY fuse .
RUN cargo build --release && cargo tree -e normal

FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl unzip python3 dbus-x11 dbus-user-session xvfb xauth openbox xdotool xclip imagemagick \
    nautilus dolphin fuse3 python3-gi sway wtype wl-clipboard wayland-utils mutter kwin-wayland \
    libnss3 libgtk-3-0t64 libasound2t64 libgbm1 libxss1 libxtst6 fonts-dejavu-core
RUN curl -fsSL -o /tmp/e.zip https://github.com/electron/electron/releases/download/v46.0.0-beta.7/electron-v46.0.0-beta.7-linux-x64.zip \
    && unzip -q /tmp/e.zip -d /opt/electron && rm /tmp/e.zip
COPY --from=fuse /src/target/release/trial-fuse /usr/local/bin/trial-fuse
COPY app /opt/app
COPY *.sh *.py /opt/
RUN useradd -m trial
USER trial
WORKDIR /home/trial
