FROM node:26.13.0-bookworm-slim
RUN apt-get update -qq && apt-get install -yqq python3 python3-venv git procps >/dev/null
RUN python3 -m venv /opt/venv && /opt/venv/bin/pip install -q pytest==9.2.0
RUN npm install --prefix /opt/deps --no-audit --no-fund jest@30.2.0
